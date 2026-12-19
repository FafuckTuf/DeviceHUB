use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 1_048_576; // 1 MB
const LOG_FILE_NAME: &str = "asuslighthub.log";
const LOG_BACKUP_NAME: &str = "asuslighthub.1.log";

static LOGGER: OnceLock<FileLogger> = OnceLock::new();

/// Returns `%APPDATA%\ASUSlightHub\logs` (falling back to `%TEMP%\ASUSlightHub\logs`).
pub fn logs_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("ASUSlightHub")
        .join("logs")
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn rotate_if_needed(dir: &Path) {
    let current = dir.join(LOG_FILE_NAME);
    let backup = dir.join(LOG_BACKUP_NAME);
    let should_rotate = fs::metadata(&current)
        .map(|m| m.len() > MAX_LOG_BYTES)
        .unwrap_or(false);
    if should_rotate {
        let _ = fs::remove_file(&backup);
        let _ = fs::rename(&current, &backup);
    }
}

fn open_log_writer(dir: &Path) -> Option<BufWriter<File>> {
    if fs::create_dir_all(dir).is_err() {
        return None;
    }
    rotate_if_needed(dir);
    let path = dir.join(LOG_FILE_NAME);
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
        .map(BufWriter::new)
}

struct FileLogger {
    writer: Mutex<Option<BufWriter<File>>>,
    level: LevelFilter,
}

impl FileLogger {
    fn write_line(&self, line: &str) {
        let mut guard = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(writer) = guard.as_mut() {
            let _ = writer.write_all(line.as_bytes());
            let _ = writer.flush();
        }
    }
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "[{}][{}][{}] {}\n",
            unix_secs(),
            record.level(),
            record.target(),
            record.args()
        );
        self.write_line(&line);
    }

    fn flush(&self) {
        let mut guard = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(writer) = guard.as_mut() {
            let _ = writer.flush();
        }
    }
}

fn format_panic_line(info: &std::panic::PanicHookInfo<'_>) -> String {
    let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    };

    let location = info
        .location()
        .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
        .unwrap_or_else(|| "unknown location".to_string());

    format!(
        "[{}][PANIC][panic] {} at {}\n",
        unix_secs(),
        payload,
        location
    )
}

/// Initializes the rotating file logger and installs a panic hook that flushes
/// panic details to disk before process termination. Safe to call more than once.
pub fn init_logging() {
    if LOGGER.get().is_some() {
        return;
    }

    let level = if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };

    let dir = logs_dir();
    let writer = open_log_writer(&dir);

    let logger = LOGGER.get_or_init(|| FileLogger {
        writer: Mutex::new(writer),
        level,
    });

    if log::set_logger(logger).is_ok() {
        log::set_max_level(level);
    }

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(active_logger) = LOGGER.get() {
            let line = format_panic_line(info);
            active_logger.write_line(&line);
        }
        prev_hook(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn rotates_log_when_exceeding_max_size() {
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "asuslighthub_log_rotate_test_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::create_dir_all(&dir);

        let current = dir.join(LOG_FILE_NAME);
        let backup = dir.join(LOG_BACKUP_NAME);
        let oversized = vec![b'x'; (MAX_LOG_BYTES as usize) + 16];
        fs::write(&current, oversized).expect("write oversized log");

        rotate_if_needed(&dir);

        assert!(
            !current.exists(),
            "active log should have been rotated away"
        );
        assert!(backup.exists(), "backup log should exist after rotation");
        assert!(
            fs::metadata(&backup).expect("backup meta").len() > MAX_LOG_BYTES,
            "rotated backup should preserve original content"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
