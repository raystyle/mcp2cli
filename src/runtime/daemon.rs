//! Daemon mode: keeps MCP connections warm between CLI invocations.
//!
//! `mcp2cli daemon start <name>` spawns a background process that initializes
//! the MCP transport (stdio subprocess or HTTP connection) and holds it open.
//! Subsequent CLI invocations for the same config detect the running daemon
//! via a PID file and connect through a local IPC channel — a Unix socket on
//! Unix, a named pipe (`\\.\pipe\mcp2cli-<config>`) on Windows — avoiding the
//! overhead of process startup and MCP initialization for every command.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};

use crate::config::RuntimeLayout;

/// Metadata written to the daemon PID file.
#[derive(Debug, Serialize, Deserialize)]
pub struct DaemonInfo {
    pub pid: u32,
    pub config_name: String,
    pub socket_path: String,
    pub started_at: String,
}

impl RuntimeLayout {
    /// Path to the daemon PID file for a named config.
    pub fn daemon_pid_path(&self, config_name: &str) -> PathBuf {
        self.data_root
            .join("instances")
            .join(config_name)
            .join("daemon.json")
    }

    /// Path to the Unix socket for a daemon (Unix only; Windows uses a
    /// named pipe whose name derives from the config, see
    /// [`daemon_pipe_name`]).
    ///
    /// Unix domain socket paths are capped at ~104 bytes (`sun_path`) on
    /// macOS and 108 on Linux. The user data dir nests several levels deep
    /// (and on macOS can live under a long TMPDIR when relocated), which
    /// overflows that cap — herdr-core hit the same wall and binds its
    /// holder socket in the OS temp dir under a short salted name instead.
    /// We do the same: `$(tempdir)/mcp2cli-<config>-<hash>`, where the salt
    /// is the data root so parallel layouts don't collide.
    pub fn daemon_socket_path(&self, config_name: &str) -> PathBuf {
        let socket_name = short_socket_name(config_name, &self.data_root);
        std::env::temp_dir().join(socket_name)
    }

    /// Path to the daemon's single-instance lock file. The running daemon
    /// holds an exclusive OS lock on this file for its whole lifetime
    /// (LockFileEx on Windows, flock on Unix) — the lock, not the PID in
    /// daemon.json, is the authority for "is a daemon alive". A process
    /// that dies releases the lock automatically, so a stale daemon.json
    /// can never make a second daemon start fail or connect to a dead one.
    pub fn daemon_lock_path(&self, config_name: &str) -> PathBuf {
        self.data_root
            .join("instances")
            .join(config_name)
            .join("daemon.lock")
    }
}

/// Short, collision-free socket file name: `mcp2cli-<config>-<hash>` where
/// the salt is the data root (the same discipline as the Windows pipe
/// name). Stays far under the 104-byte `sun_path` cap for any config name
/// the validator allows.
fn short_socket_name(config_name: &str, data_root: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data_root.hash(&mut hasher);
    format!("mcp2cli-{config_name}-{:x}", hasher.finish())
}

/// Try to take the exclusive daemon lock (herdr-core core.lock pattern:
/// LockFileEx with FAIL_IMMEDIATELY on Windows, flock LOCK_EX|LOCK_NB on
/// Unix). Returns the held lock file on success, `None` when another
/// daemon holds it.
fn try_acquire_daemon_lock(lock_path: &Path) -> Option<std::fs::File> {
    if let Some(parent) = lock_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path)
        .ok()?;

    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx,
        };
        use windows_sys::Win32::System::IO::OVERLAPPED;
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        let ok = unsafe {
            LockFileEx(
                file.as_raw_handle(),
                LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
                0,
                1, // one byte is the conventional range; the whole file is enough
                0,
                &mut overlapped,
            )
        };
        if ok == 0 {
            return None;
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return None;
        }
    }

    Some(file)
}

/// Whether another daemon currently holds the lock file.
fn daemon_lock_held(layout: &RuntimeLayout, config_name: &str) -> bool {
    try_acquire_daemon_lock(&layout.daemon_lock_path(config_name)).is_none()
}

