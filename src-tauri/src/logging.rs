use log::{Level, LevelFilter, Log, Metadata, Record};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 1_048_576; // 1 MB
const LOG_FILE_NAME: &str = "devicehub.log";
const LOG_BACKUP_NAME: &str = "devicehub.1.log";

static LOGGER: OnceLock<FileLogger> = OnceLock::new();
static INIT_ONCE: Once = Once::new();

/// Returns `%APPDATA%\DeviceHUB\logs` (falling back to `%TEMP%\DeviceHUB\logs`).
pub fn logs_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("DeviceHUB")
        .join("logs")
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn rotate_force(dir: &Path) -> bool {
    let current = dir.join(LOG_FILE_NAME);
    let backup = dir.join(LOG_BACKUP_NAME);
    let _ = fs::remove_file(&backup);
    fs::rename(&current, &backup).is_ok()
}

fn rotate_if_needed(dir: &Path) {
    let current = dir.join(LOG_FILE_NAME);
    let should_rotate = fs::metadata(&current)
        .map(|m| m.len() >= MAX_LOG_BYTES)
        .unwrap_or(false);
    if should_rotate {
        rotate_force(dir);
    }
}

fn open_log_file(dir: &Path) -> (Option<BufWriter<File>>, u64) {
    let path = dir.join(LOG_FILE_NAME);
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(file) => {
            let len = file.metadata().map(|m| m.len()).unwrap_or(0);
            (Some(BufWriter::new(file)), len)
        }
        Err(_) => (None, 0),
    }
}

fn open_log_state(dir: &Path) -> LogState {
    if fs::create_dir_all(dir).is_err() {
        return LogState {
            dir: dir.to_path_buf(),
            writer: None,
            written: 0,
        };
    }
    rotate_if_needed(dir);
    let (writer, written) = open_log_file(dir);
    LogState {
        dir: dir.to_path_buf(),
        writer,
        written,
    }
}

struct LogState {
    dir: PathBuf,
    writer: Option<BufWriter<File>>,
    written: u64,
}

struct FileLogger {
    state: Mutex<LogState>,
    level: LevelFilter,
}

impl FileLogger {
    fn write_line(&self, line: &str, flush_now: bool) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let bytes = line.as_bytes();

        if guard.written >= MAX_LOG_BYTES {
            // Flush and drop the open writer before renaming so Windows releases the handle.
            if let Some(mut old_writer) = guard.writer.take() {
                let _ = old_writer.flush();
            }
            let _ = rotate_force(&guard.dir);
            let (new_writer, new_len) = open_log_file(&guard.dir);
            guard.writer = new_writer;
            guard.written = new_len;
        }

        let wrote = if let Some(writer) = guard.writer.as_mut() {
            if writer.write_all(bytes).is_ok() {
                if flush_now {
                    let _ = writer.flush();
                }
                true
            } else {
                false
            }
        } else {
            false
        };
        if wrote {
            guard.written = guard.written.saturating_add(bytes.len() as u64);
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
        let flush_now = matches!(record.level(), Level::Warn | Level::Error);
        self.write_line(&line, flush_now);
    }

    fn flush(&self) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(writer) = guard.writer.as_mut() {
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
/// panic details to disk before process termination. Safe to call concurrently or more than once.
pub fn init_logging() {
    INIT_ONCE.call_once(|| {
        let level = if cfg!(debug_assertions) {
            LevelFilter::Debug
        } else {
            LevelFilter::Info
        };

        let dir = logs_dir();
        let state = open_log_state(&dir);

        let logger = LOGGER.get_or_init(|| FileLogger {
            state: Mutex::new(state),
            level,
        });

        if log::set_logger(logger).is_ok() {
            log::set_max_level(level);
        }

        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if let Some(active_logger) = LOGGER.get() {
                let line = format_panic_line(info);
                active_logger.write_line(&line, true);
            }
            prev_hook(info);
        }));
    });
}

/// Flushes any buffered log entries to disk. Call during graceful shutdown.
pub fn flush_logs() {
    if let Some(logger) = LOGGER.get() {
        logger.flush();
    }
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
            "devicehub_log_rotate_test_{}_{}",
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

    #[test]
    fn dynamically_rotates_log_at_runtime() {
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "devicehub_log_dyn_rotate_test_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::create_dir_all(&dir);

        let logger = FileLogger {
            state: Mutex::new(open_log_state(&dir)),
            level: LevelFilter::Info,
        };
        let chunk = "a".repeat(64 * 1024);
        let line = format!("{chunk}\n");
        for _ in 0..18 {
            logger.write_line(&line, false);
        }
        logger.flush();

        let current = dir.join(LOG_FILE_NAME);
        let backup = dir.join(LOG_BACKUP_NAME);
        assert!(
            backup.exists(),
            "backup log should exist after runtime rotation"
        );
        assert!(
            current.exists(),
            "active log should be reopened after rotation"
        );
        assert!(
            fs::metadata(&backup).expect("backup meta").len() >= MAX_LOG_BYTES,
            "rotated backup should hold entries up to MAX_LOG_BYTES"
        );
        assert!(
            fs::metadata(&current).expect("current meta").len() < MAX_LOG_BYTES,
            "fresh active log should be smaller than MAX_LOG_BYTES"
        );

        drop(logger);
        let _ = fs::remove_dir_all(&dir);
    }
}
