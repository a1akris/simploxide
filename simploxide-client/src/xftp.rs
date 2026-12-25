//! XFTP file download manager.
//!
//! [`XftpClient`] wraps any [`ClientApi`] client and observes the file rcv events emitted by the
//! SimpleX-Chat. [`DownloadFileBuilder`] (obtained via [`XftpExt::download_file`]) initiates the transfer
//! and awaits those events, returning the outcome directly to the caller.
//!
//! # When to use
//!
//! - **Out-of-handler downloads.** When the decision to download a file is made outside an event
//!   handler (for example, after a user command or a timer), `download_file` provides the result
//!   without requiring custom event routing.
//!
//! - **Keeping download logic in one handler.** Sometimes it may be useful to keep all logic in a
//!   single handler to simplify state management.
//!
//! # When the file can't arrive
//!
//! A pending download fails with a [`DownloadError`] that says why. Some failures are not noticed,
//! and leave it pending, so use a timeout if it must not wait forever:
//!
//! - SimpleX reports only a `chatError` event, which names no file. For example when it can't move
//!   the received file out of its temporary directory, because the destination is on another
//!   filesystem. That is so with a [`file_path`](DownloadFileBuilder::file_path) and without one.
//!   On Unix the `TMPDIR` environment variable moves the temporary directory.
//! - A chat or group is deleted or left, which cancels its transfers without naming the files.
//! - A delete call of the bot is dropped before SimpleX has answered.

use serde::Deserialize;
use simploxide_api_types::{
    CIDeleteMode, CIFile, CIFileStatus, ChatItemDeletion, ChatRef,
    client_api::ClientApi,
    commands::{ApiDeleteUser, ReceiveFile},
    events::{Event, EventKind, RcvFileComplete, RcvFileError, RcvFileSndCancelled},
    responses::{
        CancelFileResponse, ChatItemsDeletedResponse, CmdOkResponse,
        RcvFileAcceptedSndCancelledResponse, ReceiveFileResponse,
    },
};
use tokio::sync::oneshot;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use crate::{Hook, id::FileId};

type FxHashMap<K, V> = HashMap<K, V, rustc_hash::FxBuildHasher>;

/// Adds [`download_file`](Self::download_file) to any [`ClientApi`].
/// Automatically implemented for [`XftpClient`].
pub trait XftpExt: ClientApi {
    /// Begin downloading `file_id` and return a builder to configure and await the result.
    ///
    /// # Deadlock warning
    ///
    /// `download_file` awaits a completion event that only arrives while the event stream is read.
    /// **Awaiting a download inside a sequential handler blocks the event loop**: that event
    /// never arrives, causing a deadlock. Only use `download_file` from a **concurrent** handler
    /// (registered with [`Dispatcher::on`](crate::dispatcher::Dispatcher::on)) or outside the
    /// dispatcher entirely. The handles of a bot farm don't have this limit: the farm reads their
    /// events itself.
    fn download_file<FID: Into<FileId>>(&self, file_id: FID) -> DownloadFileBuilder<'_, Self>;
}

/// A [`ClientApi`] wrapper that intercepts file-result events and routes them to the
/// corresponding [`DownloadFileBuilder`] futures. Should be constructed by
/// [`EventStream::hook_xftp`](crate::EventStream::hook_xftp) to work correctly.
#[derive(Clone)]
pub struct XftpClient<C> {
    client: C,
    xftp: Arc<XftpManager>,
}

impl<C> XftpClient<C> {
    pub(crate) fn manager(&self) -> Arc<XftpManager> {
        self.xftp.clone()
    }
}

#[cfg(feature = "websocket")]
impl XftpClient<crate::ws::Client> {
    pub fn version(
        &self,
    ) -> impl Future<Output = Result<crate::ws::SimplexVersion, crate::ws::VersionError>> {
        self.client.version()
    }

    pub fn disconnect(self) -> impl Future<Output = ()> {
        self.client.disconnect()
    }
}

#[cfg(feature = "ffi")]
impl XftpClient<crate::ffi::Client> {
    pub fn version(
        &self,
    ) -> impl Future<Output = Result<crate::ffi::SimplexVersion, crate::ffi::VersionError>> {
        self.client.version()
    }