/// Forcefully terminate a process by PID (Win32 TerminateProcess; no
/// dependency on external tools). Fails silently if the process is already
/// gone or not accessible. The tree kill is approximated by terminating
/// just the daemon itself — its stdio children die with the broken pipes.
#[cfg(windows)]
fn terminate_process(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle != INVALID_HANDLE_VALUE && !handle.is_null() {
            TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

/// The named-pipe name for a daemon on Windows. Pipe names live in a *global*
/// namespace, so the config name alone would collide across data roots (two
/// layouts running the same config name — e.g. a branded CLI and a plain
/// mcp2cli config, or parallel test fixtures). Salt with a stable hash of the
/// data root so each layout gets its own pipe.
#[cfg(windows)]
pub fn daemon_pipe_name(layout: &RuntimeLayout, config_name: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    layout.data_root.hash(&mut hasher);
    let salt = hasher.finish();
    format!(r"\\.\pipe\mcp2cli-{config_name}-{salt:x}")
}

/// Check if a daemon is running for the given config.
///
/// The lock file is the authority (herdr-core core.lock semantics): a
/// daemon.json can be stale (crashed daemon), but a held lock is always a
/// live process — the OS released the lock when the process died. A free
/// lock means the daemon is gone, *even if* some other process now owns
/// the recycled PID, so liveness of the recorded PID is never consulted.
pub fn daemon_status(layout: &RuntimeLayout, config_name: &str) -> Result<Option<DaemonInfo>> {
    let pid_path = layout.daemon_pid_path(config_name);
    if !pid_path.exists() {
        return Ok(None);
    }
    let content = std::fs::read_to_string(&pid_path)
        .map_err(|e| anyhow!("failed to read daemon PID file: {}", e))?;
    let info: DaemonInfo = serde_json::from_str(&content)
        .map_err(|e| anyhow!("failed to parse daemon PID file: {}", e))?;

    // The lock is the authority: held → a live daemon owns it; free → the
    // daemon died and the OS released the lock, so the PID file is stale
    // (its recorded PID can even have been recycled to a live process).
    if !daemon_lock_held(layout, config_name) {
        let _ = std::fs::remove_file(&pid_path);
        let _ = std::fs::remove_file(layout.daemon_lock_path(config_name));
        let _ = std::fs::remove_file(layout.daemon_socket_path(config_name));
        return Ok(None);
    }
    Ok(Some(info))
}

/// Stop a running daemon.
///
/// Unix sends SIGTERM. Windows has no signals: the daemon's main loop
/// watches a `stop` sentinel file and exits when it appears, so `stop`
/// writes the sentinel and waits briefly for the PID file to disappear.
pub fn stop_daemon(layout: &RuntimeLayout, config_name: &str) -> Result<bool> {
    let info = match daemon_status(layout, config_name)? {
        Some(info) => info,
        None => return Ok(false),
    };

    #[cfg(unix)]
    {
        unsafe {
            libc::kill(info.pid as libc::pid_t, libc::SIGTERM);
        }
    }

    #[cfg(windows)]
    {
        let sentinel = layout
            .data_root
            .join("instances")
            .join(config_name)
            .join("daemon.stop");
        std::fs::write(&sentinel, b"stop")?;
        // Give the daemon's watch loop (1s tick) time to notice and exit.
        let pid_path = layout.daemon_pid_path(config_name);
        for _ in 0..10 {
            if !pid_path.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let _ = std::fs::remove_file(&sentinel);
        // The daemon removes its PID file on every exit path, so a file
        // that survives the grace period means it hung — terminate it via
        // the Win32 API (no dependency on taskkill.exe being on PATH).
        // Killing an already-dead PID is harmless (OpenProcess fails).
        if pid_path.exists() {
            terminate_process(info.pid);
        }
    }

    // Clean up PID and socket files
    let _ = std::fs::remove_file(layout.daemon_pid_path(config_name));
    let _ = std::fs::remove_file(layout.daemon_socket_path(config_name));
    Ok(true)
}

/// Write the daemon info file.
fn write_daemon_info(path: &Path, info: &DaemonInfo) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(info)?;
    std::fs::write(path, content)?;
    Ok(())
}

#[cfg(unix)]
pub use unix::*;

#[cfg(unix)]
mod unix {
    use super::*;
    #[cfg(unix)]
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    #[cfg(unix)]
    use tokio::net::{UnixListener, UnixStream};

    /// Start the daemon main loop. This function runs forever until signaled.
    pub async fn run_daemon(
        layout: &RuntimeLayout,
        config_name: &str,
        mcp_client: std::sync::Arc<dyn crate::mcp::client::McpClient>,
        event_broker: crate::runtime::EventBroker,
    ) -> Result<()> {
        let socket_path = layout.daemon_socket_path(config_name);
        let pid_path = layout.daemon_pid_path(config_name);
        // Single-instance mutex (herdr-core core.lock pattern): hold this
        // file lock for the daemon's whole lifetime; the OS releases it on
        // death, so the next start always observes reality.
        let lock_path = layout.daemon_lock_path(config_name);
        let _daemon_lock = try_acquire_daemon_lock(&lock_path).ok_or_else(|| {
            anyhow!(
                "another daemon for '{}' already holds {}",
                config_name,
                lock_path.display()
            )
        })?;

        // Remove stale socket
        let _ = std::fs::remove_file(&socket_path);

        // Ensure the directory exists
        if let Some(parent) = socket_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Bind the Unix socket
        let listener = UnixListener::bind(&socket_path).map_err(|e| {
            anyhow!(
                "failed to bind daemon socket at {}: {}",
                socket_path.display(),
                e
            )
        })?;

        // Restrict the socket to the owner — anyone who can connect can drive MCP
        // operations (including authenticated ones) through this daemon.
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600))
                .map_err(|e| {
                    anyhow!(
                        "failed to restrict daemon socket permissions at {}: {}",
                        socket_path.display(),
                        e
                    )
                })?;
        }

        // Write PID file
        let info = DaemonInfo {
            pid: std::process::id(),
            config_name: config_name.to_owned(),
            socket_path: socket_path.to_string_lossy().into_owned(),
            started_at: chrono::Utc::now().to_rfc3339(),
        };
        write_daemon_info(&pid_path, &info)?;

        // Initialize the MCP connection by performing a ping
        let _ = mcp_client
            .perform(
                config_name,
                crate::mcp::model::McpOperation::Ping,
                &event_broker,
                None,
            )
            .await;

        tracing::info!(config = config_name, socket = %socket_path.display(), "daemon started");

        // Set up graceful shutdown on SIGTERM/SIGINT
        let shutdown = tokio::signal::ctrl_c();
        tokio::pin!(shutdown);

        loop {
            tokio::select! {
                accept_result = listener.accept() => {
                    match accept_result {
                        Ok((stream, _)) => {
                            let client = mcp_client.clone();
                            let broker = event_broker.clone();
                            let name = config_name.to_owned();
                            tokio::spawn(async move {
                                if let Err(e) = handle_daemon_client(stream, &name, &*client, &broker).await {
                                    tracing::warn!(error = %e, "daemon client connection error");
                                }
                            });
                        }
                        Err(e) => {
                            tracing::warn!(error = %e, "daemon accept error");
                        }
                    }
                }
                _ = &mut shutdown => {
                    tracing::info!("daemon shutting down");
                    break;
                }
            }
        }

        // Cleanup
        let _ = std::fs::remove_file(&pid_path);
        let _ = std::fs::remove_file(&socket_path);
        Ok(())
    }

    /// Handle a single client connection to the daemon.
    /// Protocol: client sends a JSON-encoded McpOperation, daemon returns a JSON-encoded result.
    async fn handle_daemon_client(
        stream: UnixStream,
        config_name: &str,
        client: &dyn crate::mcp::client::McpClient,
        event_broker: &crate::runtime::EventBroker,
    ) -> Result<()> {
        // Cap a single request line so a buggy or runaway client can't drive the
        // daemon to allocate unbounded memory on a newline-less stream.
        const MAX_REQUEST_BYTES: u64 = 8 * 1024 * 1024;

        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        let mut line = String::new();

        loop {
            line.clear();
            let bytes = (&mut reader)
                .take(MAX_REQUEST_BYTES)
                .read_line(&mut line)
                .await?;
            if bytes == 0 {
                break; // Client disconnected
            }
            if bytes as u64 == MAX_REQUEST_BYTES && !line.ends_with('\n') {
                let err_response = serde_json::json!({
                    "error": format!("request exceeds {} byte limit", MAX_REQUEST_BYTES)
                });
                writer
                    .write_all(serde_json::to_string(&err_response)?.as_bytes())
                    .await?;
                writer.write_all(b"\n").await?;
                break;
            }

            let operation: crate::mcp::model::McpOperation = match serde_json::from_str(line.trim())
            {
                Ok(op) => op,
                Err(e) => {
                    let err_response =
                        serde_json::json!({ "error": format!("invalid operation: {}", e) });
                    writer
                        .write_all(serde_json::to_string(&err_response)?.as_bytes())
                        .await?;
                    writer.write_all(b"\n").await?;
                    continue;
                }
            };

            let result = client
                .perform(config_name, operation, event_broker, None)
                .await;

            let response = match result {
                Ok(result) => serde_json::to_string(&result)?,
                Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
            };
            writer.write_all(response.as_bytes()).await?;
            writer.write_all(b"\n").await?;
            writer.flush().await?;
        }

        Ok(())
    }

    /// Connect to a running daemon and send an operation.
    pub async fn daemon_perform(
        socket_path: &Path,
        operation: &crate::mcp::model::McpOperation,
    ) -> Result<crate::mcp::model::McpOperationResult> {
        let stream = UnixStream::connect(socket_path)
            .await
            .map_err(|e| anyhow!("failed to connect to daemon: {}", e))?;
        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);

        // Send the operation
        let request = serde_json::to_string(operation)?;
        writer.write_all(request.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;

        // Read the response
        let mut response_line = String::new();
        reader.read_line(&mut response_line).await?;

        // Check for error envelope
        let value: serde_json::Value = serde_json::from_str(response_line.trim())?;
        if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
            return Err(anyhow!("daemon error: {}", error));
        }

        serde_json::from_value(value).map_err(|e| anyhow!("failed to parse daemon response: {}", e))
    }
}

