#![doc = include_str!("../README.md")]

use serde::Deserialize;

use std::{
    ffi::{CStr, CString, NulError, c_char, c_int, c_void},
    mem::ManuallyDrop,
    num::NonZeroU16,
    sync::{Arc, Once},
    time::Duration,
};

/// TODO: expose more methods on demand
#[allow(unused)]
#[allow(non_camel_case_types)]
mod bindings;

static HASKELL_RUNTIME: Once = Once::new();

const MIN_WAIT: Duration = Duration::from_millis(1);
const MAX_WAIT: Duration = Duration::from_mins(30);

/// A SimpleX chat instance.
///
/// Dropping it stops the chat and closes its database. Only one instance per database prefix may
/// be alive at a time.
///
/// Keep receiving events for as long as you send commands. Events queue up until received, and
/// [`send_cmd`](Self::send_cmd) can block forever once the queue is full. To receive on a separate
/// thread, [`split`](Self::split) the instance.
pub struct SimpleXChat(Handle);

impl SimpleXChat {
    pub fn init(
        db_path: String,
        db_key: String,
        migration: MigrationConfirmation,
    ) -> Result<Self, InitError> {
        Self::open(db_path, db_key, migration, None)
    }

    /// [`init`](Self::init) with a custom [`QueueSize`].
    pub fn init_with_queue_size(
        db_path: String,
        db_key: String,
        migration: MigrationConfirmation,
        queue_size: QueueSize,
    ) -> Result<Self, InitError> {
        Self::open(db_path, db_key, migration, Some(queue_size))
    }

    /// Splits the instance into a handle that sends commands and a handle that receives events,
    /// so that each can live on its own thread. The chat is stopped and closed once both are gone.
    pub fn split(self) -> (CommandHandle, ReceiveHandle) {
        let handle = Arc::new(self.0);
        (CommandHandle(Arc::clone(&handle)), ReceiveHandle(handle))
    }

    pub fn send_cmd(&mut self, cmd: String) -> Result<String, CallError> {
        // SAFETY: `&mut self` is the only way to send, so no other command is running
        unsafe { self.0.send_cmd(cmd) }
    }

    /// [`recv_msg_wait`](Self::recv_msg_wait) with the minimum wait of 1 ms.
    pub fn try_recv_msg(&mut self) -> Result<String, CallError> {
        self.recv_msg_wait(MIN_WAIT)
    }

    /// Waits up to `wait` for the next event and returns an empty string if none arrives. `wait` is
    /// clamped to the range from 1 ms to 30 minutes.
    pub fn recv_msg_wait(&mut self, wait: Duration) -> Result<String, CallError> {
        self.0.recv_msg_wait(wait)
    }

    /// Stops the chat and closes its database. Unlike dropping, reports a failure to close.
    pub fn close(self) -> Result<(), CloseError> {
        self.0.close()
    }

    fn open(
        db_path: String,
        db_key: String,
        migration: MigrationConfirmation,
        queue_size: Option<QueueSize>,
    ) -> Result<Self, InitError> {
        HASKELL_RUNTIME.call_once(haskell_init);

        let db_path = CString::new(db_path).map_err(CallError::NullByteInput)?;
        let db_key = CString::new(db_key).map_err(CallError::NullByteInput)?;
        let mut ctrl: bindings::chat_ctrl = std::ptr::null_mut();

        let mut c_res = match queue_size {
            // SAFETY: the strings are null-terminated and outlive the call, `ctrl` is writable
            Some(QueueSize(size)) => unsafe {
                bindings::chat_migrate_init_queue(
                    db_path.as_ptr(),
                    db_key.as_ptr(),
                    migration.as_cstr().as_ptr(),
                    c_int::from(size.get()),
                    &mut ctrl,
                )
            },
            // SAFETY: the strings are null-terminated and outlive the call, `ctrl` is writable
            None => unsafe {
                bindings::chat_migrate_init(
                    db_path.as_ptr(),
                    db_key.as_ptr(),
                    migration.as_cstr().as_ptr(),
                    &mut ctrl,
                )
            },
        };

        // Take ownership before parsing the response so that every early return closes it
        let chat = (!ctrl.is_null()).then(|| Self(Handle(ctrl)));
        let string = c_res_to_string(&mut c_res)?;

        #[derive(Deserialize)]
        struct Response<'a> {
            #[serde(borrow, rename = "type")]
            type_: &'a str,
        }

        let response: Response<'_> =
            serde_json::from_str(&string).map_err(CallError::InvalidJson)?;

        match chat {
            Some(chat) if response.type_ == "ok" => Ok(chat),
            _ => {
                let error = serde_json::from_str(&string).map_err(CallError::InvalidJson)?;
                Err(InitError::DbError(error))
            }
        }
    }
}

/// The sending half of a [split](SimpleXChat::split) chat instance.
///
/// A command can block until events are received, see [`ReceiveHandle`].
pub struct CommandHandle(Arc<Handle>);