    pub fn disconnect(self) -> impl Future<Output = ()> {
        self.client.disconnect()
    }
}

#[cfg(feature = "farm")]
impl<C> XftpClient<C> {
    pub(crate) fn new(client: C, xftp: Arc<XftpManager>) -> Self {
        Self { client, xftp }
    }
}

impl<C: ClientApi> ClientApi for XftpClient<C> {
    type ResponseShape<'de, T: 'de + Deserialize<'de>> = C::ResponseShape<'de, T>;
    type Error = C::Error;

    fn send_raw(
        &self,
        command: String,
    ) -> impl Future<Output = Result<String, Self::Error>> + Send {
        self.client.send_raw(command)
    }

    async fn cancel_file(&self, file_id: i64) -> Result<CancelFileResponse, Self::Error> {
        let response = self.client.cancel_file(file_id).await?;

        if matches!(response, CancelFileResponse::RcvFileCancelled(_)) {
            self.xftp.answer(file_id, Outcome::Cancelled);
        }

        Ok(response)
    }

    async fn api_delete_chat_item(
        &self,
        chat_ref: ChatRef,
        chat_item_ids: Vec<i64>,
        delete_mode: CIDeleteMode,
    ) -> Result<Arc<ChatItemsDeletedResponse>, Self::Error> {
        let response = self
            .client
            .api_delete_chat_item(chat_ref, chat_item_ids, delete_mode)
            .await?;
        self.xftp.answer_deleted(&response.chat_item_deletions);

        Ok(response)
    }

    async fn api_delete_member_chat_item(
        &self,
        group_id: i64,
        chat_item_ids: Vec<i64>,
    ) -> Result<Arc<ChatItemsDeletedResponse>, Self::Error> {
        let response = self
            .client
            .api_delete_member_chat_item(group_id, chat_item_ids)
            .await?;
        self.xftp.answer_deleted(&response.chat_item_deletions);

        Ok(response)
    }

    async fn api_delete_user(
        &self,
        command: ApiDeleteUser,
    ) -> Result<Arc<CmdOkResponse>, Self::Error> {
        let user_id = command.user_id;
        let response = self.client.api_delete_user(command).await?;
        self.xftp.user_deleted(user_id);

        Ok(response)
    }
}

impl<C: ClientApi> From<C> for XftpClient<C> {
    fn from(client: C) -> Self {
        Self {
            client,
            xftp: Arc::new(XftpManager::default()),
        }
    }
}

impl<C: ClientApi> XftpExt for XftpClient<C> {
    fn download_file<FID: Into<FileId>>(&self, file_id: FID) -> DownloadFileBuilder<'_, Self> {
        DownloadFileBuilder {
            client: self,
            cmd: ReceiveFile::new(file_id.into().raw()),
        }
    }
}

pub struct DownloadFileBuilder<'a, C: 'a + ?Sized> {
    client: &'a C,
    cmd: ReceiveFile,
}

impl<'a, C: 'a + ?Sized> DownloadFileBuilder<'a, C> {
    /// Route the download through user-approved relays rather than the default ones.
    pub fn via_user_approved_relays(mut self) -> Self {
        self.cmd.user_approved_relays = true;
        self
    }

    /// Store the downloaded file in encrypted form.
    pub fn store_encrypted(mut self) -> Self {
        self.cmd.store_encrypted = Some(true);
        self
    }

    /// Request inline delivery (small files only).
    pub fn inline(mut self) -> Self {
        self.cmd.file_inline = Some(true);
        self
    }

    /// Override the path where the downloaded file will be saved.
    pub fn file_path<P: AsRef<std::path::Path>>(mut self, path: P) -> Self {
        self.cmd.file_path = Some(path.as_ref().display().to_string());
        self
    }
}

