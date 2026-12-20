pub use simploxide_core::SimplexVersion;

use tokio::{
    io::{AsyncBufReadExt as _, AsyncReadExt as _, BufReader},
    process::{Child, ChildStderr, Command},
    task::JoinHandle,
};

use std::{ffi::OsString, io, process::Stdio, time::Duration};

/// Limits the wait for the rest of stderr after the CLI exits, because a process started by the CLI
/// (e.g. by a wrapper script) may keep the pipe open
const STDERR_DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

/// An instance representing the running SimpleX CLI. Ensure to call [`SimplexCli::kill`] manually
/// to avoid zombie/hang processes on Linux. Dropping the instance kills the process but doesn't wait
/// for it to exit, so reaping it is only best-effort.
///
/// Everything a spawned CLI writes to stderr is forwarded to [`log`] as warnings with the
/// `simplex_chat` target.
///
/// # Security
///
/// - SimpleX CLI requires to pass the database key via the `-k` argument. On most Linux setups the
///   `-k` parameter is readable from `ps fx` output and `/proc` by **any** user so
///   [SimplexCliBuilder::db_key] doesn't provide any meaningful security on untrusted machines
pub struct SimplexCli {
    handle: Option<Child>,
    stderr_logger: Option<JoinHandle<()>>,
    port: u16,
    version: Option<SimplexVersion>,
}

impl SimplexCli {
    const MIN_SUPPORTED_VERSION: SimplexVersion = simploxide_core::MIN_SUPPORTED_VERSION;
    const MAX_SUPPORTED_VERSION: SimplexVersion = simploxide_core::MAX_SUPPORTED_VERSION;

    /// Represents an external CLI process running on the `port`. [`Self::kill`] will be no-op and
    /// [`Self::version`] won't be known for this instance.
    pub fn external(port: u16) -> Self {
        Self {
            port,
            handle: None,
            stderr_logger: None,
            version: None,
        }
    }

