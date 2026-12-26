//! High-level bot API.
//!
//! # Construction
//!
//! Bots are supposed to be constructed via concrete backend builders. See
//! [`ffi::BotBuilder`](crate::ffi::BotBuilder) and [`ws::BotBuilder`](crate::ws::BotBuilder).
//!
//! # Bots vs Bot Farms
//!
//! Constructing multiple bots via multiple `BotBuilder` invocations creates separate SimpleX-Chat
//! instances. For `ws` spawning multiple CLI processes is required, for `ffi` a new chat
//! controller is being created per bot under the hood. This is useful if you want to separate bot
//! states completely(e.g. different databases encrypted by different keys). To manage multiple
//! bots on the same SimpleX-Chat instance use [bot farms](farm). See
//! [`ffi::BotBuilder`](crate::ffi::BotBuilder) and [`ws::BotBuilder`](crate::ws::BotBuilder).

use simploxide_api_types::{
    AddressSettings, AutoAccept, BadgeProof, CIDeleteMode, ChatListQuery, ChatPagination,
    ChatPeerType, ConnectionPlan, Contact, ContactShortLinkData, CreatedConnLink, GroupInfo,
    GroupMember, GroupMemberRole, GroupPreferences, GroupProfile, GroupShortLinkData, JsonObject,
    LinkOwnerSig, LocalProfile, MsgContent, MsgContentTag, NetworkConfig, NewUser,
    PaginationByTime, PlanResolveMode, Preferences, Profile, SimplexDomainClaim, User, UserInfo,
    client_api::{BadResponseError, ClientApi, ClientApiError},
    commands::ApiSetActiveUser,
    responses::{
        AcceptingContactRequestResponse, ActiveUserResponse, ApiChatsResponse,
        ApiDeleteChatResponse, ApiNewPublicGroupResponse, ApiSetProfileAddressResponse,
        ApiUpdateChatItemResponse, ApiUpdateProfileResponse, CancelFileResponse,
        ChatItemReactionResponse, ChatItemsDeletedResponse, ChatMsgContentResponse, CmdOkResponse,
        ConnectResponse, ConnectionPlanResponse, ContactPrefsUpdatedResponse,
        ContactRequestRejectedResponse, GroupCreatedResponse, GroupDomainVerifiedResponse,
        GroupLinkCreatedResponse, GroupLinkDeletedResponse, GroupUpdatedResponse,
        InvitationResponse, LeftMemberUserResponse, MemberAcceptedResponse,
        MembersBlockedForAllUserResponse, MembersRoleUserResponse, SentGroupInvitationResponse,
        ServiceReplyAcceptedResponse, UserAcceptedGroupSentResponse, UserDeletedMembersResponse,
    },
};

use std::sync::Arc;

use futures::{FutureExt as _, TryFutureExt as _};
use tokio::sync::Mutex;

use crate::{
    ext::{
        AcceptFileBuilder, AddGroupRelaysResponse, AddMemberViaGroupResponse, ClientApiExt as _,
        ConnectContactViaAddressResponse, ConnectPreparedContactResponse,
        ConnectPreparedGroupResponse, ContactInfoResult, CreateMemberContactResponse, DeleteMode,
        GetChatResponse, GetGroupRelaysResponse, GetMessageInfoResponse, GetUserServersResponse,
        GroupLinkResult, MarkMessagesReadResponse, NetworkConfigResult, Notify,
        PrepareContactResponse, PrepareGroupResponse, Reaction,
        SendMemberContactInvitationResponse, SetNetworkConfigResponse, SetUserDomainResponse,
    },
    id::{
        ChatId, ContactId, ContactRequestId, FileId, GroupId, MemberId, MessageId, RelayId, UserId,
    },
    messages::{MessageBuilder, MessageLike, MulticastBuilder},
    preferences,
    preview::ImagePreview,
};

#[cfg(feature = "farm")]
pub mod farm;

#[cfg(feature = "farm")]
pub use farm::BotFarm;

/// A cheaply cloneable handle to initialized SimpleX bot.
#[derive(Clone)]
pub struct Bot<C> {
    client: C,
    user_id: i64,
    /// Held while the profile is changed. A running farm shares it between the handles of a user
    profile_lock: Arc<Mutex<()>>,
}

impl<C> Bot<C> {
    pub fn client(&self) -> &C {
        &self.client
    }

    pub fn user_id(&self) -> UserId {
        UserId::from_raw(self.user_id)
    }
}

impl<C: ClientApi> Bot<C> {
    #[cfg(feature = "farm")]
    fn new(client: C, user_id: UserId, profile_lock: Arc<Mutex<()>>) -> Self {
        Self {
            client,
            user_id: user_id.raw(),
            profile_lock,
        }
    }

    /// Initialise the bot described by the `settings`, creating its user if there is none.
    ///
    /// See [`BotSettings`] for what a launch changes.
    pub async fn init(client: C, mut settings: BotSettings) -> Result<Self, C::Error> {
        let mut users = client.users().await?;

        let user = loop {
            if let Some(user) = settings.display_name.match_user(&mut users) {
                break user.clone();
            }

            if let Some(user) = Self::create_user(&client, &mut settings).await? {
                break user;
            }
        };

        if !user.active_user {
            client
                .api_set_active_user(ApiSetActiveUser::new(user.user_id))
                .await?;
        }

        let bot = Bot {
            client,
            user_id: user.user_id,
            profile_lock: Arc::default(),
        };
        bot.apply(settings, user.profile.contact_link).await?;

        Ok(bot)
    }

    /// Create a user with the name from the `settings` and the default profile. Returns `None` if
    /// SimpleX corrects the name to one that a user already has: the `settings` get the corrected
    /// name then, and the user has to be searched for again
    async fn create_user(client: &C, settings: &mut BotSettings) -> Result<Option<User>, C::Error> {
        let requested_name = settings.display_name.current();
        let new_user = NewUser {
            profile: Some(Self::default_profile(requested_name.clone())),
            client_service: false,
            past_timestamp: false,
            user_chat_relay: false,
            undocumented: Default::default(),
        };

        match client.new_user(new_user).await {
            Ok(response) => {
                settings.correct_name(response.user.profile.display_name.clone());
                Ok(Some(response.user.clone()))
            }
            Err(error) => match corrected_name(&error, &requested_name) {
                Some(valid_name) => {
                    settings.correct_name(valid_name);
                    Ok(None)
                }
                None => Err(error),
            },
        }
    }

    /// Make the profile and the address look like the `settings`. The client must run commands as
    /// the bot. `profile_link` is the address link of the current profile.
    ///
    /// Everything that was done already stays done, so calling this again repairs an interrupted
    /// call
    async fn apply(
        &self,
        settings: BotSettings,
        profile_link: Option<String>,
    ) -> Result<(), C::Error> {
        // The profile can't tell whether there is an address: it may be unpublished, or gone while
        // its link is still there
        let has_address = self.find_address().await?.is_some();
        let accept = settings.accept.clone();
        // Sending the link of a published address keeps contacts from seeing it removed and set
        // again
        let contact_link = profile_link.filter(|_| has_address);
        let profile = Self::profile_of(settings, contact_link).await;

        {
            // The guard is kept, so the lock is held during the update when it is free. When it is
            // taken, the `Err` is ignored on purpose: a bot farm waits for this launch, and a
            // profile change that is no longer polled keeps the lock for good, so waiting could
            // block the whole farm. The price is that a change which runs right now can overwrite
            // the new settings. `publish_address` takes the lock too, so it is released before that
            let _profile = self.profile_lock.try_lock();
            self.client.update_profile(self.user_id(), profile).await?;
        }

        match accept {
            Some(accept) => {
                if !has_address {
                    self.create_address().await?;
                }

                // Requests that arrive before auto accept is on are never accepted automatically,
                // so the address is configured before it is published
                self.configure_address(Self::address_settings(Some(accept)))
                    .await?;
                self.publish_address().await?;
            }
            None if has_address => {
                self.configure_address(Self::address_settings(None)).await?;
            }
            None => (),
        }

        Ok(())
    }