impl<'a, C: 'a + ClientApi> IntoFuture for DownloadFileBuilder<'a, XftpClient<C>>
where
    <XftpClient<C> as ClientApi>::Error: 'static + Send,
{
    type Output = Result<Arc<RcvFileComplete>, DownloadError<<XftpClient<C> as ClientApi>::Error>>;
    type IntoFuture = std::pin::Pin<Box<dyn 'a + Send + Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let raw_id = self.cmd.file_id;
            let file_id = FileId::from_raw(raw_id);

            let (registration, response) = self
                .client
                .xftp
                .register(raw_id, self.cmd.user_approved_relays)
                .map_err(|refusal| match refusal {
                    Refusal::AlreadyDownloading => DownloadError::AlreadyDownloading(file_id),
                    Refusal::EventsEnded => DownloadError::EventsEnded(file_id),
                })?;

            match self.client.receive_file(self.cmd).await {
                Ok(ReceiveFileResponse::RcvFileAccepted(accepted)) => {
                    registration.accepted(accepted.user.user_id);

                    match response.await.expect("XFTP responses are always delivered") {
                        Outcome::Complete(success) => Ok(success),
                        Outcome::SndCancelled(err) => Err(DownloadError::SendCancelled(err)),
                        Outcome::Error(err) => Err(DownloadError::Receive(err)),
                        Outcome::EventsEnded => Err(DownloadError::EventsEnded(file_id)),
                        Outcome::Cancelled => Err(DownloadError::Cancelled(file_id)),
                        Outcome::NotApproved => Err(DownloadError::NotApproved(file_id)),
                        Outcome::Deleted => Err(DownloadError::Deleted(file_id)),
                        Outcome::Rejected => Err(DownloadError::Rejected(file_id)),
                    }
                }
                Ok(ReceiveFileResponse::RcvFileAcceptedSndCancelled(err)) => {
                    Err(DownloadError::AcceptCancelled(err))
                }
                Err(e) => Err(DownloadError::Api(e)),
            }
        })
    }
}

/// Error returned when a [`DownloadFileBuilder`] future resolves unsuccessfully.
pub enum DownloadError<E> {
    /// The sender cancelled the transfer after the download was accepted.
    SendCancelled(Arc<RcvFileSndCancelled>),
    /// The file was no longer available when the download request arrived.
    AcceptCancelled(Arc<RcvFileAcceptedSndCancelledResponse>),
    /// The SimpleX agent reported an error while receiving the file.
    Receive(Arc<RcvFileError>),
    /// The API call to initiate the download failed.
    Api(E),
    /// The events of the file can't arrive anymore: the event stream ended or was dropped, or the
    /// user was deleted.
    EventsEnded(FileId),
    /// This bot cancelled the download.
    Cancelled(FileId),
    /// Another download of the file is pending. It isn't affected.
    AlreadyDownloading(FileId),
    /// The file is on relays that aren't approved, which SimpleX found out only after it had
    /// accepted the download. See [`DownloadFileBuilder::via_user_approved_relays`].
    NotApproved(FileId),
    /// The message with the file was deleted, by either side or by its disappearing timer.
    Deleted(FileId),
    /// SimpleX gave up on the file: it failed its digest check, it is too big for a sender without
    /// an active badge, or its description isn't allowed.
    Rejected(FileId),
}

impl<E> std::fmt::Debug for DownloadError<E>
where
    E: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SendCancelled(arg) => f
                .debug_tuple("SendCancelled")
                .field(&arg.rcv_file_transfer.file_id)
                .finish(),
            Self::AcceptCancelled(arg) => f
                .debug_tuple("AcceptCancelled")
                .field(&arg.rcv_file_transfer.file_id)
                .finish(),
            Self::Receive(arg) => f.debug_tuple("Receive").field(&arg.agent_error).finish(),
            Self::Api(e) => f.debug_tuple("Api").field(e).finish(),
            Self::EventsEnded(id) => f.debug_tuple("EventsEnded").field(&id.raw()).finish(),
            Self::Cancelled(id) => f.debug_tuple("Cancelled").field(&id.raw()).finish(),
            Self::AlreadyDownloading(id) => f
                .debug_tuple("AlreadyDownloading")
                .field(&id.raw())
                .finish(),
            Self::NotApproved(id) => f.debug_tuple("NotApproved").field(&id.raw()).finish(),
            Self::Deleted(id) => f.debug_tuple("Deleted").field(&id.raw()).finish(),
            Self::Rejected(id) => f.debug_tuple("Rejected").field(&id.raw()).finish(),
        }
    }
}

