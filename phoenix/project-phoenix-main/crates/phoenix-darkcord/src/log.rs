//! In-memory live debug console & event log for DARKCORD.
//! Serves as the native Rust equivalent of DevTools Console / Inspect Element
//! logs inside Project Phoenix (GPUI has no Chromium DOM inspector).

use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Plugin,
    Alert,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Plugin => "PLUGIN",
            Self::Alert => "ALERT",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp_unix: u64,
    pub level: LogLevel,
    pub source: String,
    pub message: String,
}

const MAX_ENTRIES: usize = 300;
static LOGS: LazyLock<Mutex<Vec<LogEntry>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn push(level: LogLevel, source: impl Into<String>, message: impl Into<String>) {
    let mut guard = LOGS.lock();
    guard.push(LogEntry {
        timestamp_unix: now_secs(),
        level,
        source: source.into(),
        message: message.into(),
    });
    if guard.len() > MAX_ENTRIES {
        let drop_count = guard.len() - MAX_ENTRIES;
        guard.drain(0..drop_count);
    }
}

pub fn info(source: impl Into<String>, message: impl Into<String>) {
    push(LogLevel::Info, source, message);
}

pub fn warn(source: impl Into<String>, message: impl Into<String>) {
    push(LogLevel::Warn, source, message);
}

pub fn plugin(source: impl Into<String>, message: impl Into<String>) {
    push(LogLevel::Plugin, source, message);
}

pub fn alert(source: impl Into<String>, message: impl Into<String>) {
    push(LogLevel::Alert, source, message);
}

pub fn snapshot() -> Vec<LogEntry> {
    LOGS.lock().iter().rev().cloned().collect()
}

pub fn clear() {
    LOGS.lock().clear();
}

pub fn count() -> usize {
    LOGS.lock().len()
}

pub fn format_all() -> String {
    let entries = snapshot();
    if entries.is_empty() {
        return "DARKCORD Logs: (empty)".to_string();
    }
    let mut out = String::new();
    for e in entries {
        out.push_str(&format!("[{}] [{}] {}: {}\n", e.timestamp_unix, e.level.label(), e.source, e.message));
    }
    out
}
