//! A global DB lease manager that ensures that:
//!
//! a) Every instance within a process has an exclusive access to its database file
//! b) The DB is properly cleaned-up when the instance is no longer in-use
//! c) The DB access race when restarting the same chat instance within a process is resolved gracefully

use tokio::sync::watch;

use crate::InitError;

use std::{
    collections::{BTreeMap, btree_map::Entry},
    ffi::OsString,
    path::{self, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

type SharedState = Arc<watch::Sender<State>>;

static OPEN_DATABASES: Mutex<BTreeMap<PathBuf, SharedState>> = Mutex::new(BTreeMap::new());

/// Reserves the database until the returned lease is dropped. Waits if the previous instance is
/// closing and fails if it's still in use.
pub async fn open(prefix: &str) -> Result<(DatabaseLease, Arc<DatabaseUser>), InitError> {
    let path = database_path(prefix);

    loop {
        let mut previous = match open_databases().entry(path.clone()) {
            Entry::Vacant(entry) => {
                let state = Arc::new(watch::Sender::new(State::InUse));
                entry.insert(Arc::clone(&state));

                let user = Arc::new(DatabaseUser(Arc::clone(&state)));
                return Ok((DatabaseLease { path, state }, user));
            }
            Entry::Occupied(entry) => entry.get().subscribe(),
        };

        if *previous.borrow() == State::InUse {
            return Err(InitError::DatabaseInUse);
        }

        let _ = previous.wait_for(|state| *state == State::Closed).await;
    }
}

/// The worker's side of an open database. Must be dropped after the chat handles.
pub struct DatabaseLease {
    path: PathBuf,
    state: SharedState,
}

impl Drop for DatabaseLease {
    fn drop(&mut self) {
        open_databases().remove(&self.path);
        self.state.send_replace(State::Closed);
    }
}

/// The clients' side of an open database. Once it's dropped the worker is bound to close the
/// database, even if it hasn't noticed that yet.
pub struct DatabaseUser(SharedState);

impl DatabaseUser {
    pub fn release(&self) {
        // Clients can outlive the database, and `Closed` must stay visible to those who wait for it
        self.0.send_if_modified(|state| {
            let in_use = *state == State::InUse;
            if in_use {
                *state = State::Closing;
            }
            in_use
        });
    }
}

impl Drop for DatabaseUser {
    fn drop(&mut self) {
        self.release();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    InUse,
    Closing,
    Closed,
}

fn open_databases() -> MutexGuard<'static, BTreeMap<PathBuf, SharedState>> {
    OPEN_DATABASES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The same path for every spelling of the prefix. Directories which don't exist yet can't be
/// symlinks, so only the existing part is resolved.
fn database_path(prefix: &str) -> PathBuf {
    // The prefixes `bot` and `bot/` name different files, so the path must include the suffix
    let file = PathBuf::from(format!("{prefix}_chat.db"));
    let file = path::absolute(&file).unwrap_or(file);

    let mut missing: Vec<OsString> = file
        .file_name()
        .map(ToOwned::to_owned)
        .into_iter()
        .collect();

    for dir in file.ancestors().skip(1) {
        if let Ok(resolved) = dir.canonicalize() {
            return missing
                .iter()
                .rev()
                .fold(resolved, |path, name| path.join(name));
        }

        missing.extend(dir.file_name().map(ToOwned::to_owned));
    }

    file
}

#[cfg(test)]
mod tests {
    use super::{database_path, open};
    use crate::InitError;

    use std::{sync::Arc, time::Duration};

    const SHORT: Duration = Duration::from_millis(50);

    #[tokio::test]
    async fn a_database_in_use_is_rejected() {
        let (lease, user) = open("unit/in_use").await.unwrap();

        let second = open("./unit//in_use").await;
        assert!(matches!(second.err(), Some(InitError::DatabaseInUse)));
        assert!(open("unit/in_use_other").await.is_ok());

        drop((lease, user));
        assert!(open("unit/in_use").await.is_ok());
    }

    #[tokio::test]
    async fn a_closing_database_is_awaited() {
        let (lease, user) = open("unit/closing").await.unwrap();
        // A clone of a disconnected client
        let outliving = Arc::clone(&user);
        user.release();

        let mut reopened = tokio::spawn(open("unit/closing"));
        assert!(tokio::time::timeout(SHORT, &mut reopened).await.is_err());

        drop(lease);
        drop((user, outliving));
        assert!(reopened.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn dropping_every_user_starts_closing() {
        let (lease, user) = open("unit/dropped").await.unwrap();
        drop(user);

        assert!(
            tokio::time::timeout(SHORT, open("unit/dropped"))
                .await
                .is_err()
        );

        drop(lease);
        assert!(open("unit/dropped").await.is_ok());
    }

    #[test]
    fn prefixes_of_different_files_have_different_paths() {
        assert_ne!(database_path("unit/bot"), database_path("unit/bot/"));
        assert_ne!(database_path("unit/bot"), database_path("unit/bot2"));
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_directories_are_resolved() {
        let dir = std::path::Path::new("./test_db/unit/symlink");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir.join("real")).unwrap();
        std::os::unix::fs::symlink("real", dir.join("link")).unwrap();

        assert_eq!(
            database_path("./test_db/unit/symlink/real/new/bot"),
            database_path("test_db/unit/symlink/link/new/bot")
        );
    }
}
