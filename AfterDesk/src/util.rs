//! Small shared helpers.

use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;

/// A thread-safe callback used by background services to wake the UI event loop when
/// they have a result ready. Keeps services completely decoupled from the windowing layer.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// A waker that does nothing (useful for tests).
#[allow(dead_code)]
pub fn noop_waker() -> Waker {
    Arc::new(|| {})
}

/// Serialises `value` as pretty JSON (4-space indent, matching the original files) and
/// writes it atomically: write to a temp file, then rename over the target. A crash
/// mid-write can therefore never leave a truncated config/history file behind.
pub fn write_json_atomic<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut ser = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    value.serialize(&mut ser).map_err(io::Error::other)?;

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(&bytes)?;
    // On the disk before it takes the old file's place, in case the power goes.
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)
}

/// [`write_json_atomic`] for files with chat text, which may be sealed (see [`crate::vault`]).
pub fn write_private_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::vault::write(path, &serde_json::to_vec_pretty(value)?)
}

/// Reads a file of the user's. `Ok(None)` if there is none yet; an error means there is one
/// that can't be read right now, which must not be mistaken for that.
pub fn read_if_exists(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read(path) {
        Ok(stored) => String::from_utf8(crate::vault::unseal(stored)?)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Renames an unusable file to `<name>.bak`, so a new one doesn't overwrite it. Returns
/// whether its place is free now.
pub fn set_aside(path: &Path, reason: &str) -> bool {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    log::warn!("{} is unusable ({reason}); setting it aside", path.display());
    std::fs::rename(path, backup)
        .inspect_err(|e| log::error!("Couldn't set it aside, so nothing will be saved: {e}"))
        .is_ok()
}

/// A random number below `n` (which must not be 0).
pub fn random_below(n: u64) -> u64 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(()) % n
}

/// Current time as used in chat history timestamps (UTC, `YYYY-MM-DD HH:MM:SS`).
pub fn timestamp_now() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// What the user's clock showed at a [`timestamp_now`].
pub fn local_time(timestamp: &str) -> Option<chrono::NaiveDateTime> {
    let time = chrono::NaiveDateTime::parse_from_str(timestamp, "%Y-%m-%d %H:%M:%S").ok()?;
    Some(time.and_utc().with_timezone(&chrono::Local).naive_local())
}

/// The day `time` belongs to for somebody who is still up after midnight.
pub fn waking_day(time: chrono::NaiveDateTime) -> chrono::NaiveDate {
    (time - chrono::TimeDelta::hours(5)).date()
}

pub fn part_of_day(time: chrono::NaiveDateTime) -> &'static str {
    match chrono::Timelike::hour(&time) {
        0..5 => "the middle of the night",
        5..12 => "morning",
        12..18 => "afternoon",
        _ => "evening",
    }
}