impl<E> std::fmt::Display for DownloadError<E>
where
    E: std::fmt::Display,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SendCancelled(err) => write!(
                f,
                "File(ID={}) was cancelled by the user",
                err.rcv_file_transfer.file_id
            ),
            Self::AcceptCancelled(err) => write!(
                f,
                "File(ID={}) is no longer available",
                err.rcv_file_transfer.file_id
            ),
            Self::Receive(err) => write!(
                f,
                "File(ID={}) receive error: {:?}",
                err.rcv_file_transfer.file_id, err.agent_error
            ),
            Self::Api(err) => write!(f, "{err}"),
            Self::EventsEnded(id) => write!(
                f,
                "File(ID={}) can't be received anymore, its events ended",
                id.raw()
            ),
            Self::Cancelled(id) => write!(f, "File(ID={}) download was cancelled", id.raw()),
            Self::AlreadyDownloading(id) => {
                write!(f, "File(ID={}) is already being downloaded", id.raw())
            }
            Self::NotApproved(id) => {
                write!(f, "File(ID={}) is on relays that aren't approved", id.raw())
            }
            Self::Deleted(id) => write!(f, "File(ID={}) was deleted with its message", id.raw()),
            Self::Rejected(id) => write!(f, "File(ID={}) was rejected by SimpleX", id.raw()),
        }
    }
}

impl<E> std::error::Error for DownloadError<E>
where
    E: 'static + std::error::Error,
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::SendCancelled(_) => None,
            Self::AcceptCancelled(_) => None,
            Self::Receive(_) => None,
            Self::Api(error) => Some(error),
            Self::EventsEnded(_)
            | Self::Cancelled(_)
            | Self::AlreadyDownloading(_)
            | Self::NotApproved(_)
            | Self::Deleted(_)
            | Self::Rejected(_) => None,
        }
    }
}

/// The pending downloads. A download is only removed by answering it, or by its own future
#[derive(Default)]
pub(crate) struct XftpManager {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    downloads: FxHashMap<i64, Pending>,
    /// Orders the downloads and the deletions of users
    clock: u64,
    /// SimpleX may reuse the id of a deleted user, so a deletion only concerns older downloads
    deleted_users: FxHashMap<i64, u64>,
    is_ended: bool,
}

struct Pending {
    responder: oneshot::Sender<Outcome>,
    started: u64,
    /// Known once SimpleX has accepted the download
    owner: Option<i64>,
    user_approved_relays: bool,
}

enum Outcome {
    Complete(Arc<RcvFileComplete>),
    Error(Arc<RcvFileError>),
    SndCancelled(Arc<RcvFileSndCancelled>),
    EventsEnded,
    Cancelled,
    NotApproved,
    Deleted,
    Rejected,
}

enum Refusal {
    AlreadyDownloading,
    EventsEnded,
}

/// The place of a download in the table. Dropping it frees the place
struct Registration<'a> {
    manager: &'a XftpManager,
    file_id: i64,
    started: u64,
}

impl Registration<'_> {
    fn accepted(&self, owner: i64) {
        let mut state = self.manager.state();

        if state
            .deleted_users
            .get(&owner)
            .is_some_and(|deleted| *deleted > self.started)
        {
            state.answer(self.file_id, Outcome::EventsEnded);
        } else if let Some(pending) = state.downloads.get_mut(&self.file_id) {
            pending.owner = Some(owner);
        }
    }
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        let mut state = self.manager.state();

        // Another download may have the place by now
        if state
            .downloads
            .get(&self.file_id)
            .is_some_and(|pending| pending.started == self.started)
        {
            state.downloads.remove(&self.file_id);
        }
    }
}

impl State {
    fn answer(&mut self, file_id: i64, outcome: Outcome) {
        if let Some(pending) = self.downloads.remove(&file_id) {
            let _ = pending.responder.send(outcome);
        }
    }
}

impl XftpManager {
    fn state(&self) -> MutexGuard<'_, State> {
        // Each change of the state is complete before anything can panic
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn register(
        &self,
        file_id: i64,
        user_approved_relays: bool,
    ) -> Result<(Registration<'_>, oneshot::Receiver<Outcome>), Refusal> {
        let mut state = self.state();

        if state.is_ended {
            return Err(Refusal::EventsEnded);
        }

        if state.downloads.contains_key(&file_id) {
            return Err(Refusal::AlreadyDownloading);
        }

        state.clock += 1;
        let started = state.clock;
        let (responder, response) = oneshot::channel();
        let pending = Pending {
            responder,
            started,
            owner: None,
            user_approved_relays,
        };
        state.downloads.insert(file_id, pending);

        let registration = Registration {
            manager: self,
            file_id,
            started,
        };

        Ok((registration, response))
    }

