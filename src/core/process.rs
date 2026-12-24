use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use async_channel::Sender;
use chrono::{DateTime, Local};

use crate::core::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub timestamp: DateTime<Local>,
    pub stream: LogStream,
    pub text: String,
}

impl LogLine {
    pub fn new(stream: LogStream, text: impl Into<String>) -> Self {
        Self {
            timestamp: Local::now(),
            stream,
            text: text.into(),
        }
    }

    pub fn format_time(&self) -> String {
        self.timestamp.format("%H:%M:%S").to_string()
    }
}

#[derive(Debug, Clone)]
pub enum ProcessEvent {
    Line(LogLine),
    Exited { code: Option<i32>, cancelled: bool },
}

/// Builds a cross-platform `Command` with optional Android/Java environment variables
/// set explicitly per child process (never mutating the global process environment).
pub fn create_command(program: &str, sdk_path: Option<&str>, java_home: Option<&str>) -> Command {
    let mut cmd = if cfg!(target_os = "windows") && is_windows_script(program) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(program);
        c
    } else {
        Command::new(program)
    };

    if let Some(sdk) = sdk_path
        && !sdk.is_empty()
    {
        cmd.env("ANDROID_HOME", sdk);
        cmd.env("ANDROID_SDK_ROOT", sdk);
    }

    if let Some(java) = java_home
        && !java.is_empty()
    {
        cmd.env("JAVA_HOME", java);
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW prevents flashing console windows on Windows GUI builds.
        cmd.creation_flags(0x0800_0000);
    }

    cmd
}

fn is_windows_script(program: &str) -> bool {
    let lower = program.to_ascii_lowercase();
    lower.ends_with(".bat") || lower.ends_with(".cmd")
}

/// Runs a command to completion, returning captured stdout/stderr.
pub fn run_command(
    program: &str,
    args: &[&str],
    sdk_path: Option<&str>,
    java_home: Option<&str>,
    stdin_payload: Option<&[u8]>,
) -> AppResult<Output> {
    let mut cmd = create_command(program, sdk_path, java_home);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin_payload.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });

    let mut child = cmd.spawn().map_err(|source| AppError::ProcessSpawn {
        command: program.to_string(),
        source,
    })?;

    if let Some(payload) = stdin_payload
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(payload);
        let _ = stdin.flush();
    }

    child
        .wait_with_output()
        .map_err(|source| AppError::ProcessSpawn {
            command: program.to_string(),
            source,
        })
}

/// Combines stdout and stderr into a concise diagnostic string for error reporting.
pub fn format_failure_details(stdout: &str, stderr: &str) -> String {
    let err = stderr.trim();
    let out = stdout.trim();
    match (err.is_empty(), out.is_empty()) {
        (false, true) => err.to_string(),
        (true, false) => out.to_string(),
        (false, false) => format!("{err}\n{out}"),
        (true, true) => "No output".to_string(),
    }
}

/// Spawns a process and streams stdout/stderr lines over `tx`, with optional stdin
/// payload, cancellation flag, and proper child reaping to avoid zombie processes.
pub fn spawn_streaming(
    program: String,
    args: Vec<String>,
    sdk_path: Option<String>,
    java_home: Option<String>,
    stdin_payload: Option<Vec<u8>>,
    tx: Sender<ProcessEvent>,
    cancel_flag: Option<Arc<AtomicBool>>,
) -> AppResult<u32> {
    let mut cmd = create_command(&program, sdk_path.as_deref(), java_home.as_deref());
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin_payload.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });

    let mut child = cmd.spawn().map_err(|source| AppError::ProcessSpawn {
        command: program.clone(),
        source,
    })?;
    let pid = child.id();

    if let Some(payload) = stdin_payload
        && let Some(mut stdin) = child.stdin.take()
    {
        thread::spawn(move || {
            let _ = stdin.write_all(&payload);
            let _ = stdin.flush();
        });
    }

    let stdout_handle = child.stdout.take().map(|stdout| {
        let tx_out = tx.clone();
        thread::spawn(move || {
            stream_reader(stdout, LogStream::Stdout, tx_out);
        })
    });

    let stderr_handle = child.stderr.take().map(|stderr| {
        let tx_err = tx.clone();
        thread::spawn(move || {
            stream_reader(stderr, LogStream::Stderr, tx_err);
        })
    });

    // Dedicated reaper thread ensures child is always waited on (no zombies on Unix)
    // and supports prompt cancellation without blocking the UI thread.
    thread::spawn(move || {
        let (code, cancelled) = wait_with_cancel(&mut child, cancel_flag);
        if let Some(h) = stdout_handle {
            let _ = h.join();
        }
        if let Some(h) = stderr_handle {
            let _ = h.join();
        }
        let _ = tx.send_blocking(ProcessEvent::Exited { code, cancelled });
    });

    Ok(pid)
}

fn stream_reader<R: std::io::Read>(reader: R, stream: LogStream, tx: Sender<ProcessEvent>) {
    let buf = BufReader::new(reader);
    for line in buf.lines() {
        match line {
            Ok(text) => {
                // Use send_blocking with best effort: if the receiver was dropped, stop reading.
                if tx
                    .send_blocking(ProcessEvent::Line(LogLine::new(stream, text)))
                    .is_err()
                {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

fn wait_with_cancel(
    child: &mut Child,
    cancel_flag: Option<Arc<AtomicBool>>,
) -> (Option<i32>, bool) {
    match cancel_flag {
        None => match child.wait() {
            Ok(status) => (status.code(), false),
            Err(_) => (None, false),
        },
        Some(flag) => loop {
            if flag.load(Ordering::Relaxed) {
                let _ = child.kill();
                let status = child.wait().ok();
                return (status.and_then(|s| s.code()), true);
            }
            match child.try_wait() {
                Ok(Some(status)) => return (status.code(), false),
                Ok(None) => thread::sleep(std::time::Duration::from_millis(80)),
                Err(_) => return (None, false),
            }
        },
    }
}

/// Atomically writes `content` to `path` via a sibling temporary file + rename.
pub fn write_file_atomic(path: &Path, content: &str) -> AppResult<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));

    {
        let mut file = std::fs::File::create(&tmp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
    }

    if let Err(err) = std::fs::rename(&tmp_path, path) {
        // On Windows rename fails if target exists; remove then rename.
        #[cfg(target_os = "windows")]
        {
            if path.exists() {
                std::fs::remove_file(path)?;
            }
            std::fs::rename(&tmp_path, path)?;
            let _ = err;
            return Ok(());
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err.into());
        }
    }

    Ok(())
}

/// Finds an executable by name on the system `PATH`.
pub fn find_in_path(name: &str) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(target_os = "windows")]
        {
            for ext in [".exe", ".bat", ".cmd"] {
                let with_ext = dir.join(format!("{name}{ext}"));
                if with_ext.is_file() {
                    return Some(with_ext);
                }
            }
        }
    }
    None
}
