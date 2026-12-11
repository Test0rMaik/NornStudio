//! The terminal panel: the commands the model runs, with their output while
//! they run, and a way to end them.
//!
//! Nothing here is ever written to disk: the list and the output live in
//! memory and are gone when the app closes (user ask 2026-12-11).

use std::sync::{LazyLock, Mutex, OnceLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

/// Output kept per command for the panel and for command_output.
const MAX_KEPT_CHARS: usize = 256 * 1024;
/// Finished commands kept in the list.
const MAX_FINISHED: usize = 20;
/// What command_output returns at most.
const MAX_TOOL_CHARS: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Running,
    Exited,
    Stopped,
}

#[derive(Debug, Clone, Serialize)]
pub struct Info {
    pub id: u64,
    pub title: String,
    pub cwd: String,
    pub status: Status,
    pub code: Option<i32>,
    pub started_ms: u64,
}

struct Entry {
    info: Info,
    out: String,
    /// A `\r` without `\n`: the next text overwrites the line.
    cr: bool,
    /// Half a character at the end of the last chunk.
    pending: Vec<u8>,
    stop: Option<oneshot::Sender<()>>,
}

static ENTRIES: LazyLock<Mutex<Vec<Entry>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static NEXT_ID: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(1));
static APP: OnceLock<AppHandle> = OnceLock::new();

pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

fn changed() {
    if let Some(app) = APP.get() {
        let _ = app.emit("terminal://changed", list());
    }
}

#[derive(Clone, Serialize)]
struct Output<'a> {
    id: u64,
    text: &'a str,
    /// The text replaces the panel's last line.
    reset_line: bool,
}

/// A command shown in the panel. Dropping it without `finish` marks it as
/// ended, so a cancelled turn leaves no "running" ghost.
pub struct Handle {
    id: u64,
    done: bool,
}

/// Puts a command in the panel. The receiver fires when the user stops it.
pub fn open(title: String, cwd: String) -> (Handle, oneshot::Receiver<()>) {
    let (tx, rx) = oneshot::channel();
    let id = {
        let mut next = NEXT_ID.lock().unwrap_or_else(|e| e.into_inner());
        let id = *next;
        *next += 1;
        id
    };
    if let Ok(mut entries) = ENTRIES.lock() {
        let finished = entries
            .iter()
            .filter(|e| e.info.status != Status::Running)
            .count();
        if finished >= MAX_FINISHED
            && let Some(at) = entries
                .iter()
                .position(|e| e.info.status != Status::Running)
        {
            entries.remove(at);
        }
        entries.push(Entry {
            info: Info {
                id,
                title,
                cwd,
                status: Status::Running,
                code: None,
                started_ms: now_ms(),
            },
            out: String::new(),
            cr: false,
            pending: Vec::new(),
            stop: Some(tx),
        });
    }
    changed();
    (Handle { id, done: false }, rx)
}

impl Handle {
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Appends raw output bytes.
    #[cfg(test)]
    pub fn push(&self, bytes: &[u8]) {
        push(self.id, bytes);
    }

    pub fn finish(mut self, status: Status, code: Option<i32>) {
        self.done = true;
        finish(self.id, status, code);
    }

    /// The program stays open after the command returned: the panel keeps
    /// it as running until `finish_id`.
    pub fn detach(mut self) -> u64 {
        self.done = true;
        self.id
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.done {
            finish(self.id, Status::Stopped, None);
        }
    }
}

pub fn push(id: u64, bytes: &[u8]) {
    let mut emitted = None;
    if let Ok(mut entries) = ENTRIES.lock()
        && let Some(entry) = entries.iter_mut().find(|e| e.info.id == id)
    {
        let mut all = std::mem::take(&mut entry.pending);
        all.extend_from_slice(bytes);
        // Keep half a UTF-8 character for the next chunk.
        let cut = match std::str::from_utf8(&all) {
            Ok(_) => all.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => all.len(),
        };
        entry.pending = all.split_off(cut);
        let text = clean(&crate::commands::exec::decode(&all));
        let mut reset = false;
        let mut added = String::new();
        for ch in text.chars() {
            if entry.cr && ch != '\n' {
                let start = entry.out.rfind('\n').map_or(0, |p| p + 1);
                entry.out.truncate(start);
                if let Some(p) = added.rfind('\n') {
                    added.truncate(p + 1);
                } else {
                    added.clear();
                    reset = true;
                }
            }
            entry.cr = ch == '\r';
            if ch != '\r' {
                entry.out.push(ch);
                added.push(ch);
            }
        }
        if entry.out.len() > MAX_KEPT_CHARS {
            let over = entry.out.len() - MAX_KEPT_CHARS;
            let at = entry.out[over..].find('\n').map_or(over, |p| over + p + 1);
            let at = entry.out.ceil_char_boundary(at);
            entry.out.drain(..at);
        }
        if !added.is_empty() || reset {
            emitted = Some((added, reset));
        }
    }
    if let (Some((text, reset_line)), Some(app)) = (emitted, APP.get()) {
        let _ = app.emit(
            "terminal://output",
            Output {
                id,
                text: &text,
                reset_line,
            },
        );
    }
}

