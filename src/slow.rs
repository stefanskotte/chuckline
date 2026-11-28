//! Non-blocking execution of slow segment work.
//!
//! Every slow value (git status, custom commands) runs on its own thread while the
//! fast segments render. The main thread waits until one shared deadline. A job
//! that misses it is killed, its last cached value is used, and a detached
//! `chuckline __refresh` process fills the cache for the next prompt. A key that
//! timed out is marked "slow" for a while so following prompts don't wait on it
//! at all (stale-while-revalidate).
use crate::{cache, util};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub const SLOW_WINDOW_MS: u64 = 60_000;

pub type Compute = Box<dyn FnOnce(&AtomicI32) -> Option<String> + Send>;

pub struct Job {
    key: String,
    rx: Option<mpsc::Receiver<Option<String>>>,
    pid: Arc<AtomicI32>,
    cached: Option<String>,
    refresh: Vec<String>,
    immediate: Option<Outcome>,
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub value: Option<String>,
    pub stale: bool,
}

pub fn launch(key: String, ttl_ms: u64, refresh: Vec<String>, compute: Compute) -> Job {
    let entry = cache::read(&key);
    let now = util::now_ms();
    let cached = entry.as_ref().filter(|e| e.written > 0).map(|e| e.value.clone());
    let mut job = Job { key, rx: None, pid: Arc::new(AtomicI32::new(0)), cached, refresh, immediate: None };
    if let Some(e) = &entry {
        if ttl_ms > 0 && e.written > 0 && now.saturating_sub(e.written) < ttl_ms {
            job.immediate = Some(Outcome { value: job.cached.clone(), stale: false });
            return job;
        }
        if e.slow_until > now {
            spawn_refresh(&job.refresh);
            job.immediate = Some(Outcome { value: job.cached.clone(), stale: true });
            return job;
        }
    }
    let (tx, rx) = mpsc::channel();
    let pid = job.pid.clone();
    std::thread::spawn(move || {
        let _ = tx.send(compute(&pid));
    });
    job.rx = Some(rx);
    job
}

impl Job {
    pub fn wait(self, deadline: Instant) -> Outcome {
        if let Some(o) = self.immediate {
            return o;
        }
        let Some(rx) = self.rx else { return Outcome { value: None, stale: false } };
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(v) => {
                let v = v.unwrap_or_default();
                if self.cached.as_deref() != Some(v.as_str()) {
                    cache::write(&self.key, &v, 0);
                }
                Outcome { value: Some(v), stale: false }
            }
            Err(_) => {
                let pid = self.pid.load(Ordering::SeqCst);
                if pid > 0 {
                    unsafe { libc::kill(pid, libc::SIGKILL) };
                }
                // Keep the old value, flag as slow, refresh in the background.
                match &self.cached {
                    Some(v) => cache::write(&self.key, v, util::now_ms() + SLOW_WINDOW_MS),
                    None => write_unknown(&self.key),
                }
                spawn_refresh(&self.refresh);
                Outcome { value: self.cached, stale: true }
            }
        }
    }
}

fn write_unknown(key: &str) {
    let data = format!("0\n{}\n", util::now_ms() + SLOW_WINDOW_MS);
    let _ = util::atomic_write(&cache::path(key), data.as_bytes());
}

pub fn spawn_refresh(args: &[String]) {
    if args.is_empty() {
        return;
    }
    let mut v: Vec<&str> = vec!["__refresh"];
    v.extend(args.iter().map(String::as_str));
    spawn_detached(&v);
}

/// Start `chuckline <args>` fully detached: no stdio, own process group, so
/// bash's $(...) never waits for it.
pub fn spawn_detached(args: &[&str]) {
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// Run a command, publishing its pid so the caller can kill it on timeout.
pub fn run_cmd(mut cmd: Command, pid: &AtomicI32) -> Option<String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    pid.store(child.id() as i32, Ordering::SeqCst);
    let mut buf = Vec::new();
    let _ = child.stdout.take()?.read_to_end(&mut buf);
    let st = child.wait().ok()?;
    pid.store(0, Ordering::SeqCst);
    st.success().then(|| String::from_utf8_lossy(&buf).into_owned())
}

/// `chuckline __refresh <kind> <key> <budget_ms> <args...>` — runs detached.
pub fn refresh_main(args: &[String]) -> i32 {
    if args.len() < 3 {
        return 2;
    }
    let (kind, key, budget) = (&args[0], args[1].clone(), args[2].parse::<u64>().unwrap_or(40));
    let Some(_lock) = cache::try_lock(&key) else { return 0 };
    let compute: Compute = match kind.as_str() {
        "git" if args.len() >= 4 => {
            let (cfg, _) = crate::config::load();
            let root = args[3].clone();
            Box::new(move |pid| crate::git::compute_status(&root, &cfg.git, pid))
        }
        "custom" if args.len() >= 5 => {
            let (cfg, _) = crate::config::load();
            let Some(cs) = cfg.custom.iter().find(|c| c.name == args[3]).cloned() else { return 0 };
            let cwd = args[4].clone();
            Box::new(move |pid| crate::segments::run_custom(&cs, &cwd, pid))
        }
        _ => return 2,
    };
    let start = Instant::now();
    let (tx, rx) = mpsc::channel();
    let pid = Arc::new(AtomicI32::new(0));
    let p2 = pid.clone();
    std::thread::spawn(move || {
        let _ = tx.send(compute(&p2));
    });
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(v) => {
            let took = start.elapsed().as_millis() as u64;
            // Fast enough again? Clear the slow flag so prompts go live.
            let slow_until = if took < budget { 0 } else { util::now_ms() + SLOW_WINDOW_MS };
            cache::write(&key, &v.unwrap_or_default(), slow_until);
            0
        }
        Err(_) => {
            let p = pid.load(Ordering::SeqCst);
            if p > 0 {
                unsafe { libc::kill(p, libc::SIGKILL) };
            }
            1
        }
    }
}