    fn answer(&self, file_id: i64, outcome: Outcome) {
        self.state().answer(file_id, outcome);
    }

    fn answer_deleted(&self, deletions: &[ChatItemDeletion]) {
        let mut state = self.state();

        for deletion in deletions {
            if let Some(file) = &deletion.deleted_chat_item.chat_item.file {
                state.answer(file.file_id, Outcome::Deleted);
            }
        }
    }

    pub(crate) fn user_deleted(&self, user_id: i64) {
        let mut state = self.state();
        state.clock += 1;
        let now = state.clock;
        state.deleted_users.insert(user_id, now);

        let of_user: Vec<_> = state
            .downloads
            .iter()
            .filter(|(_, pending)| pending.owner == Some(user_id))
            .map(|(file_id, _)| *file_id)
            .collect();

        for file_id in of_user {
            state.answer(file_id, Outcome::EventsEnded);
        }
    }

    /// No more events will be observed
    pub(crate) fn end(&self) {
        let mut state = self.state();
        state.is_ended = true;

        for (_, pending) in state.downloads.drain() {
            let _ = pending.responder.send(Outcome::EventsEnded);
        }
    }

    /// Whether [`Self::observe`] has a use for events of this kind now
    pub(crate) fn wants(&self, kind: EventKind) -> bool {
        matches!(
            kind,
            EventKind::RcvFileComplete
                | EventKind::RcvFileSndCancelled
                | EventKind::RcvFileError
                | EventKind::ChatItemUpdated
                | EventKind::ChatItemsDeleted
        ) && !self.is_idle()
    }

    pub(crate) fn is_idle(&self) -> bool {
        self.state().downloads.is_empty()
    }

    pub(crate) fn observe(&self, event: Event) {
        match event {
            Event::RcvFileComplete(ev) => {
                if let Some(file) = &ev.chat_item.chat_item.file {
                    self.answer(file.file_id, Outcome::Complete(ev.clone()));
                }
            }
            Event::RcvFileSndCancelled(ev) => {
                let file_id = ev.rcv_file_transfer.file_id;
                self.answer(file_id, Outcome::SndCancelled(ev));
            }
            Event::RcvFileError(ev) => {
                let file_id = ev.rcv_file_transfer.file_id;
                self.answer(file_id, Outcome::Error(ev));
            }
            Event::ChatItemUpdated(ev) => {
                if let Some(file) = &ev.chat_item.chat_item.file {
                    self.observe_status(file);
                }
            }
            Event::ChatItemsDeleted(ev) => self.answer_deleted(&ev.chat_item_deletions),
            _ => (),
        }
    }

    /// SimpleX gives up on some accepted files, and says so only in an update of their message
    fn observe_status(&self, file: &CIFile) {
        let outcome = match file.file_status {
            CIFileStatus::RcvError { .. } => Outcome::Rejected,
            // A file is put back to an invitation if it is prohibited, or its relays aren't approved
            CIFileStatus::RcvInvitation if file.file_prohibited.is_some() => Outcome::Rejected,
            CIFileStatus::RcvInvitation | CIFileStatus::RcvAborted => Outcome::NotApproved,
            _ => return,
        };

        let mut state = self.state();

        // An update from before the acceptance tells nothing
        let concerns_the_download = state.downloads.get(&file.file_id).is_some_and(|pending| {
            let is_impossible =
                matches!(outcome, Outcome::NotApproved) && pending.user_approved_relays;
            pending.owner.is_some() && !is_impossible
        });

        if concerns_the_download {
            state.answer(file.file_id, outcome);
        }
    }
}

/// Connects the downloads to the event stream that delivers their events
pub(crate) struct XftpHook(Arc<XftpManager>);

impl XftpHook {
    pub(crate) fn new(manager: Arc<XftpManager>) -> Self {
        Self(manager)
    }
}

impl Hook for XftpHook {
    fn should_intercept(&self, kind: EventKind) -> bool {
        self.0.wants(kind)
    }

