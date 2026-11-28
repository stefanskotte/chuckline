//! Tiny file cache for slow segment values.
//! Format: "<written_ms>\n<slow_until_ms>\n<value>"
use crate::util;
use std::path::PathBuf;

pub struct Entry {
    pub written: u64,
    pub slow_until: u64,
    pub value: String,
}

pub fn path(key: &str) -> PathBuf {
    util::cache_dir().join(format!("{:016x}", util::fnv1a(key.as_bytes())))
}

pub fn read(key: &str) -> Option<Entry> {
    let s = std::fs::read_to_string(path(key)).ok()?;
    let mut it = s.splitn(3, '\n');
    let written = it.next()?.parse().ok()?;
    let slow_until = it.next()?.parse().ok()?;
    let value = it.next().unwrap_or("").to_string();
    Some(Entry { written, slow_until, value })
}

pub fn write(key: &str, value: &str, slow_until: u64) {
    let data = format!("{}\n{}\n{}", util::now_ms(), slow_until, value);
    let _ = util::atomic_write(&path(key), data.as_bytes());
}

/// Exclusive lock so at most one background refresher runs per key.
/// Locks older than 30s are considered abandoned.
pub fn try_lock(key: &str) -> Option<LockGuard> {
    let p = path(key).with_extension("lock");
    let _ = std::fs::create_dir_all(util::cache_dir());
    for _ in 0..2 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => return Some(LockGuard(p)),
            Err(_) => {
                let stale = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .map(|e| e.as_secs() > 30)
                    .unwrap_or(true);
                if !stale {
                    return None;
                }
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    None
}

pub struct LockGuard(PathBuf);
impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