    async fn profile_of(settings: BotSettings, contact_link: Option<String>) -> Profile {
        let name = settings.display_name.current();
        let avatar = if let Some(preview) = settings.avatar {
            Some(preview.resolve().await)
        } else {
            None
        };

        let mut profile = match settings.profile_settings {
            Some(BotProfileSettings::FullProfile(profile)) => profile,
            Some(BotProfileSettings::Preferences(preferences)) => {
                let mut profile = Self::default_profile(name.clone());
                profile.preferences = Some(preferences);
                profile
            }
            None => Self::default_profile(name.clone()),
        };

        profile.display_name = name;
        profile.image = profile.image.or(avatar);
        profile.short_descr = profile.short_descr.or(settings.bio);
        profile.description = profile.description.or(settings.description);
        profile.contact_link = contact_link;
        profile
    }

    /// Settings of the address. Without `accept` nothing is accepted and there is no message
    fn address_settings(accept: Option<Accept>) -> AddressSettings {
        let is_auto = accept
            .as_ref()
            .is_some_and(|accept| accept.mode == AcceptMode::Auto);

        AddressSettings {
            business_address: false,
            auto_accept: is_auto.then(|| AutoAccept {
                accept_incognito: false,
                undocumented: Default::default(),
            }),
            auto_reply: accept
                .and_then(|accept| accept.welcome)
                .filter(|message| !message.is_empty())
                .map(MsgContent::make_text),
            chat_layout: None,
            undocumented: Default::default(),
        }
    }

    /// This method allows ot wrap or replace the underlying bot client.
    ///
    /// You can define your own clients implementing the [`ClientApi`] trait and then you can
    /// extend the bot functionalitty by implementing extension methods on `Bot<YourCustomClient>`
    /// type.
    pub fn wrap_client<W, F>(self, wrap: F) -> Bot<W>
    where
        W: ClientApi,
        F: FnOnce(C) -> W,
    {
        let new_client = wrap(self.client);

        Bot {
            client: new_client,
            user_id: self.user_id,
            profile_lock: self.profile_lock,
        }
    }

    /// Conservative bot preferences: full-delete on, everything else off.
    pub fn default_preferences() -> Preferences {
        Preferences {
            timed_messages: preferences::timed_messages::NO,
            full_delete: preferences::YES,
            reactions: preferences::NO,
            voice: preferences::NO,
            files: preferences::NO,
            calls: preferences::NO,
            sessions: preferences::NO,
            commands: None,
            undocumented: Default::default(),
        }
    }

    /// Minimal bot profile with [`Self::default_preferences`] and `Bot` peer type.
    pub fn default_profile(name: impl Into<String>) -> Profile {
        Profile {
            display_name: name.into(),
            full_name: String::default(),
            short_descr: None,
            description: None,
            image: None,
            contact_link: None,
            contact_domain: None,
            preferences: Some(Self::default_preferences()),
            badge: None,
            peer_type: Some(ChatPeerType::Bot),
            undocumented: serde_json::Value::Null,
        }
    }

    /// Get full bot user info
    pub fn info(&self) -> impl Future<Output = Result<Arc<ActiveUserResponse>, C::Error>> {
        self.client.show_active_user()
    }

    /// Initiates the connection sequence.
    ///
    /// - If contact is already connected returns [ConnectResponse::ContactAlreadyExists].
    ///
    /// - If contact is not connected returns one of the other [ConnectResponse] variants. The
    ///   implementation must listen for [crate::events::ContactConnected] or
    ///   [crate::events::UserJoinedGroup] to confirm the connection.
    pub fn initiate_connection(
        &self,
        link: impl Into<String>,
    ) -> impl Future<Output = Result<ConnectResponse, C::Error>> {
        self.client.initiate_connection(link)
    }

    /// Inspect a SimpleX target before connecting: resolves its type (name, contact address, group link,
    /// or 1-time invitation) and reports whether the bot is already connected via it.
    ///
    /// Uses [`PlanResolveMode::AllGroups`]: the bot will follow group links even when already a member.
    /// For explicit control over resolve mode and link ownership, use [`Self::connection_plan_full`].
    pub fn connection_plan(
        &self,
        target: impl Into<String>,
    ) -> impl Future<Output = Result<Arc<ConnectionPlanResponse>, C::Error>> {
        self.client.connection_plan(self.user_id(), target)
    }

    /// Like [`Self::connection_plan`] but exposes all [`ApiConnectPlan`](simploxide_api_types::commands::ApiConnectPlan) arguments.
    pub fn connection_plan_full(
        &self,
        target: impl Into<String>,
        resolve_mode: PlanResolveMode,
        link_owner_sig: Option<LinkOwnerSig>,
    ) -> impl Future<Output = Result<Arc<ConnectionPlanResponse>, C::Error>> {
        self.client
            .connection_plan_full(self.user_id(), target, resolve_mode, link_owner_sig)
    }

    /// Initiate a connection only if [`ConnectionPlan`] satisfies the predicate. For example, this
    /// can be used to connect strictly via one-time links:
    ///
    /// ```ignore
    /// let conn = bot.initiate_connection_if(
    ///     link,
    ///     |plan| matches!(plan, ConnectionPlan::InvitationLink { .. })
    /// ).await?;
    ///
    /// if conn.is_rejected() {
    ///     return Err("not a one-time link");
    /// }
    /// ```
    pub async fn initiate_connection_if<F: FnOnce(&ConnectionPlan) -> bool>(
        &self,
        link: impl Into<String>,
        predicate: F,
    ) -> Result<ConnectResponse, C::Error> {
        let link = link.into();
        let plan_resp = self.connection_plan(link.clone()).await?;

        if !predicate(&plan_resp.connection_plan) {
            return Ok(ConnectResponse::ConnectionPlan(plan_resp));
        }

        self.initiate_connection(link).await
    }

    /// Create one-time-invitation link. Can be used for admin-access or for private connections
    /// with other bots. The [`connection.pcc_conn_id`](crate::types::PendingContactConnection::pcc_conn_id) can be matched with
    /// [crate::types::Connection::conn_id] to recognize the user connected by this link when handling the
    /// [crate::events::ContactConnected] event(see [crate::events::ContactConnected::contact])
    pub fn create_invitation_link(
        &self,
    ) -> impl Future<Output = Result<(String, Arc<InvitationResponse>), C::Error>> {
        self.client
            .create_invitation_link(self.user_id())
            .map_ok(|resp| (extract_address(&resp.conn_link_invitation), resp))
    }