    fn intercept_event(&self, event: Event) {
        self.0.observe(event);
    }

    fn on_end(&self) {
        self.0.end();
    }
}

/// The stream drops its hooks with itself
impl Drop for XftpHook {
    fn drop(&mut self) {
        self.0.end();
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use serde_json::{Value, json};
    use simploxide_api_types::events::Event;

    const TIME: &str = "2026-01-01T00:00:00Z";

    pub fn user(user_id: i64) -> Value {
        let allow = json!({ "allow": "no" });

        json!({
            "userId": user_id, "agentUserId": user_id, "userContactId": user_id,
            "localDisplayName": "user", "activeUser": true, "activeOrder": 1,
            "profile": { "profileId": user_id, "displayName": "user", "fullName": "", "localAlias": "" },
            "fullPreferences": {
                "timedMessages": allow, "fullDelete": allow, "reactions": allow, "voice": allow,
                "files": allow, "calls": allow, "sessions": allow, "commands": []
            },
        })
    }

    /// A received message with a file
    pub fn chat_item(file_id: i64, status: &str) -> Value {
        json!({
            "chatInfo": { "type": "local", "noteFolder": {
                "noteFolderId": 1, "userId": 1, "createdAt": TIME, "updatedAt": TIME, "chatTs": TIME
            } },
            "chatItem": {
                "chatDir": { "type": "directRcv" },
                "meta": {
                    "itemId": 1, "itemTs": TIME, "itemText": "", "itemStatus": { "type": "rcvNew" },
                    "createdAt": TIME, "updatedAt": TIME
                },
                "content": { "type": "rcvModerated" },
                "mentions": {},
                "reactions": [],
                "file": {
                    "fileId": file_id, "fileName": "file", "fileSize": 1,
                    "fileStatus": { "type": status }, "fileProtocol": "xftp"
                },
            },
        })
    }

    pub fn event(content: Value) -> Event {
        serde_json::from_value(content).unwrap()
    }

    pub fn file_complete(user_id: i64, file_id: i64) -> Event {
        event(json!({
            "type": "rcvFileComplete",
            "user": user(user_id),
            "chatItem": chat_item(file_id, "rcvComplete"),
        }))
    }

    pub fn file_status(user_id: i64, file_id: i64, status: &str) -> Event {
        event(json!({
            "type": "chatItemUpdated",
            "user": user(user_id),
            "chatItem": chat_item(file_id, status),
        }))
    }

    /// The update that SimpleX sends when the file of a message changes in this way
    pub fn file_update(user_id: i64, file_id: i64, changes: Value) -> Event {
        let mut item = chat_item(file_id, "rcvAccepted");

        for (field, value) in changes.as_object().unwrap() {
            item["chatItem"]["file"][field] = value.clone();
        }

        event(json!({ "type": "chatItemUpdated", "user": user(user_id), "chatItem": item }))
    }

    pub fn failed_digest(user_id: i64, file_id: i64) -> Event {
        let error = json!({ "type": "other", "fileError": "file digest" });
        let status = json!({ "type": "rcvError", "rcvFileError": error });

        file_update(user_id, file_id, json!({ "fileStatus": status }))
    }

    pub fn prohibited(user_id: i64, file_id: i64) -> Event {
        file_update(
            user_id,
            file_id,
            json!({
                "fileStatus": { "type": "rcvInvitation" },
                "fileProhibited": { "maxSize": 1 },
            }),
        )
    }

    pub fn message_deleted(user_id: i64, file_id: i64) -> Event {
        event(json!({
            "type": "chatItemsDeleted",
            "user": user(user_id),
            "chatItemDeletions": [{ "deletedChatItem": chat_item(file_id, "rcvCancelled") }],
            "byUser": false,
            "timed": false,
        }))
    }

    /// The response of a command about the file of a user
    pub fn response(cmd: &str, user_id: i64) -> Value {
        let id_at = |word| cmd.split(' ').nth(word).unwrap().parse::<i64>().unwrap();
        let content = if cmd.starts_with("/freceive ") {
            json!({
                "type": "rcvFileAccepted",
                "user": user(user_id),
                "chatItem": chat_item(id_at(1), "rcvAccepted"),
            })
        } else if cmd.starts_with("/fcancel ") {
            json!({
                "type": "rcvFileCancelled",
                "user": user(user_id),
                "rcvFileTransfer": {
                    "fileId": id_at(1),
                    "fileInvitation": { "fileName": "file", "fileSize": 1 },
                    "fileStatus": { "type": "new" },
                    "fileType": "normal",
                    "senderDisplayName": "sender",
                    "chunkSize": 1,
                },
            })
        } else if cmd.starts_with("/_delete item ") {
            json!({
                "type": "chatItemsDeleted",
                "user": user(user_id),
                "chatItemDeletions": [{ "deletedChatItem": chat_item(DELETED_FILE, "rcvCancelled") }],
                "byUser": true,
                "timed": false,
            })
        } else {
            json!({ "type": "cmdOk" })
        };

        json!({ "result": content })
    }

    /// The file of the message that the `/_delete item` response deletes
    pub const DELETED_FILE: i64 = 7;
}

#[cfg(test)]
mod tests {
    use futures::{FutureExt as _, StreamExt as _};
    use simploxide_api_types::{
        CIDeleteMode, ChatRef, ChatType,
        client_api::{BadResponseError, ClientApiError, FfiResponseShape},
        commands::ApiDeleteUser,
    };
    use tokio::sync::mpsc;