#[cfg(windows)]
pub use windows::*;

#[cfg(windows)]
mod windows {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};

    /// Path of the stop sentinel watched by the daemon loop.
    fn stop_sentinel_path(layout: &RuntimeLayout, config_name: &str) -> PathBuf {
        layout
            .data_root
            .join("instances")
            .join(config_name)
            .join("daemon.stop")
    }

    /// Cap a single request line so a buggy or runaway client can't drive the
    /// daemon to allocate unbounded memory on a newline-less stream.
    const MAX_REQUEST_BYTES: u64 = 8 * 1024 * 1024;

    /// Ctrl+C future that never fires when signals are unavailable: a
    /// detached daemon (DETACHED_PROCESS, no console) makes tokio's
    /// `ctrl_c()` resolve immediately with an error — treating that as a
    /// shutdown signal would exit the daemon the instant it starts. The
    /// stop sentinel stays the authoritative shutdown path there.
    async fn ctrl_c_or_never() {
        if tokio::signal::ctrl_c().await.is_ok() {
            tracing::info!("daemon received Ctrl+C; shutting down");
        } else {
            tracing::debug!("no Ctrl+C signal available (detached); stop sentinel only");
            std::future::pending::<()>().await;
        }
    }

    /// Start the daemon main loop on Windows. Runs forever until the stop
    /// sentinel appears or Ctrl+C is pressed.
    ///
    /// Named-pipe servers are single-instance: after a client connects, the
    /// server end must be replaced with a fresh instance for the next
    /// client. The loop creates the next instance *before* accepting work,
    /// so a racing client always has a pipe to open.
    pub async fn run_daemon(
        layout: &RuntimeLayout,
        config_name: &str,
        mcp_client: std::sync::Arc<dyn crate::mcp::client::McpClient>,
        event_broker: crate::runtime::EventBroker,
    ) -> Result<()> {
        let pipe_name = daemon_pipe_name(layout, config_name);
        let pid_path = layout.daemon_pid_path(config_name);
        let sentinel = stop_sentinel_path(layout, config_name);
        // Single-instance mutex (herdr-core core.lock pattern), taken
        // *before* any state is published: two concurrent `daemon start`
        // processes can't both pass daemon_status and race to spawn.
        let lock_path = layout.daemon_lock_path(config_name);
        let _daemon_lock = try_acquire_daemon_lock(&lock_path).ok_or_else(|| {
            anyhow!(
                "another daemon for '{}' already holds {}",
                config_name,
                lock_path.display()
            )
        })?;

        // Create the first server instance before publishing the PID file so
        // a racing client can never see a daemon.json without a connectable
        // pipe.
        let mut server = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&pipe_name)
            .map_err(|e| anyhow!("failed to create daemon pipe {}: {}", pipe_name, e))?;

        let info = DaemonInfo {
            pid: std::process::id(),
            config_name: config_name.to_owned(),
            socket_path: pipe_name.clone(),
            started_at: chrono::Utc::now().to_rfc3339(),
        };
        write_daemon_info(&pid_path, &info)?;

        // Initialize the MCP connection by performing a ping
        let _ = mcp_client
            .perform(
                config_name,
                crate::mcp::model::McpOperation::Ping,
                &event_broker,
                None,
            )
            .await;

        tracing::info!(config = config_name, pipe = %pipe_name, "daemon started");

        let shutdown = ctrl_c_or_never();
        tokio::pin!(shutdown);

        let mut stop_tick = tokio::time::interval(std::time::Duration::from_secs(1));
        stop_tick.tick().await; // first tick completes immediately

        loop {
            let connected = tokio::select! {
                connected = server.connect() => Some(connected),
                _ = &mut shutdown => {
                    tracing::info!("daemon shutting down (Ctrl+C)");
                    break;
                }
                _ = stop_tick.tick() => {
                    if sentinel.exists() {
                        tracing::info!("stop sentinel seen; daemon shutting down");
                        break;
                    }
                    None
                }
            };
            let Some(connected) = connected else { continue };
            match connected {
                Ok(()) => {}
                Err(e) => {
                    // Transient failure (e.g. client vanished between open and
                    // connect): recreate the instance and keep serving.
                    tracing::warn!(error = %e, "daemon pipe accept error");
                    server = match ServerOptions::new().create(&pipe_name) {
                        Ok(s) => s,
                        Err(e) => {
                            return Err(anyhow!(
                                "failed to recreate daemon pipe {}: {}",
                                pipe_name,
                                e
                            ));
                        }
                    };
                    continue;
                }
            }

            // Replace the server instance for the next client before handing
            // the connected one to the worker task.
            let next = match ServerOptions::new().create(&pipe_name) {
                Ok(s) => s,
                Err(e) => {
                    return Err(anyhow!(
                        "failed to recreate daemon pipe {}: {}",
                        pipe_name,
                        e
                    ));
                }
            };
            let stream = std::mem::replace(&mut server, next);

            let client = mcp_client.clone();
            let broker = event_broker.clone();
            let name = config_name.to_owned();
            tokio::spawn(async move {
                if let Err(e) = handle_daemon_client(stream, &name, &*client, &broker).await {
                    tracing::warn!(error = %e, "daemon client connection error");
                }
            });
        }

        // Cleanup
        let _ = std::fs::remove_file(&pid_path);
        let _ = std::fs::remove_file(&sentinel);
        Ok(())
    }

    /// Handle a single client connection to the daemon (same line protocol
    /// as the Unix implementation: one JSON operation per line, one JSON
    /// result per line).
    async fn handle_daemon_client(
        stream: tokio::net::windows::named_pipe::NamedPipeServer,
        config_name: &str,
        client: &dyn crate::mcp::client::McpClient,
        event_broker: &crate::runtime::EventBroker,
    ) -> Result<()> {
        let (reader, mut writer) = tokio::io::split(stream);
        let mut reader = BufReader::new(reader);
        let mut line = String::new();

        loop {
            line.clear();
            let bytes = (&mut reader)
                .take(MAX_REQUEST_BYTES)
                .read_line(&mut line)
                .await?;
            if bytes == 0 {
                break; // Client disconnected
            }
            if bytes as u64 == MAX_REQUEST_BYTES && !line.ends_with('\n') {
                let err_response = serde_json::json!({
                    "error": format!("request exceeds {} byte limit", MAX_REQUEST_BYTES)
                });
                writer
                    .write_all(serde_json::to_string(&err_response)?.as_bytes())
                    .await?;
                writer.write_all(b"\n").await?;
                break;
            }

            let operation: crate::mcp::model::McpOperation = match serde_json::from_str(line.trim())
            {
                Ok(op) => op,
                Err(e) => {
                    let err_response =
                        serde_json::json!({ "error": format!("invalid operation: {}", e) });
                    writer
                        .write_all(serde_json::to_string(&err_response)?.as_bytes())
                        .await?;
                    writer.write_all(b"\n").await?;
                    continue;
                }
            };

            let result = client
                .perform(config_name, operation, event_broker, None)
                .await;

            let response = match result {
                Ok(result) => serde_json::to_string(&result)?,
                Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
            };
            writer.write_all(response.as_bytes()).await?;
            writer.write_all(b"\n").await?;
            writer.flush().await?;
        }

        Ok(())
    }

    /// Connect to a running daemon and send an operation. `pipe_path` is the
    /// pipe name recorded in the daemon info file (`\\.\pipe\...`), which
    /// `Path` carries as an opaque string.
    pub async fn daemon_perform(
        pipe_path: &Path,
        operation: &crate::mcp::model::McpOperation,
    ) -> Result<crate::mcp::model::McpOperationResult> {
        let pipe_name = pipe_path.to_string_lossy().into_owned();
        // A named pipe may briefly not exist between server-instance
        // handoffs; retry briefly (the canonical tokio pattern).
        let mut stream = None;
        let mut last_err = None;
        for _ in 0..10 {
            match ClientOptions::new().open(&pipe_name) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) if e.raw_os_error() == Some(231) => {
                    // ERROR_PIPE_BUSY: all pipe instances are in use — wait
                    // for the server to create a new one.
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    last_err = Some(e);
                }
                Err(e) => {
                    // ERROR_FILE_NOT_FOUND etc. — one quick retry then fail.
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    last_err = Some(e);
                }
            }
        }
        let stream = stream.ok_or_else(|| {
            anyhow!(
                "failed to connect to daemon pipe {}: {}",
                pipe_name,
                last_err.map(|e| e.to_string()).unwrap_or_default()
            )
        })?;

        let (reader, mut writer) = tokio::io::split(stream);
        let mut reader = BufReader::new(reader);

        // Send the operation
        let request = serde_json::to_string(operation)?;
        writer.write_all(request.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;

        // Read the response
        let mut response_line = String::new();
        reader.read_line(&mut response_line).await?;

        // Check for error envelope
        let value: serde_json::Value = serde_json::from_str(response_line.trim())?;
        if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
            return Err(anyhow!("daemon error: {}", error));
        }

        serde_json::from_value(value).map_err(|e| anyhow!("failed to parse daemon response: {}", e))
    }
}