    pub fn create_address(&self) -> impl Future<Output = Result<String, C::Error>> {
        self.client
            .create_address(self.user_id())
            .map_ok(|resp| extract_address(&resp.conn_link_contact))
    }

    /// Throws [crate::types::errors::StoreError::UserContactLinkNotFound] if bot doesn't have an address. Use
    /// [Self::get_or_create_address] to ensure that address is available
    pub fn address(&self) -> impl Future<Output = Result<String, C::Error>> {
        self.client
            .show_address(self.user_id())
            .map_ok(|resp| extract_address(&resp.contact_link.conn_link_contact))
    }

    /// Returns the existing address, or creates a new one.
    ///
    /// New addresses always use the full PQ address DR format. If an address already exists
    /// its format is preserved(call [`Bot::configure_address`] to migrate it)
    pub async fn get_or_create_address(&self) -> Result<String, C::Error> {
        match self.find_address().await? {
            Some(address) => Ok(address),
            None => self.create_address().await,
        }
    }

    /// `None` if the bot has no address
    async fn find_address(&self) -> Result<Option<String>, C::Error> {
        match self.address().await {
            Ok(address) => Ok(Some(address)),
            Err(e)
                if e.bad_response()
                    .and_then(|e| e.chat_error())
                    .and_then(|e| e.error_store().map(|e| e.is_user_contact_link_not_found()))
                    .unwrap_or(false) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    pub fn configure_address(
        &self,
        settings: AddressSettings,
    ) -> impl Future<Output = Result<(), C::Error>> {
        self.client
            .configure_address(self.user_id(), settings)
            .map(|r| r.map(drop))
    }

    /// Make address visible in bot/user profile
    pub async fn publish_address(&self) -> Result<ApiSetProfileAddressResponse, C::Error> {
        let _profile = self.profile_lock.lock().await;
        self.client.publish_address(self.user_id()).await
    }

    /// Hide address from bot/user profile
    pub async fn hide_address(&self) -> Result<ApiSetProfileAddressResponse, C::Error> {
        let _profile = self.profile_lock.lock().await;
        self.client.hide_address(self.user_id()).await
    }

    pub async fn delete_address(&self) -> Result<(), C::Error> {
        let _profile = self.profile_lock.lock().await;
        self.client.delete_address(self.user_id()).await.map(drop)
    }

    pub fn profile(&self) -> impl Future<Output = Result<Profile, C::Error>> {
        self.client.show_active_user().map_ok(|mut resp| {
            let resp = Arc::get_mut(&mut resp).unwrap();
            extract_profile(&mut resp.user.profile)
        })
    }

    /// Fetches the current profile and applies `updater` to it before saving.
    ///
    /// The clones of a bot change the profile one at a time, so they don't overwrite each other's
    /// changes. In a running bot farm this covers all handles of a user. Profile commands sent
    /// directly through [`Self::client`] are not covered.
    pub async fn update_profile<F>(&self, updater: F) -> Result<ApiUpdateProfileResponse, C::Error>
    where
        F: 'static + Send + FnOnce(&mut Profile),
    {
        let _profile = self.profile_lock.lock().await;
        let mut profile = self.profile().await?;
        updater(&mut profile);
        self.client
            .update_profile(self.user_id(), profile.clone())
            .await
    }

    pub fn set_display_name(
        &self,
        name: impl Into<String>,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        let name = name.into();
        self.update_profile(move |profile| profile.display_name = name)
    }

    pub fn set_full_name(
        &self,
        full_name: impl Into<String>,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        let full_name = full_name.into();
        self.update_profile(move |profile| profile.full_name = full_name)
    }

    pub fn set_bio(
        &self,
        bio: impl Into<String>,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        let bio = bio.into();
        self.update_profile(move |profile| profile.short_descr = Some(bio))
    }

    pub fn set_description(
        &self,
        description: impl Into<String>,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        let description = description.into();
        self.update_profile(move |profile| profile.description = Some(description))
    }

    /// Set the bot/user avatar
    pub async fn set_avatar(
        &self,
        avatar: ImagePreview,
    ) -> Result<ApiUpdateProfileResponse, C::Error> {
        let image = avatar.resolve().await;
        self.update_profile(move |profile| profile.image = Some(image))
            .await
    }

    /// Set account type `Bot` or `Person`
    pub fn set_peer_type(
        &self,
        peer_type: ChatPeerType,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        self.update_profile(move |profile| profile.peer_type = Some(peer_type))
    }

    pub fn set_badge(
        &self,
        badge: BadgeProof,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        self.update_profile(move |profile| profile.badge = Some(badge))
    }

    pub fn set_contact_domain(
        &self,
        domain: SimplexDomainClaim,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        self.update_profile(move |profile| profile.contact_domain = Some(domain))
    }

    pub fn clear_contact_domain(
        &self,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        self.update_profile(|profile| profile.contact_domain = None)
    }

    /// Set global preferences
    pub fn set_preferences(
        &self,
        preferences: Preferences,
    ) -> impl Future<Output = Result<ApiUpdateProfileResponse, C::Error>> {
        self.update_profile(move |profile| profile.preferences = Some(preferences))
    }

    /// Update global preferences via closure accepting current preferences
    pub async fn update_preferences<F>(
        &self,
        updater: F,
    ) -> Result<ApiUpdateProfileResponse, C::Error>
    where
        F: 'static + Send + FnOnce(&mut Preferences),
    {
        let _profile = self.profile_lock.lock().await;
        let mut response = self.client.show_active_user().await?;
        let response = Arc::get_mut(&mut response).unwrap();

        let mut profile = extract_profile(&mut response.user.profile);
        let mut preferences = extract_preferences(&mut profile.preferences);
        updater(&mut preferences);
        profile.preferences = Some(preferences);

        self.client.update_profile(self.user_id(), profile).await
    }

    /// Set preferences for particular contact
    pub fn set_contact_preferences<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        preferences: Preferences,
    ) -> impl Future<Output = Result<Arc<ContactPrefsUpdatedResponse>, C::Error>> {
        self.client.set_contact_prefs(contact_id, preferences)
    }

    /// Tweak global preferences for particular contact via closure accepting current global
    /// preferences
    pub async fn tweak_preferences_for_contact<CID: Into<ContactId>, F>(
        &self,
        contact_id: CID,
        updater: F,
    ) -> Result<Arc<ContactPrefsUpdatedResponse>, C::Error>
    where
        F: 'static + Send + FnOnce(&mut Preferences),
    {
        let mut response = self.client.show_active_user().await?;
        let response = Arc::get_mut(&mut response).unwrap();

        let mut preferences = extract_preferences(&mut response.user.profile.preferences);
        updater(&mut preferences);

        self.client.set_contact_prefs(contact_id, preferences).await
    }

    /// Get all contacts known to the bot(connected or not)
    pub fn contacts(&self) -> impl Future<Output = Result<Vec<Contact>, C::Error>> {
        self.client.contacts(self.user_id())
    }

    /// Get all groups known to the bot
    pub fn groups(&self) -> impl Future<Output = Result<Vec<GroupInfo>, C::Error>> {
        self.client.groups(self.user_id())
    }

    /// Accept contact request
    pub fn accept_contact<CRID: Into<ContactRequestId>>(
        &self,
        contact_request_id: CRID,
    ) -> impl Future<Output = Result<Arc<AcceptingContactRequestResponse>, C::Error>> {
        self.client.accept_contact(contact_request_id)
    }

    /// Reject contact request. Pass [`Notify::Yes`] to send a rejection notification to the requester.
    pub fn reject_contact<CRID: Into<ContactRequestId>>(
        &self,
        contact_request_id: CRID,
        notify: Notify,
    ) -> impl Future<Output = Result<Arc<ContactRequestRejectedResponse>, C::Error>> {
        self.client.reject_contact(contact_request_id, notify)
    }

    /// Send a message. See the [`messages`](crate::messages) module for details
    pub fn send_msg<CID: Into<ChatId>, M: MessageLike>(
        &self,
        chat_id: CID,
        msg: M,
    ) -> MessageBuilder<'_, C, M::Kind> {
        self.client.send_message(chat_id.into(), msg)
    }