    use std::{pin::Pin, time::Duration};

    use super::{fixtures::*, *};
    use crate::EventStream;

    const USER: i64 = 1;
    const FILE: i64 = DELETED_FILE;
    const DEADLINE: Duration = Duration::from_secs(1);

    fn file() -> FileId {
        FileId::from_raw(FILE)
    }

    #[derive(Debug)]
    struct FakeError(Option<BadResponseError>);

    impl std::fmt::Display for FakeError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{self:?}")
        }
    }

    impl std::error::Error for FakeError {}

    impl From<BadResponseError> for FakeError {
        fn from(error: BadResponseError) -> Self {
            Self(Some(error))
        }
    }

    impl ClientApiError for FakeError {
        fn bad_response(&self) -> Option<&BadResponseError> {
            self.0.as_ref()
        }

        fn bad_response_mut(&mut self) -> Option<&mut BadResponseError> {
            self.0.as_mut()
        }
    }

    #[derive(Clone)]
    struct Fake;

    impl ClientApi for Fake {
        type ResponseShape<'de, T: 'de + Deserialize<'de>> = FfiResponseShape<T>;
        type Error = FakeError;

        async fn send_raw(&self, cmd: String) -> Result<String, FakeError> {
            Ok(response(&cmd, USER).to_string())
        }
    }

    type Download<'a> = Pin<
        Box<
            dyn 'a + Send + Future<Output = Result<Arc<RcvFileComplete>, DownloadError<FakeError>>>,
        >,
    >;

    struct Session {
        backend: mpsc::UnboundedSender<Event>,
        events: EventStream<Event>,
    }

    impl Session {
        fn start() -> (XftpClient<Fake>, Self) {
            let (backend, events) = mpsc::unbounded_channel();
            let (client, events) = EventStream::from(events).hook_xftp(Fake);

            (client, Self { backend, events })
        }

        /// Runs the hooks of the stream on the event
        fn deliver(&mut self, event: Event) {
            self.backend.send(event).unwrap();
            assert!(self.events.next().now_or_never().flatten().is_some());
        }
    }

    /// A download that waits for its events
    fn download(client: &XftpClient<Fake>) -> Download<'_> {
        let mut download = client.download_file(file()).into_future();
        assert!((&mut download).now_or_never().is_none());
        download
    }

    async fn finish(
        download: Download<'_>,
    ) -> Result<Arc<RcvFileComplete>, DownloadError<FakeError>> {
        let result = tokio::time::timeout(DEADLINE, download).await;
        result.expect("The download hangs")
    }

    #[tokio::test]
    async fn a_second_download_of_a_file_leaves_the_first_one_alone() {
        let (client, mut session) = Session::start();
        let first = download(&client);

        let second = client.download_file(file()).into_future().now_or_never();
        session.deliver(file_complete(USER, FILE));

        assert!(matches!(
            second,
            Some(Err(DownloadError::AlreadyDownloading(_)))
        ));

        assert!(finish(first).await.is_ok());
    }

    #[tokio::test]
    async fn a_download_after_the_end_of_the_events_fails_at_once() {
        let (client, session) = Session::start();
        drop(session.events);

        let result = client.download_file(file()).into_future().now_or_never();

        assert!(matches!(result, Some(Err(DownloadError::EventsEnded(_)))));
    }

    #[tokio::test]
    async fn a_download_that_was_dropped_can_be_started_again() {
        let (client, mut session) = Session::start();
        drop(download(&client));

        let retry = download(&client);
        session.deliver(file_complete(USER, FILE));

        assert!(finish(retry).await.is_ok());
    }

    #[tokio::test]
    async fn a_download_with_approved_relays_ignores_a_file_that_is_put_back() {
        let (client, mut session) = Session::start();
        let builder = client.download_file(file()).via_user_approved_relays();
        let mut pending = builder.into_future();
        assert!((&mut pending).now_or_never().is_none());

        session.deliver(file_status(USER, FILE, "rcvInvitation"));
        session.deliver(file_complete(USER, FILE));

        assert!(finish(pending).await.is_ok());
    }

    #[tokio::test]
    async fn an_id_that_is_reused_after_a_deletion_can_download() {
        let (client, mut session) = Session::start();
        client.xftp.user_deleted(USER);

        let pending = download(&client);
        session.deliver(file_complete(USER, FILE));

        assert!(finish(pending).await.is_ok());
    }

    #[tokio::test]
    async fn a_cancelled_download_fails() {
        let (client, _session) = Session::start();
        let pending = download(&client);

        client.cancel_file(FILE).await.unwrap();

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::Cancelled(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_the_stream_ends() {
        let (client, mut session) = Session::start();
        let pending = download(&client);

        drop(session.backend);
        assert!(session.events.next().await.is_none());

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::EventsEnded(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_the_stream_is_dropped() {
        let (client, session) = Session::start();
        let pending = download(&client);

        drop(session.events);

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::EventsEnded(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_its_user_is_deleted() {
        let (client, _session) = Session::start();
        let pending = download(&client);

        client
            .api_delete_user(ApiDeleteUser {
                user_id: USER,
                del_smp_queues: true,
                view_pwd: None,
            })
            .await
            .unwrap();

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::EventsEnded(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_the_relays_turn_out_to_be_unapproved() {
        let (client, mut session) = Session::start();
        let pending = download(&client);

        session.deliver(file_status(USER, FILE, "rcvInvitation"));

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::NotApproved(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_the_agent_aborts_it() {
        let (client, mut session) = Session::start();
        let pending = download(&client);

        session.deliver(file_status(USER, FILE, "rcvAborted"));

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::NotApproved(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_the_file_fails_its_digest_check() {
        let (client, mut session) = Session::start();
        let pending = download(&client);

        session.deliver(failed_digest(USER, FILE));

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::Rejected(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_the_file_turns_out_to_be_prohibited() {
        let (client, mut session) = Session::start();
        let pending = download(&client);

        session.deliver(prohibited(USER, FILE));

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::Rejected(_))
        ));
    }

    #[tokio::test]
    async fn approved_relays_do_not_hide_a_prohibited_file() {
        let (client, mut session) = Session::start();
        let builder = client.download_file(file()).via_user_approved_relays();
        let mut pending = builder.into_future();
        assert!((&mut pending).now_or_never().is_none());

        session.deliver(prohibited(USER, FILE));

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::Rejected(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_its_message_is_deleted() {
        let (client, mut session) = Session::start();
        let pending = download(&client);

        session.deliver(message_deleted(USER, FILE));

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::Deleted(_))
        ));
    }

    #[tokio::test]
    async fn a_download_fails_when_its_bot_deletes_the_message() {
        let (client, _session) = Session::start();
        let pending = download(&client);
        let chat = ChatRef {
            chat_type: ChatType::Direct,
            chat_id: 1,
            chat_scope: None,
            undocumented: Default::default(),
        };

        client
            .api_delete_chat_item(chat, vec![1], CIDeleteMode::Internal)
            .await
            .unwrap();

        assert!(matches!(
            finish(pending).await,
            Err(DownloadError::Deleted(_))
        ));
    }
}