impl CommandHandle {
    pub fn send_cmd(&mut self, cmd: String) -> Result<String, CallError> {
        // SAFETY: there is one `CommandHandle` per controller and it's borrowed mutably, so no
        // other command is running
        unsafe { self.0.send_cmd(cmd) }
    }

    /// Releases the handle. If the [`ReceiveHandle`] is already gone, stops the chat, closes its
    /// database and returns the result. Otherwise returns `None`.
    pub fn close(self) -> Option<Result<(), CloseError>> {
        Arc::into_inner(self.0).map(Handle::close)
    }
}

/// The receiving half of a [split](SimpleXChat::split) chat instance.
///
/// Keep receiving for as long as commands may be sent. After `ReceiveHandle` is dropped,
/// [`CommandHandle::send_cmd`] can block forever. The receiving thread must never block on the
/// sending thread, or both can deadlock.
pub struct ReceiveHandle(Arc<Handle>);

impl ReceiveHandle {
    /// [`recv_msg_wait`](Self::recv_msg_wait) with the minimum wait of 1 ms.
    pub fn try_recv_msg(&mut self) -> Result<String, CallError> {
        self.recv_msg_wait(MIN_WAIT)
    }

    /// Waits up to `wait` for the next event and returns an empty string if none arrives. `wait` is
    /// clamped to the range from 1 ms to 30 minutes.
    pub fn recv_msg_wait(&mut self, wait: Duration) -> Result<String, CallError> {
        self.0.recv_msg_wait(wait)
    }

    /// Releases the handle. If the [`CommandHandle`] is already gone, stops the chat, closes its
    /// database and returns the result. Otherwise returns `None`.
    pub fn close(self) -> Option<Result<(), CloseError>> {
        Arc::into_inner(self.0).map(Handle::close)
    }
}

/// Capacity of the internal queues of a chat instance, including the event queue.
#[derive(Debug, Clone, Copy)]
pub struct QueueSize(pub NonZeroU16);

impl QueueSize {
    pub const DEFAULT: Self = Self::new(4096);

    /// Panics if size == 0
    pub const fn new(size: u16) -> Self {
        Self(NonZeroU16::new(size).expect("queue size is not zero"))
    }

    pub const fn get(self) -> u16 {
        self.0.get()
    }
}

/// Attempts to free memory the Haskell runtime keeps for the current OS thread if it is not needed
/// anymore. Call it before a thread that used this crate exits. Skipping it only leaks that
/// memory.
pub fn thread_done() {
    if HASKELL_RUNTIME.is_completed() {
        // SAFETY: the runtime is initialised
        unsafe { bindings::hs_thread_done() }
    }
}

struct Handle(bindings::chat_ctrl);

// SAFETY: the pointer is a GHC StablePtr with no thread affinity, and the threaded RTS accepts
// calls from any OS thread.
unsafe impl Send for Handle {}

// SAFETY: sending and receiving need `&mut` on their owner, so at most one of each runs at a time,
// and the two may run concurrently. Closing requires sole ownership.
unsafe impl Sync for Handle {}

impl Handle {
    /// # Safety
    ///
    /// No other command may be running on this controller.
    unsafe fn send_cmd(&self, cmd: String) -> Result<String, CallError> {
        let ccmd = CString::new(cmd)?;
        // SAFETY: the controller is open while `self` exists, `ccmd` is a valid C string and the
        // caller rules out concurrent commands
        let mut c_res = unsafe { bindings::chat_send_cmd(self.0, ccmd.as_ptr()) };
        drop(ccmd);
        c_res_to_string(&mut c_res)
    }

    fn recv_msg_wait(&self, wait: Duration) -> Result<String, CallError> {
        // 30 minutes in microseconds fit into `c_int`
        let micros = wait.clamp(MIN_WAIT, MAX_WAIT).as_micros() as c_int;
        // SAFETY: the controller is open while `self` exists
        let mut c_res = unsafe { bindings::chat_recv_msg_wait(self.0, micros) };
        c_res_to_string(&mut c_res)
    }

    fn close(self) -> Result<(), CloseError> {
        let mut handle = ManuallyDrop::new(self);
        // SAFETY: the handle is owned, and `ManuallyDrop` prevents closing it again
        let mut c_res = unsafe { handle.stop_and_close() };
        let error = c_res_to_string(&mut c_res)?;

        if error.is_empty() {
            Ok(())
        } else {
            Err(CloseError::DbError(error))
        }
    }