    /// Send the same message to multiple recepients
    pub fn multicast<I, M>(&self, chat_ids: I, msg: M) -> MulticastBuilder<'_, I, C, M::Kind>
    where
        I: IntoIterator<Item = ChatId>,
        M: MessageLike,
    {
        self.client.multicast_message(chat_ids, msg)
    }

    /// Returns a list of all known chat IDs
    pub fn chat_ids(&self) -> impl Future<Output = Result<impl Iterator<Item = ChatId>, C::Error>> {
        self.chat_ids_with(|_| true)
    }

    /// Returns a list of all known chat IDs matching the filter `f`.
    pub async fn chat_ids_with<F>(
        &self,
        f: F,
    ) -> Result<impl 'static + Send + Iterator<Item = ChatId>, C::Error>
    where
        F: 'static + Send + FnMut(&ChatId) -> bool,
    {
        let (contacts, groups) = futures::future::try_join(self.contacts(), self.groups()).await?;

        Ok(contacts
            .into_iter()
            .map(ChatId::from)
            .chain(groups.into_iter().map(ChatId::from))
            .filter(f))
    }

    /// Generate a [MulticastBuilder] that is ready to send messages to all known chats
    ///
    /// ```rust
    /// bot.prepare_broadcast("Hey, what's up?!")
    ///    .await
    ///    .deliver()
    ///    .await?;
    /// ```
    pub fn prepare_broadcast<M: MessageLike>(
        &self,
        msg: M,
    ) -> impl Future<
        Output = Result<
            MulticastBuilder<'_, impl 'static + Send + Iterator<Item = ChatId>, C, M::Kind>,
            C::Error,
        >,
    > {
        self.prepare_broadcast_with(msg, |_| true)
    }

    /// Generate a [MulticastBuilder] that is ready to send messages to chats matching the filter
    ///
    /// ```rust
    /// bot.prepare_broadcast_with("What do you think about this logo?", |chat| chat.is_direct())
    ///    .await
    ///    .with_image(Image::new("logo.jpg"))
    ///    .deliver()
    ///    .await?;
    /// ```
    pub fn prepare_broadcast_with<M, F>(
        &self,
        msg: M,
        f: F,
    ) -> impl Future<
        Output = Result<
            MulticastBuilder<'_, impl 'static + Send + Iterator<Item = ChatId>, C, M::Kind>,
            C::Error,
        >,
    >
    where
        F: 'static + Send + FnMut(&ChatId) -> bool,
        M: MessageLike,
    {
        let (msg, kind) = msg.into_builder_parts();
        self.chat_ids_with(f).map_ok(move |ids| MulticastBuilder {
            client: self.client(),
            chat_ids: ids,
            ttl: None,
            sign: false,
            msg,
            kind,
        })
    }