pub fn finish(id: u64, status: Status, code: Option<i32>) {
    if let Ok(mut entries) = ENTRIES.lock()
        && let Some(entry) = entries.iter_mut().find(|e| e.info.id == id)
        && entry.info.status == Status::Running
    {
        entry.info.status = status;
        entry.info.code = code;
        entry.stop = None;
    }
    changed();
}

/// Colour codes and cursor moves mean nothing in the panel.
fn clean(text: &str) -> String {
    static ESCAPES: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[@-Z\\-_])")
            .expect("static pattern")
    });
    ESCAPES
        .replace_all(text, "")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        .collect()
}

pub fn list() -> Vec<Info> {
    ENTRIES
        .lock()
        .map(|entries| entries.iter().map(|e| e.info.clone()).collect())
        .unwrap_or_default()
}

/// Ends a running command; false when it was not running.
pub fn stop(id: u64) -> bool {
    let tx = ENTRIES.lock().ok().and_then(|mut entries| {
        entries
            .iter_mut()
            .find(|e| e.info.id == id)
            .and_then(|e| e.stop.take())
    });
    tx.is_some_and(|tx| tx.send(()).is_ok())
}

/// For the model: status and the end of the output.
pub fn read_for_model(id: u64) -> Result<String, String> {
    let entries = ENTRIES
        .lock()
        .map_err(|_| "state lock poisoned".to_string())?;
    let entry = entries
        .iter()
        .find(|e| e.info.id == id)
        .ok_or_else(|| format!("there is no command {id} in the terminal"))?;
    let state = match (entry.info.status, entry.info.code) {
        (Status::Running, _) => "still running".to_string(),
        (Status::Exited, Some(code)) => format!("ended with exit code {code}"),
        (Status::Exited, None) => "ended".to_string(),
        (Status::Stopped, _) => "was stopped".to_string(),
    };
    let out = &entry.out;
    let tail = if out.len() > MAX_TOOL_CHARS {
        let from = out.ceil_char_boundary(out.len() - MAX_TOOL_CHARS);
        format!("[… earlier output left out …]\n{}", &out[from..])
    } else {
        out.clone()
    };
    Ok(format!(
        "command {id} `{}` {state}\noutput:\n{tail}",
        entry.info.title
    ))
}

#[tauri::command]
pub fn terminal_list() -> Vec<Info> {
    list()
}

#[tauri::command]
pub fn terminal_output(id: u64) -> String {
    ENTRIES
        .lock()
        .ok()
        .and_then(|entries| {
            entries
                .iter()
                .find(|e| e.info.id == id)
                .map(|e| e.out.clone())
        })
        .unwrap_or_default()
}

#[tauri::command]
pub fn terminal_stop(id: u64) {
    stop(id);
}

/// Takes a finished command off the list; a running one is stopped first.
#[tauri::command]
pub fn terminal_close(id: u64) {
    stop(id);
    if let Ok(mut entries) = ENTRIES.lock() {
        entries.retain(|e| e.info.id != id || e.info.status == Status::Running);
    }
    changed();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(id: u64) -> String {
        terminal_output(id)
    }

    #[test]
    fn the_panel_keeps_text_without_codes_and_progress_lines() {
        let (handle, _stop) = open("t".into(), ".".into());
        handle.push(b"\x1b[32mgr\xc3");
        handle.push(b"\xbcn\x1b[0m\n10%\r20%\r");
        handle.push(b"100%\r\nfertig\n");
        assert_eq!(output(handle.id()), "grün\n100%\nfertig\n");
        let id = handle.id();
        handle.finish(Status::Exited, Some(0));
        assert!(read_for_model(id).unwrap().contains("exit code 0"));
        assert!(!stop(id));
    }

    #[test]
    fn a_stop_reaches_the_command_and_a_drop_ends_it() {
        let (handle, mut rx) = open("t".into(), ".".into());
        let id = handle.id();
        assert!(stop(id));
        assert!(rx.try_recv().is_ok());
        drop(handle);
        let info = list().into_iter().find(|i| i.id == id).unwrap();
        assert_eq!(info.status, Status::Stopped);
    }
}