    /// # Safety
    ///
    /// Must be called at most once, and the controller must not be used afterwards.
    unsafe fn stop_and_close(&mut self) -> *mut c_char {
        // SAFETY: `&mut self` means no other call is running, the command is a valid C string
        unsafe {
            let stopped = bindings::chat_send_cmd(self.0, c"/_stop".as_ptr());
            libc::free(stopped.cast::<c_void>());
            bindings::chat_close_store(self.0)
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this is the last use of the controller, and the result is freed once
        unsafe {
            let c_res = self.stop_and_close();
            libc::free(c_res.cast::<c_void>());
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MigrationConfirmation {
    YesUp,
    YesUpDown,
    Console,
    Error,
}

impl MigrationConfirmation {
    fn as_cstr(&self) -> &'static CStr {
        match self {
            Self::YesUp => c"yesUp",
            Self::YesUpDown => c"yesUpDown",
            Self::Console => c"console",
            Self::Error => c"error",
        }
    }
}

fn haskell_init() {
    let args = [
        c"simplex",
        c"+RTS",
        c"-A32m",
        c"-H32m",
        #[cfg(not(target_os = "windows"))]
        c"-xn",
        c"-maxN4",
        c"-Iw10",
        c"--install-signal-handlers=no",
    ];

    let mut argv: Vec<*mut c_char> = args.iter().map(|arg| arg.as_ptr().cast_mut()).collect();
    let mut argc = argv.len() as c_int;
    argv.push(std::ptr::null_mut());
    let mut pargv: *mut *mut c_char = Box::leak(argv.into_boxed_slice()).as_mut_ptr();

    // SAFETY: `pargv` is a leaked null-terminated array of `argc` static C strings, and `Once` runs
    // this a single time
    unsafe {
        bindings::hs_init_with_rtsopts(&mut argc, &mut pargv);
    }
}

fn c_res_to_string(c_res: &mut *mut c_char) -> Result<String, CallError> {
    fn try_parse_c_res(c_res: *mut c_char) -> Result<String, CallError> {
        if c_res.is_null() {
            return Err(CallError::Failure);
        }

        // SAFETY:
        // * SimpleX-Core-FFI functions should return valid null-terminated C strings
        // * c_res ptr is not null(checked above)
        // * c_res memory is not mutating and is hold exclusively while CStr::from_ptr borrow is
        //   active(ensured by &mut in the outer method)
        let string = unsafe { CStr::from_ptr(c_res).to_str()?.to_owned() };
        Ok(string)
    }

    let parsed = try_parse_c_res(*c_res);

    // SAFETY: the string was allocated with `malloc`, and the pointer is nulled right after
    unsafe {
        libc::free(*c_res as *mut c_void);
    }
    *c_res = std::ptr::null_mut();

    parsed
}

#[derive(Debug)]
pub enum InitError {
    CallError(CallError),
    DbError(serde_json::Value),
}

impl From<CallError> for InitError {
    fn from(value: CallError) -> Self {
        Self::CallError(value)
    }
}

impl std::fmt::Display for InitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InitError::CallError(call_error) => call_error.fmt(f),
            InitError::DbError(value) => {
                write!(f, "cannot create DB connection:\n{value:#}")
            }
        }
    }
}

impl std::error::Error for InitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CallError(call_error) => Some(call_error),
            Self::DbError(_) => None,
        }
    }
}

#[derive(Debug)]
pub enum CloseError {
    CallError(CallError),
    DbError(String),
}

impl From<CallError> for CloseError {
    fn from(value: CallError) -> Self {
        Self::CallError(value)
    }
}

impl std::fmt::Display for CloseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CloseError::CallError(call_error) => call_error.fmt(f),
            CloseError::DbError(error) => {
                write!(f, "cannot close DB connection:\n{error}")
            }
        }
    }
}

impl std::error::Error for CloseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CallError(call_error) => Some(call_error),
            Self::DbError(_) => None,
        }
    }
}

#[derive(Debug)]
pub enum CallError {
    NullByteInput(NulError),
    Failure,
    NotUtf8(std::str::Utf8Error),
    InvalidJson(serde_json::Error),
}

impl From<NulError> for CallError {
    fn from(value: NulError) -> Self {
        Self::NullByteInput(value)
    }
}

impl From<std::str::Utf8Error> for CallError {
    fn from(value: std::str::Utf8Error) -> Self {
        Self::NotUtf8(value)
    }
}

impl From<serde_json::Error> for CallError {
    fn from(value: serde_json::Error) -> Self {
        Self::InvalidJson(value)
    }
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::NullByteInput(error) => {
                write!(f, "null byte injection in one of the input strings {error}")
            }
            CallError::Failure => {
                write!(f, "ffi call returned nullptr instead of string")
            }
            CallError::NotUtf8(utf8_error) => {
                write!(f, "ffi call returned non-utf8 string {utf8_error}")
            }
            CallError::InvalidJson(serde_error) => {
                write!(f, "ffi call returned invalid JSON {serde_error}")
            }
        }
    }
}

impl std::error::Error for CallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CallError::NullByteInput(error) => Some(error),
            CallError::Failure => None,
            CallError::NotUtf8(error) => Some(error),
            CallError::InvalidJson(error) => Some(error),
        }
    }
}