    pub fn update_msg<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
        new_content: MsgContent,
    ) -> impl Future<Output = Result<ApiUpdateChatItemResponse, C::Error>> {
        self.client.update_message(chat_id, message_id, new_content)
    }

    pub fn delete_msg<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
        mode: CIDeleteMode,
    ) -> impl Future<Output = Result<Arc<ChatItemsDeletedResponse>, C::Error>> {
        self.client.delete_message(chat_id, message_id, mode)
    }

    pub fn batch_delete_msgs<CID: Into<ChatId>, I: IntoIterator<Item = MessageId>>(
        &self,
        chat_id: CID,
        message_ids: I,
        mode: CIDeleteMode,
    ) -> impl Future<Output = Result<Arc<ChatItemsDeletedResponse>, C::Error>> {
        self.client
            .batch_delete_messages(chat_id, message_ids, mode)
    }

    /// Applies multiple reactions to a message. Returns one result per reaction.
    pub fn batch_msg_reactions<
        CID: Into<ChatId>,
        MID: Into<MessageId>,
        I: IntoIterator<Item = Reaction>,
    >(
        &self,
        chat_id: CID,
        message_id: MID,
        reactions: I,
    ) -> impl Future<Output = Vec<Result<Arc<ChatItemReactionResponse>, C::Error>>> {
        self.client
            .batch_message_reactions(chat_id, message_id, reactions)
    }

    pub fn update_msg_reaction<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
        reaction: Reaction,
    ) -> impl Future<Output = Vec<Result<Arc<ChatItemReactionResponse>, C::Error>>> {
        self.client
            .update_message_reaction(chat_id, message_id, reaction)
    }

    /// Starts background file download. Catch `RcvFile*` events to track the progress
    pub fn accept_file<FID: Into<FileId>>(&self, file_id: FID) -> AcceptFileBuilder<'_, C> {
        self.client.accept_file(file_id)
    }

    pub fn reject_file<FID: Into<FileId>>(
        &self,
        file_id: FID,
    ) -> impl Future<Output = Result<CancelFileResponse, C::Error>> {
        self.client.reject_file(file_id)
    }

    pub fn delete_chat<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        mode: DeleteMode,
    ) -> impl Future<Output = Result<ApiDeleteChatResponse, C::Error>> {
        self.client.delete_chat(chat_id, mode)
    }

    /// Create a new group. The bot's user becomes the owner.
    pub fn create_group(
        &self,
        profile: GroupProfile,
    ) -> impl Future<Output = Result<Arc<GroupCreatedResponse>, C::Error>> {
        self.client.create_group(self.user_id(), profile)
    }

    /// Create a new public group with relay members. The bot's user becomes the owner.
    /// Relay IDs can be obtained from [`Bot::default_relays`]
    pub fn create_public_group<I: IntoIterator<Item = RelayId>>(
        &self,
        relay_ids: I,
        profile: GroupProfile,
    ) -> impl Future<Output = Result<ApiNewPublicGroupResponse, C::Error>> {
        self.client
            .create_public_group(self.user_id(), relay_ids, profile)
    }

    /// Enable or disable automatically accepting contacts from group members.
    pub fn set_auto_accept_member_contacts(
        &self,
        on: bool,
    ) -> impl Future<Output = Result<Arc<CmdOkResponse>, C::Error>> {
        self.client
            .set_auto_accept_member_contacts(self.user_id(), on)
    }

    /// Enable or disable automatically accepting group invitations.
    pub fn set_auto_accept_group_invitations(
        &self,
        on: bool,
    ) -> impl Future<Output = Result<Arc<CmdOkResponse>, C::Error>> {
        self.client
            .set_auto_accept_group_invitations(self.user_id(), on)
    }

    /// Share the bot's address card into a chat.
    pub fn share_address<CID: Into<ChatId>>(
        &self,
        to: CID,
    ) -> impl Future<Output = Result<Arc<ChatMsgContentResponse>, C::Error>> {
        self.client.share_address(to)
    }

    /// Share the content of one chat into another chat.
    pub fn share_chat_content<SRC: Into<ChatId>, DST: Into<ChatId>>(
        &self,
        from: SRC,
        to: DST,
    ) -> impl Future<Output = Result<Arc<ChatMsgContentResponse>, C::Error>> {
        self.client.share_chat_content(from, to)
    }

    /// Verify the SimpleX name domain of a group.
    pub fn verify_group_domain<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = Result<Arc<GroupDomainVerifiedResponse>, C::Error>> {
        self.client.verify_group_domain(group_id)
    }

    /// Send a reply to a received service request.
    pub fn send_service_response(
        &self,
        request_id: String,
        response_data: JsonObject,
    ) -> impl Future<Output = Result<Arc<ServiceReplyAcceptedResponse>, C::Error>> {
        self.client
            .send_service_response(self.user_id(), request_id, response_data)
    }

    /// Sends a group invitation to a contact.
    pub fn add_member<GID: Into<GroupId>, CID: Into<ContactId>>(
        &self,
        group_id: GID,
        contact_id: CID,
        role: GroupMemberRole,
    ) -> impl Future<Output = Result<Arc<SentGroupInvitationResponse>, C::Error>> {
        self.client.add_member(group_id, contact_id, role)
    }

    /// Accepts a pending group invitation.
    pub fn join_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = Result<Arc<UserAcceptedGroupSentResponse>, C::Error>> {
        self.client.join_group(group_id)
    }

    /// Confirms a pending group membership request.
    pub fn accept_member<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = Result<Arc<MemberAcceptedResponse>, C::Error>> {
        self.client.accept_member(group_id, member_id, role)
    }

    pub fn set_members_role<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
        role: GroupMemberRole,
    ) -> impl Future<Output = Result<Arc<MembersRoleUserResponse>, C::Error>> {
        self.client.set_members_role(group_id, member_ids, role)
    }

    pub fn set_member_role<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = Result<Arc<MembersRoleUserResponse>, C::Error>> {
        self.client.set_member_role(group_id, member_id, role)
    }

    /// Blocks members so their messages are hidden for everyone in the group.
    pub fn block_members_for_all<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = Result<Arc<MembersBlockedForAllUserResponse>, C::Error>> {
        self.client.block_members_for_all(group_id, member_ids)
    }

    /// Reverses a previous [`block_members_for_all`](Self::block_members_for_all).
    pub fn unblock_members_for_all<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = Result<Arc<MembersBlockedForAllUserResponse>, C::Error>> {
        self.client.unblock_members_for_all(group_id, member_ids)
    }

    /// Blocks a member so their messages are hidden for everyone in the group.
    pub fn block_member_for_all<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = Result<Arc<MembersBlockedForAllUserResponse>, C::Error>> {
        self.client.block_member_for_all(group_id, member_id)
    }

    /// Reverses a previous [`block_member_for_all`](Self::block_member_for_all).
    pub fn unblock_member_for_all<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = Result<Arc<MembersBlockedForAllUserResponse>, C::Error>> {
        self.client.unblock_member_for_all(group_id, member_id)
    }

    /// Removes members from the group, preserving their past messages.
    pub fn remove_members<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = Result<Arc<UserDeletedMembersResponse>, C::Error>> {
        self.client.remove_members(group_id, member_ids)
    }

    /// Removes members from the group and deletes their messages.
    pub fn remove_members_with_messages<GID: Into<GroupId>, I: IntoIterator<Item = MemberId>>(
        &self,
        group_id: GID,
        member_ids: I,
    ) -> impl Future<Output = Result<Arc<UserDeletedMembersResponse>, C::Error>> {
        self.client
            .remove_members_with_messages(group_id, member_ids)
    }

    /// Removes a member from the group, preserving their past messages.
    pub fn remove_member<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = Result<Arc<UserDeletedMembersResponse>, C::Error>> {
        self.client.remove_member(group_id, member_id)
    }

    /// Removes a member from the group and deletes their messages.
    pub fn remove_member_with_messages<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = Result<Arc<UserDeletedMembersResponse>, C::Error>> {
        self.client.remove_member_with_messages(group_id, member_id)
    }

    pub fn leave_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = Result<Arc<LeftMemberUserResponse>, C::Error>> {
        self.client.leave_group(group_id)
    }

    pub fn list_members<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = Result<Vec<GroupMember>, C::Error>> {
        self.client.list_members(group_id)
    }

    /// Deletes messages for all group members. Requires admin or owner role.
    pub fn moderate_messages<GID: Into<GroupId>, I: IntoIterator<Item = MessageId>>(
        &self,
        group_id: GID,
        message_ids: I,
    ) -> impl Future<Output = Result<Arc<ChatItemsDeletedResponse>, C::Error>> {
        self.client.moderate_messages(group_id, message_ids)
    }

    /// Deletes a message for all group members. Requires admin or owner role.
    pub fn moderate_message<GID: Into<GroupId>, MID: Into<MessageId>>(
        &self,
        group_id: GID,
        message_id: MID,
    ) -> impl Future<Output = Result<Arc<ChatItemsDeletedResponse>, C::Error>> {
        self.client.moderate_message(group_id, message_id)
    }

    pub fn update_group_profile<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        profile: GroupProfile,
    ) -> impl Future<Output = Result<Arc<GroupUpdatedResponse>, C::Error>> {
        self.client.update_group_profile(group_id, profile)
    }

    /// *WARN:* the current impl does full group scan because the Bot API doesn't expose a method to
    /// get group profile by ID.
    pub async fn update_group_profile_with<GID, F>(
        &self,
        group_id: GID,
        updater: F,
    ) -> Result<Arc<GroupUpdatedResponse>, C::Error>
    where
        GID: Into<GroupId>,
        F: FnOnce(&mut GroupProfile),
    {
        let group_id = group_id.into();
        let groups = self.groups().await?;
        let Some(group) = groups.into_iter().find(|g| g.group_id == group_id.raw()) else {
            return Err(BadResponseError::Undocumented(serde_json::json!({
                "type": "groupNotFound",
                "groupId": group_id.raw(),
            }))
            .into());
        };
        let mut profile = group.group_profile;
        updater(&mut profile);
        self.update_group_profile(group_id, profile).await
    }

    pub fn update_group_preferences<GID, F>(
        &self,
        group_id: GID,
        updater: F,
    ) -> impl Future<Output = Result<Arc<GroupUpdatedResponse>, C::Error>>
    where
        GID: Into<GroupId>,
        F: FnOnce(&mut GroupPreferences),
    {
        self.update_group_profile_with(group_id, |profile| {
            let mut prefs = extract_group_preferences(&mut profile.group_preferences);
            updater(&mut prefs);
            profile.group_preferences = Some(prefs);
        })
    }

    pub fn set_group_sign_messages<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        on: bool,
    ) -> impl Future<Output = Result<Arc<GroupUpdatedResponse>, C::Error>> {
        self.update_group_preferences(group_id, move |prefs| {
            prefs.sign_messages = if on {
                preferences::group::YES
            } else {
                preferences::group::NO
            };
        })
    }

    /// Stores arbitrary app-defined JSON on the group. Pass `None` to clear it.
    pub fn set_group_custom_data<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        data: Option<JsonObject>,
    ) -> impl Future<Output = Result<Arc<CmdOkResponse>, C::Error>> {
        self.client.set_group_custom_data(group_id, data)
    }

    /// Stores arbitrary app-defined JSON on the contact. Pass `None` to clear it.
    pub fn set_contact_custom_data<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        data: Option<JsonObject>,
    ) -> impl Future<Output = Result<Arc<CmdOkResponse>, C::Error>> {
        self.client.set_contact_custom_data(contact_id, data)
    }

    pub fn create_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        role: GroupMemberRole,
    ) -> impl Future<Output = Result<Arc<GroupLinkCreatedResponse>, C::Error>> {
        self.client.create_group_link(group_id, role)
    }

    /// Changes the default role assigned to members who join via the group link.
    pub fn set_group_link_role<GID: Into<GroupId>>(
        &self,
        group_id: GID,
        role: GroupMemberRole,
    ) -> impl Future<Output = GroupLinkResult<C>> {
        self.client.set_group_link_role(group_id, role)
    }

    pub fn delete_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = Result<Arc<GroupLinkDeletedResponse>, C::Error>> {
        self.client.delete_group_link(group_id)
    }

    pub fn get_group_link<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = GroupLinkResult<C>> {
        self.client.get_group_link(group_id)
    }

    pub fn get_group_relays<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = GetGroupRelaysResponse<C>> {
        self.client.get_group_relays(group_id)
    }

    pub fn add_group_relays<GID: Into<GroupId>, I: IntoIterator<Item = RelayId>>(
        &self,
        group_id: GID,
        relay_ids: I,
    ) -> impl Future<Output = AddGroupRelaysResponse<C>> {
        self.client.add_group_relays(group_id, relay_ids)
    }

    pub fn add_group_relay<GID: Into<GroupId>, RID: Into<RelayId>>(
        &self,
        group_id: GID,
        relay_id: RID,
    ) -> impl Future<Output = AddGroupRelaysResponse<C>> {
        self.client.add_group_relay(group_id, relay_id)
    }

    /// Get chats with time-based pagination. Prefer this over [`Bot::contacts`] / [`Bot::groups`]
    /// for large databases as it avoids loading all records into memory at once.
    pub fn get_chats(
        &self,
        query: ChatListQuery,
        pagination: Option<PaginationByTime>,
    ) -> impl Future<Output = Result<Arc<ApiChatsResponse>, C::Error>> {
        self.client.get_chats(self.user_id(), query, pagination)
    }

    /// Get a list of default user relays
    pub fn default_relays(&self) -> impl Future<Output = Result<Vec<RelayId>, C::Error>> {
        self.client.default_relays()
    }

    /// Accept an incoming remote control session from a SimpleX Desktop client.
    ///
    /// Requires a [`CtrlHandle`](crate::remote::CtrlHandle) installed on the event
    /// stream via [`EventStream::hook_remote_control`](crate::EventStream::hook_remote_control).
    ///
    /// # Deadlock warning
    ///
    /// See [`CtrlHandle::accept_remote_ctrl`](crate::remote::CtrlHandle::accept_remote_ctrl).
    pub fn accept_remote_ctrl(
        &self,
        handle: &crate::remote::CtrlHandle,
        link: &str,
    ) -> impl Future<Output = Result<(), crate::remote::CtrlError<C::Error>>> {
        handle.accept_remote_ctrl(&self.client, link)
    }

    /// Set or remove the SimpleX name registered for the bot's address.
    pub fn set_user_domain(
        &self,
        domain: Option<String>,
    ) -> impl Future<Output = SetUserDomainResponse<C>> {
        self.client.set_user_domain(self.user_id(), domain)
    }

    /// Invite a member from another group into a group. Requires Admin role in the target group
    /// and direct messages allowed in the source group.
    pub fn add_member_via_group<GID: Into<GroupId>, VGID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        via_group_id: VGID,
        member_id: MID,
        role: GroupMemberRole,
    ) -> impl Future<Output = AddMemberViaGroupResponse<C>> {
        self.client
            .add_member_via_group(group_id, via_group_id, member_id, role)
    }

    /// Create a direct message contact with a group member.
    pub fn create_member_contact<GID: Into<GroupId>, MID: Into<MemberId>>(
        &self,
        group_id: GID,
        member_id: MID,
    ) -> impl Future<Output = CreateMemberContactResponse<C>> {
        self.client.create_member_contact(group_id, member_id)
    }

    /// Send a direct message invitation to a group member contact. Pass `None` for no message.
    pub fn send_member_contact_invitation<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
        msg: Option<MsgContent>,
    ) -> impl Future<Output = SendMemberContactInvitationResponse<C>> {
        self.client.send_member_contact_invitation(contact_id, msg)
    }

    /// Prepare a contact chat from link data before connecting.
    pub fn prepare_contact(
        &self,
        conn_link: CreatedConnLink,
        contact_data: ContactShortLinkData,
    ) -> impl Future<Output = PrepareContactResponse<C>> {
        self.client
            .prepare_contact(self.user_id(), conn_link, contact_data)
    }

    /// Prepare a group chat from link data before connecting.
    pub fn prepare_group(
        &self,
        conn_link: CreatedConnLink,
        group_data: GroupShortLinkData,
    ) -> impl Future<Output = PrepareGroupResponse<C>> {
        self.client
            .prepare_group(self.user_id(), conn_link, group_data)
    }

    /// Connect to a prepared contact.
    pub fn connect_prepared_contact<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
    ) -> impl Future<Output = ConnectPreparedContactResponse<C>> {
        self.client.connect_prepared_contact(contact_id)
    }

    /// Connect to a prepared group.
    pub fn connect_prepared_group<GID: Into<GroupId>>(
        &self,
        group_id: GID,
    ) -> impl Future<Output = ConnectPreparedGroupResponse<C>> {
        self.client.connect_prepared_group(group_id)
    }

    /// Connect to an existing contact via their profile address.
    pub fn connect_contact_via_address<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
    ) -> impl Future<Output = ConnectContactViaAddressResponse<C>> {
        self.client
            .connect_contact_via_address(self.user_id(), contact_id)
    }

    /// Fetch chat messages with pagination.
    pub fn get_chat<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        pagination: ChatPagination,
    ) -> impl Future<Output = GetChatResponse<C>> {
        self.client.get_chat(chat_id, pagination)
    }

    /// Fetch chat messages filtered by content type.
    pub fn get_chat_filtered<CID: Into<ChatId>>(
        &self,
        chat_id: CID,
        pagination: ChatPagination,
        content_tag: MsgContentTag,
    ) -> impl Future<Output = GetChatResponse<C>> {
        self.client
            .get_chat_filtered(chat_id, pagination, content_tag)
    }

    /// Mark multiple messages as read.
    pub fn mark_messages_read<CID: Into<ChatId>, I: IntoIterator<Item = MessageId>>(
        &self,
        chat_id: CID,
        message_ids: I,
    ) -> impl Future<Output = MarkMessagesReadResponse<C>> {
        self.client.mark_messages_read(chat_id, message_ids)
    }

    /// Mark a single message as read.
    pub fn mark_message_read<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
    ) -> impl Future<Output = MarkMessagesReadResponse<C>> {
        self.client.mark_message_read(chat_id, message_id)
    }

    /// Get contact information and connection statistics.
    pub fn contact_info<CID: Into<ContactId>>(
        &self,
        contact_id: CID,
    ) -> impl Future<Output = ContactInfoResult<C>> {
        self.client.contact_info(contact_id)
    }

    /// Get detailed information about a specific message.
    pub fn get_message_info<CID: Into<ChatId>, MID: Into<MessageId>>(
        &self,
        chat_id: CID,
        message_id: MID,
    ) -> impl Future<Output = GetMessageInfoResponse<C>> {
        self.client.get_message_info(chat_id, message_id)
    }

    /// Get the current network configuration.
    pub fn network_config(&self) -> impl Future<Output = NetworkConfigResult<C>> {
        self.client.network_config()
    }

    /// Set network configuration.
    pub fn set_network_config(
        &self,
        config: NetworkConfig,
    ) -> impl Future<Output = SetNetworkConfigResponse<C>> {
        self.client.set_network_config(config)
    }

    /// Update the current network config(passed in the closure)
    pub fn update_network_config<F: FnOnce(&mut NetworkConfig)>(
        &self,
        f: F,
    ) -> impl Future<Output = SetNetworkConfigResponse<C>> {
        self.client.update_network_config(f)
    }

    /// Get user servers and chat relays grouped by operator.
    pub fn get_user_servers(&self) -> impl Future<Output = GetUserServersResponse<C>> {
        self.client.get_user_servers(self.user_id())
    }
}