    /// Begin building a [`SimplexCli`] that will spawn a `simplex-chat` process.
    ///
    /// Call [`SimplexCliBuilder::spawn`] to launch the process after configuring the builder.
    pub fn builder(default_bot_name: impl Into<String>, port: u16) -> SimplexCliBuilder {
        SimplexCliBuilder {
            port,
            default_bot_name: default_bot_name.into(),
            db_path: "bot".into(),
            db_key: None,
            extra_args: vec![],
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// `None` for external CLI process. Use `.version` method of the client to get the external
    /// CLI version.
    pub fn version(&self) -> Option<SimplexVersion> {
        self.version
    }

    /// Kills the child process and waits for it to exit.
    pub async fn kill(&mut self) -> io::Result<()> {
        if let Some(mut handle) = self.handle.take() {
            handle.kill().await?;
        }

        if let Some(logger) = self.stderr_logger.take() {
            // Lets the last messages get logged
            let _ = tokio::time::timeout(STDERR_DRAIN_TIMEOUT, logger).await;
        }

        Ok(())
    }
}

/// Builder for [`SimplexCli`].
///
/// Obtained via [`SimplexCli::builder`].
///
/// # Example
/// ```ignore
/// let cli = SimplexCli::builder("Bot", 5225)
///     .db_prefix("/var/db/simplex")
///     .db_key(secret)
///     .arg("--smp-servers=smp://example.com")
///     .spawn()
///     .await?;
/// ```
#[derive(Clone)]
pub struct SimplexCliBuilder {
    port: u16,
    default_bot_name: String,
    db_path: String,
    db_key: Option<String>,
    extra_args: Vec<OsString>,
}

impl SimplexCliBuilder {
    /// Sets the path prefix of the SimpleX database files (defaults to `"bot"`).
    pub fn db_prefix(mut self, path: impl Into<String>) -> Self {
        self.db_path = path.into();
        self
    }

    /// Passes a database encryption key via the `-k` flag.
    pub fn db_key(mut self, key: impl Into<String>) -> Self {
        self.db_key = Some(key.into());
        self
    }

    /// Adds an extra command argument
    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.extra_args.push(arg.into());
        self
    }

    /// Adds multiple extra command arguments
    pub fn args<J, S>(mut self, args: J) -> Self
    where
        J: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        self.extra_args
            .extend(args.into_iter().map(|arg| arg.into()));

        self
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Spawns the `simplex-chat` process and returns a [`SimplexCli`] handle.
    ///
    /// Checks the installed CLI version against the supported range before spawning.
    pub async fn spawn(self) -> io::Result<SimplexCli> {
        let sxc_cmd = if std::path::Path::new("./simplex-chat").exists() {
            "./simplex-chat"
        } else {
            "simplex-chat"
        };

        let version_output = Command::new(sxc_cmd).arg("--version").output().await?;

        let output_str = String::from_utf8(version_output.stdout)
            .map_err(|_| io::Error::other("simplex-chat --version returned invalid string"))?;

        let version_str = output_str
            .lines()
            .next()
            .and_then(|line| line.trim().strip_prefix("SimpleX Chat v"))
            .ok_or_else(|| {
                io::Error::other(format!("Cannot parse SimpleX Chat version: {output_str:?}"))
            })?;

        let version: SimplexVersion = version_str.parse().map_err(|_| {
            io::Error::other(format!(
                "Cannot parse SimpleX Chat version: {version_str:?}"
            ))
        })?;

        if !version.is_supported() {
            return Err(io::Error::other(format!(
                "The Simplex CLI {version} is incompatible with current simploxide version\n\
                Supported CLI versions: {}...{}",
                SimplexCli::MIN_SUPPORTED_VERSION,
                SimplexCli::MAX_SUPPORTED_VERSION
            )));
        }

        let mut cmd = Command::new(sxc_cmd);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            // Also covers the case when the `spawn` future gets cancelled
            .kill_on_drop(true);

        // `simploxide` users may install Ctrl-C handlers to handle graceful shutdown. However,
        // Ctrl-C still kills all child processes on Linux by default dropping the web socket
        // connection and interrupting the graceful shutdown logic. This call "unlinks" CLI from
        // its parent process allowing the graceful shutdown to complete.
        #[cfg(unix)]
        cmd.process_group(0);

        cmd.arg("-d")
            .arg(&self.db_path)
            .arg("-p")
            .arg(self.port.to_string())
            .arg("--create-bot-display-name")
            .arg(&self.default_bot_name)
            .arg("--yes-migrate");

        if let Some(ref key) = self.db_key {
            cmd.arg("-k").arg(key);
        }

        cmd.args(self.extra_args);

        let mut handle = cmd.spawn()?;
        let mut stderr = handle.stderr.take().expect("stderr is piped");

        if let Ok(ret) = tokio::time::timeout(Duration::from_secs(2), handle.wait()).await {
            let exit = ret?;
            let mut errors = Vec::with_capacity(4096);
            let _ =
                tokio::time::timeout(STDERR_DRAIN_TIMEOUT, stderr.read_to_end(&mut errors)).await;
            let errors = String::from_utf8_lossy(&errors);

            return Err(io::Error::other(format!(
                "SimpleX-CLI terminated unexpectedly: {exit}\n==== STDERR ====\n{errors}"
            )));
        }

        Ok(SimplexCli {
            handle: Some(handle),
            stderr_logger: Some(tokio::spawn(log_stderr(stderr))),
            port: self.port,
            version: Some(version),
        })
    }
}

async fn log_stderr(stderr: ChildStderr) {
    let mut reader = BufReader::new(stderr);
    let mut line = Vec::new();

    // Reading bytes, so that invalid UTF-8 cannot stop the draining
    while let Ok(1..) = reader.read_until(b'\n', &mut line).await {
        let message = String::from_utf8_lossy(line.trim_ascii_end());
        log::warn!(target: "simplex_chat", "{message}");
        line.clear();
    }
}