#[cfg(feature = "xftp")]
impl<C: crate::xftp::XftpExt> Bot<C> {
    pub fn download_file<FID: Into<FileId>>(
        &self,
        file_id: FID,
    ) -> crate::xftp::DownloadFileBuilder<'_, C> {
        self.client.download_file(file_id)
    }
}

#[cfg(feature = "websocket")]
impl crate::ws::Bot {
    pub fn shutdown(self) -> impl Future<Output = ()> {
        self.client.disconnect()
    }
}

#[cfg(feature = "ffi")]
impl crate::ffi::Bot {
    pub fn shutdown(self) -> impl Future<Output = ()> {
        self.client.disconnect()
    }
}

/// How the public address of a bot takes contact requests
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accept {
    pub mode: AcceptMode,
    /// Sent to each new contact
    pub welcome: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceptMode {
    /// SimpleX accepts the requests
    Auto,
    /// The bot accepts or rejects the requests
    Manual,
}

/// Passed to [`Bot::init`] to configure bot identity and startup behaviour.
///
/// # What a launch changes
///
/// A launch makes the bot look like its settings: what is left out is reset to its default. This
/// applies to [`Bot::init`], both `BotBuilder`s and the bot farm methods that take these settings.
///
/// The address is the exception, a launch never deletes it, because a deleted address can't be
/// restored:
///
/// | Settings             | No address yet        | Address exists |
/// |----------------------|-----------------------|----------------|
/// | Without `accept`     | None is created       | Kept, published or not as before. Auto accept is turned off and the welcome message is removed |
/// | With `auto_accept`   | Created and published | Kept and published. Auto accept is on, with the given welcome message or none |
/// | With `manual_accept` | Created and published | Kept and published. Auto accept is off, with the given welcome message or none |
///
/// Unless auto accept is on, contact requests arrive as
/// [`crate::events::ReceivedContactRequest`] and wait until the bot answers them. To delete the
/// address call [`Bot::delete_address`], which makes the bot unreachable through it.
#[derive(Debug, Clone)]
pub struct BotSettings {
    pub display_name: BotName,
    /// How the public address takes contact requests. `None` neither creates nor deletes one
    pub accept: Option<Accept>,
    pub profile_settings: Option<BotProfileSettings>,
    pub avatar: Option<ImagePreview>,
    pub bio: Option<String>,
    pub description: Option<String>,
}

impl BotSettings {
    pub fn new(display_name: impl Into<BotName>) -> Self {
        Self {
            display_name: display_name.into(),
            accept: None,
            profile_settings: None,
            avatar: None,
            bio: None,
            description: None,
        }
    }

    /// Replace a display name that SimpleX doesn't accept with the `valid_name` it offers
    fn correct_name(&mut self, valid_name: String) {
        match &mut self.display_name {
            BotName::Current(name) | BotName::Rename { to: name, .. } => *name = valid_name,
        }
    }

    pub fn with_avatar(mut self, avatar: ImagePreview) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn with_bio(mut self, bio: impl Into<String>) -> Self {
        self.bio = Some(bio.into());
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Create a public auto-accepting address during the intialisation. See
    /// [what a launch changes](BotSettings#what-a-launch-changes)
    pub fn auto_accept(self) -> Self {
        self.with_accept(AcceptMode::Auto, None)
    }

    /// Create a public auto-accepting address with a welcome meesage during the intialisation. See
    /// [what a launch changes](BotSettings#what-a-launch-changes)
    pub fn auto_accept_with(self, welcome_message: impl Into<String>) -> Self {
        self.with_accept(AcceptMode::Auto, Some(welcome_message.into()))
    }

    /// Create a public address whose contact requests the bot answers itself. See
    /// [what a launch changes](BotSettings#what-a-launch-changes)
    pub fn manual_accept(self) -> Self {
        self.with_accept(AcceptMode::Manual, None)
    }

    /// [`Self::manual_accept`] with a welcome message, which SimpleX sends to a contact when the
    /// bot accepts it
    pub fn manual_accept_with(self, welcome_message: impl Into<String>) -> Self {
        self.with_accept(AcceptMode::Manual, Some(welcome_message.into()))
    }

    fn with_accept(mut self, mode: AcceptMode, welcome: Option<String>) -> Self {
        self.accept = Some(Accept { mode, welcome });
        self
    }

    pub fn with_profile_settings(mut self, settings: BotProfileSettings) -> Self {
        self.profile_settings = Some(settings);
        self
    }

    /// Applies `new_settings` keeping old values where `new_settings` fields are unset.
    pub fn merge_profile_settings(mut self, new_settings: BotProfileSettings) -> Self {
        let Some(old_settings) = self.profile_settings else {
            return self.with_profile_settings(new_settings);
        };

        match (old_settings, new_settings) {
            (
                BotProfileSettings::FullProfile(old_profile),
                BotProfileSettings::FullProfile(new_profile),
            ) => {
                self.profile_settings = Some(BotProfileSettings::FullProfile(merge_profiles(
                    old_profile,
                    new_profile,
                )));

                self
            }
            (
                BotProfileSettings::FullProfile(mut old_profile),
                BotProfileSettings::Preferences(new_preferences),
            ) => {
                old_profile.preferences =
                    merge_opt_preferences(old_profile.preferences, Some(new_preferences));

                self.profile_settings = Some(BotProfileSettings::FullProfile(old_profile));
                self
            }
            (
                BotProfileSettings::Preferences(old_preferences),
                BotProfileSettings::FullProfile(mut new_profile),
            ) => {
                new_profile.preferences =
                    merge_opt_preferences(Some(old_preferences), new_profile.preferences);

                self.profile_settings = Some(BotProfileSettings::FullProfile(new_profile));
                self
            }
            (
                BotProfileSettings::Preferences(old_preferences),
                BotProfileSettings::Preferences(new_preferences),
            ) => {
                self.profile_settings = Some(BotProfileSettings::Preferences(merge_preferences(
                    old_preferences,
                    new_preferences,
                )));

                self
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum BotName {
    Current(String),
    Rename { from: Vec<String>, to: String },
}

impl<S: Into<String>> From<S> for BotName {
    fn from(name: S) -> Self {
        BotName::Current(name.into())
    }
}

impl BotName {
    pub fn new(name: impl Into<String>) -> Self {
        Self::Current(name.into())
    }

    pub fn rename<S: Into<String>>(
        from: impl IntoIterator<Item = S>,
        to: impl Into<String>,
    ) -> Self {
        let from = from.into_iter().map(|s| s.into()).collect();
        let to = to.into();
        Self::Rename { from, to }
    }

    pub(crate) fn current(&self) -> String {
        match self {
            Self::Current(name) | Self::Rename { from: _, to: name } => name.clone(),
        }
    }

    pub(crate) fn matches_new(&self, name: &String) -> bool {
        match self {
            Self::Current(current) => current == name,
            Self::Rename { from: _, to } => to == name,
        }
    }

    pub(crate) fn matches_old(&self, name: &String) -> bool {
        match self {
            Self::Current(current) => current == name,
            Self::Rename { from, to: _ } => from.contains(name),
        }
    }

    #[cfg(feature = "farm")]
    pub(crate) fn matches(&self, name: &String) -> bool {
        match self {
            Self::Current(current) => current == name,
            Self::Rename { from, to } => to == name || from.contains(name),
        }
    }

    /// - Matches the current user name with the highest priority.
    /// - Otherwise matches the first user to rename.
    /// - Returns None if no matches were found.
    pub(crate) fn match_user<'a>(&self, users: &'a mut [UserInfo]) -> Option<&'a mut User> {
        let mut existing_user = None;

        for info in users {
            if self.matches_new(&info.user.profile.display_name) {
                existing_user = Some(&mut info.user);
                break;
            }

            if self.matches_old(&info.user.profile.display_name) {
                existing_user.get_or_insert(&mut info.user);
            }
        }

        existing_user
    }
}

// ~350 vs ~650 bytes
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum BotProfileSettings {
    /// Use the default profile with these preferences. The other fields come from
    /// [`BotSettings`], or are reset to their defaults.
    Preferences(Preferences),
    /// Use this profile. Its display name is ignored in favour of the name in [`BotSettings`], and
    /// its address link is managed by the bot. An empty avatar, bio or description is taken from
    /// the settings.
    FullProfile(Profile),
}

fn extract_address(link: &CreatedConnLink) -> String {
    link.conn_short_link
        .clone()
        .unwrap_or_else(|| link.conn_full_link.clone())
}

fn extract_profile(local: &mut LocalProfile) -> Profile {
    Profile {
        display_name: std::mem::take(&mut local.display_name),
        full_name: std::mem::take(&mut local.full_name),
        short_descr: local.short_descr.take(),
        description: local.description.take(),
        image: local.image.take(),
        contact_link: local.contact_link.take(),
        contact_domain: local.contact_domain.take(),
        preferences: local.preferences.take(),
        peer_type: local.peer_type.take(),
        badge: None,
        undocumented: std::mem::take(&mut local.undocumented),
    }
}

fn extract_group_preferences(prefs: &mut Option<GroupPreferences>) -> GroupPreferences {
    match prefs.as_mut() {
        Some(p) => GroupPreferences {
            timed_messages: p.timed_messages.take(),
            direct_messages: p.direct_messages.take(),
            full_delete: p.full_delete.take(),
            reactions: p.reactions.take(),
            voice: p.voice.take(),
            files: p.files.take(),
            simplex_links: p.simplex_links.take(),
            reports: p.reports.take(),
            history: p.history.take(),
            support: p.support.take(),
            sessions: p.sessions.take(),
            comments: p.comments.take(),
            sign_messages: p.sign_messages.take(),
            commands: p.commands.take(),
            undocumented: std::mem::take(&mut p.undocumented),
        },
        None => GroupPreferences {
            timed_messages: None,
            direct_messages: None,
            full_delete: None,
            reactions: None,
            voice: None,
            files: None,
            simplex_links: None,
            reports: None,
            history: None,
            support: None,
            sessions: None,
            comments: None,
            sign_messages: None,
            commands: None,
            undocumented: Default::default(),
        },
    }
}

fn extract_preferences(preferences: &mut Option<Preferences>) -> Preferences {
    match preferences.as_mut() {
        Some(prefs) => Preferences {
            timed_messages: prefs.timed_messages.take(),
            full_delete: prefs.full_delete.take(),
            reactions: prefs.reactions.take(),
            voice: prefs.voice.take(),
            files: prefs.files.take(),
            calls: prefs.calls.take(),
            sessions: prefs.sessions.take(),
            commands: prefs.commands.take(),
            undocumented: std::mem::take(&mut prefs.undocumented),
        },
        None => Preferences {
            timed_messages: None,
            full_delete: None,
            reactions: None,
            voice: None,
            files: None,
            calls: None,
            sessions: None,
            commands: None,
            undocumented: Default::default(),
        },
    }
}

fn merge_profiles(mut old: Profile, new: Profile) -> Profile {
    old.display_name = new.display_name;
    old.full_name = new.full_name;
    old.short_descr = new.short_descr.or(old.short_descr);
    old.description = new.description.or(old.description);
    old.image = new.image.or(old.image);
    old.contact_link = new.contact_link.or(old.contact_link);
    old.preferences = merge_opt_preferences(old.preferences, new.preferences);
    old.peer_type = new.peer_type.or(old.peer_type);
    old.badge = new.badge.or(old.badge);
    old.contact_domain = new.contact_domain.or(old.contact_domain);

    old
}

fn merge_opt_preferences(
    old: Option<Preferences>,
    new: Option<Preferences>,
) -> Option<Preferences> {
    match (old, new) {
        (Some(old_prefs), Some(new_prefs)) => Some(merge_preferences(old_prefs, new_prefs)),
        (old_prefs, new_prefs) => new_prefs.or(old_prefs),
    }
}

fn merge_preferences(mut old: Preferences, new: Preferences) -> Preferences {
    old.timed_messages = new.timed_messages.or(old.timed_messages);
    old.full_delete = new.full_delete.or(old.full_delete);
    old.reactions = new.reactions.or(old.reactions);
    old.voice = new.voice.or(old.voice);
    old.files = new.files.or(old.files);
    old.calls = new.calls.or(old.calls);
    old.sessions = new.sessions.or(old.sessions);
    old.commands = new.commands.or(old.commands);
    old
}

/// The name SimpleX tried to create a user with, if it is taken and differs from the `requested` one
fn corrected_name<E: ClientApiError>(error: &E, requested: &str) -> Option<String> {
    let taken = error.bad_response()?.chat_error()?.error()?.user_exists()?;
    (taken != requested).then(|| taken.clone())
}
