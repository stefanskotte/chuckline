use crate::config::{Config, CustomSeg};
use crate::ctx::Ctx;
use crate::glyphs::Glyphs;
use crate::slow::{self, Job, Outcome};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicI32;
use std::time::Instant;

pub const KNOWN: &[(&str, &str)] = &[
    ("user", "username (auto: only as root, over ssh, or when not default_user)"),
    ("host", "hostname (auto: only over ssh)"),
    ("cwd", "current directory, shortened to cwd.max_depth"),
    ("readonly", "lock marker when the directory is not writable"),
    ("git", "branch (instant) + status counts (non-blocking git status)"),
    ("venv", "python virtualenv or conda env"),
    ("aws", "AWS_PROFILE / AWS_VAULT"),
    ("kube", "current kubernetes context (reads kubeconfig)"),
    ("jobs", "number of background jobs"),
    ("duration", "runtime of the last command (>= duration.min_ms)"),
    ("time", "clock (time.format)"),
    ("status", "exit code of the last command (hidden on success)"),
];

pub struct Seg {
    pub text: String,
    pub role: String,
    /// Lower is dropped first when the prompt is too wide.
    pub priority: u8,
    pub kind: &'static str,
}

/// Slow inputs, gathered up front so they run in parallel.
pub struct Pending {
    git: Option<(crate::git::Repo, Option<Job>)>,
    custom: Vec<(String, Job)>,
}

pub struct Ready {
    git: Option<(crate::git::Repo, Option<Outcome>)>,
    custom: HashMap<String, Outcome>,
}

fn enabled(cfg: &Config, name: &str) -> bool {
    cfg.segments.iter().any(|s| s == name)
}

pub fn start(cfg: &Config, ctx: &Ctx) -> Pending {
    let mut p = Pending { git: None, custom: vec![] };
    if enabled(cfg, "git") {
        if let Some(repo) = crate::git::find_repo(&ctx.cwd) {
            let job = cfg.git.status.then(|| {
                let root = repo.root.to_string_lossy().into_owned();
                let key = format!("git:{root}");
                let gcfg = cfg.git.clone();
                let r2 = root.clone();
                slow::launch(
                    key.clone(),
                    0,
                    vec!["git".into(), key, cfg.timeout_ms.to_string(), root],
                    Box::new(move |pid| crate::git::compute_status(&r2, &gcfg, pid)),
                )
            });
            p.git = Some((repo, job));
        }
    }
    for cs in &cfg.custom {
        if !enabled(cfg, &format!("custom:{}", cs.name)) || !custom_applies(cs, &ctx.cwd) {
            continue;
        }
        let key = format!("custom:{}:{}", cs.name, ctx.cwd);
        let refresh = vec![
            "custom".into(),
            key.clone(),
            cs.timeout_ms.unwrap_or(cfg.timeout_ms).to_string(),
            cs.name.clone(),
            ctx.cwd.clone(),
        ];
        let c2 = cs.clone();
        let cwd = ctx.cwd.clone();
        let job = slow::launch(key, cs.ttl_secs * 1000, refresh, Box::new(move |pid| run_custom(&c2, &cwd, pid)));
        p.custom.push((cs.name.clone(), job));
    }
    p
}

pub fn finish(p: Pending, deadline: Instant) -> Ready {
    Ready {
        git: p.git.map(|(repo, job)| (repo, job.map(|j| j.wait(deadline)))),
        custom: p.custom.into_iter().map(|(n, j)| (n, j.wait(deadline))).collect(),
    }
}

fn custom_applies(cs: &CustomSeg, cwd: &str) -> bool {
    let file_ok = cs.when_file.is_empty() || cs.when_file.iter().any(|f| Path::new(cwd).join(f).exists());
    let env_ok = cs.when_env.is_empty() || cs.when_env.iter().any(|e| std::env::var_os(e).is_some_and(|v| !v.is_empty()));
    file_ok && env_ok
}

pub fn run_custom(cs: &CustomSeg, cwd: &str, pid: &AtomicI32) -> Option<String> {
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg(&cs.command).current_dir(cwd);
    let out = slow::run_cmd(cmd, pid)?;
    Some(out.lines().next().unwrap_or("").trim().to_string())
}

fn icon<'a>(cfg: &'a Config, name: &str, default: &'a str) -> &'a str {
    cfg.icons.get(name).map(|s| s.as_str()).unwrap_or(default)
}

fn with_icon(ic: &str, text: &str) -> String {
    if ic.is_empty() {
        text.to_string()
    } else if ic.ends_with(' ') || ic.ends_with(':') {
        format!("{ic}{text}")
    } else {
        format!("{ic} {text}")
    }
}

pub fn cwd_text(cfg: &Config, ctx: &Ctx, g: &Glyphs, depth: usize) -> (String, bool) {
    let c = &cfg.cwd;
    let home = ctx.home.trim_end_matches('/');
    let in_home = !home.is_empty() && (ctx.cwd == home || ctx.cwd.starts_with(&format!("{home}/")));
    let is_home = in_home && ctx.cwd == home;
    let rest = if in_home { &ctx.cwd[home.len()..] } else { ctx.cwd.as_str() };
    let mut parts: Vec<String> = rest.split('/').filter(|p| !p.is_empty()).map(String::from).collect();
    if c.style == "basename" {
        let last = parts.pop().unwrap_or_else(|| if in_home { c.home_symbol.clone() } else { "/".into() });
        return (last, is_home);
    }
    if c.style == "fish" && parts.len() > 1 {
        let n = parts.len() - 1;
        for p in parts.iter_mut().take(n) {
            let mut it = p.chars();
            let first = it.next().unwrap_or_default();
            *p = if first == '.' { format!(".{}", it.next().unwrap_or_default()) } else { first.to_string() };
        }
    }
    let mut items: Vec<String> = Vec::new();
    if parts.len() > depth.max(1) {
        parts.drain(..parts.len() - depth.max(1));
        items.push(g.ellipsis.to_string());
    }
    items.extend(parts);
    let thin = c.thin_separators && !g.thin.is_empty();
    let sep = if thin { format!(" {} ", g.thin) } else { "/".to_string() };
    if in_home && !c.home_symbol.is_empty() {
        items.insert(0, c.home_symbol.clone());
    }
    let s = if in_home {
        items.join(&sep)
    } else if thin {
        items.insert(0, "/".into());
        items.join(&sep)
    } else {
        format!("/{}", items.join("/"))
    };
    (if s.is_empty() { "/".into() } else { s }, is_home)
}

fn signal_name(code: i32) -> Option<&'static str> {
    if code <= 128 {
        return None;
    }
    Some(match code - 128 {
        libc::SIGHUP => "HUP",
        libc::SIGINT => "INT",
        libc::SIGQUIT => "QUIT",
        libc::SIGILL => "ILL",
        libc::SIGABRT => "ABRT",
        libc::SIGKILL => "KILL",
        libc::SIGSEGV => "SEGV",
        libc::SIGPIPE => "PIPE",
        libc::SIGTERM => "TERM",
        libc::SIGBUS => "BUS",
        libc::SIGTSTP => "TSTP",
        _ => return None,
    })
}

fn fmt_duration(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else if ms < 10_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else if ms < 60_000 {
        format!("{}s", ms / 1000)
    } else if ms < 3_600_000 {
        format!("{}m{}s", ms / 60_000, (ms / 1000) % 60)
    } else {
        format!("{}h{}m", ms / 3_600_000, (ms / 60_000) % 60)
    }
}

fn kube_context() -> Option<String> {
    let path = std::env::var("KUBECONFIG")
        .ok()
        .and_then(|k| k.split(':').next().map(String::from))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| crate::util::home().join(".kube/config").to_string_lossy().into_owned());
    let s = std::fs::read_to_string(path).ok()?;
    s.lines()
        .find_map(|l| l.strip_prefix("current-context:"))
        .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|v| !v.is_empty())
}

pub fn build(cfg: &Config, ctx: &Ctx, g: &Glyphs, ready: &Ready, cwd_depth: usize) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut push = |text: String, role: &str, priority: u8, kind: &'static str| {
        out.push(Seg { text, role: role.to_string(), priority, kind });
    };
    for name in &cfg.segments {
        match name.as_str() {
            "user" => {
                let show = match cfg.user.show.as_str() {
                    "always" => true,
                    "never" => false,
                    _ => ctx.root || ctx.ssh || (!cfg.user.default_user.is_empty() && cfg.user.default_user != ctx.user),
                };
                if show {
                    push(with_icon(icon(cfg, "user", ""), &ctx.user), if ctx.root { "user_root" } else { "user" }, 6, "user");
                }
            }
            "host" => {
                let show = match cfg.host.show.as_str() {
                    "always" => true,
                    "never" => false,
                    _ => ctx.ssh,
                };
                if show {
                    let h = if cfg.host.short { ctx.host.split('.').next().unwrap_or("") } else { &ctx.host };
                    push(with_icon(icon(cfg, "host", ""), h), if ctx.ssh { "ssh" } else { "host" }, 5, "host");
                }
            }
            "cwd" => {
                let (t, home) = cwd_text(cfg, ctx, g, cwd_depth);
                push(with_icon(icon(cfg, "cwd", ""), &t), if home { "cwd_home" } else { "cwd" }, 10, "cwd");
            }
            "readonly" => {
                if !crate::util::is_writable(&ctx.cwd) {
                    push(icon(cfg, "readonly", g.lock).to_string(), "readonly", 7, "readonly");
                }
            }
            "git" => {
                let Some((repo, outcome)) = &ready.git else { continue };
                let head = crate::git::read_head(repo, cfg.git.stash);
                let mut t = with_icon(
                    icon(cfg, "git", g.branch),
                    &match (&head.branch, &head.detached) {
                        (Some(b), _) => b.clone(),
                        (None, Some(sha)) => format!("{}{sha}", g.detached),
                        _ => "?".into(),
                    },
                );
                if let Some(st) = head.state {
                    t.push('|');
                    t.push_str(st);
                }
                let mut role = "git_clean";
                match outcome.as_ref().and_then(|o| o.value.as_deref().and_then(crate::git::Status::decode).map(|s| (s, o.stale))) {
                    Some((s, stale)) => {
                        if s.conflicts > 0 {
                            role = "git_conflict";
                        } else if s.dirty() {
                            role = "git_dirty";
                        }
                        let mut add = |n: u32, sym: &str| {
                            if n > 0 {
                                t.push(' ');
                                t.push_str(sym);
                                if cfg.git.counts {
                                    t.push_str(&n.to_string());
                                }
                            }
                        };
                        add(s.ahead, g.ahead);
                        add(s.behind, g.behind);
                        add(s.staged, g.staged);
                        add(s.modified, g.modified);
                        add(s.untracked, g.untracked);
                        add(s.conflicts, g.conflict);
                        if stale && !cfg.git.stale_marker.is_empty() {
                            t.push_str(&cfg.git.stale_marker);
                        }
                    }
                    None if outcome.is_some() => {
                        t.push(' ');
                        t.push_str(g.ellipsis);
                    }
                    None => {}
                }
                if head.stash > 0 {
                    t.push(' ');
                    t.push_str(g.stash);
                    if cfg.git.counts {
                        t.push_str(&head.stash.to_string());
                    }
                }
                push(t, role, 8, "git");
            }
            "venv" => {
                let v = std::env::var("VIRTUAL_ENV").ok().filter(|v| !v.is_empty()).map(|v| {
                    let p = Path::new(&v);
                    let base = p.file_name().map(|b| b.to_string_lossy().into_owned()).unwrap_or_default();
                    if matches!(base.as_str(), ".venv" | "venv" | "env" | ".env") {
                        p.parent().and_then(|x| x.file_name()).map(|b| b.to_string_lossy().into_owned()).unwrap_or(base)
                    } else {
                        base
                    }
                });
                let v = v.or_else(|| {
                    std::env::var("CONDA_DEFAULT_ENV").ok().filter(|c| !c.is_empty() && (cfg.venv.conda_base || c != "base"))
                });
                if let Some(v) = v {
                    push(with_icon(icon(cfg, "venv", "py"), &v), "venv", 4, "venv");
                }
            }
            "aws" => {
                if let Some(p) = std::env::var("AWS_VAULT").ok().or_else(|| std::env::var("AWS_PROFILE").ok()).filter(|p| !p.is_empty()) {
                    push(with_icon(icon(cfg, "aws", "aws"), &p), "aws", 3, "aws");
                }
            }
            "kube" => {
                if let Some(k) = kube_context() {
                    push(with_icon(icon(cfg, "kube", "k8s"), &k), "kube", 3, "kube");
                }
            }
            "jobs" => {
                if ctx.jobs > 0 {
                    push(with_icon(icon(cfg, "jobs", g.jobs), &ctx.jobs.to_string()), "jobs", 5, "jobs");
                }
            }
            "duration" => {
                if ctx.duration_ms >= cfg.duration.min_ms && ctx.duration_ms > 0 {
                    push(with_icon(icon(cfg, "duration", ""), &fmt_duration(ctx.duration_ms)), "duration", 2, "duration");
                }
            }
            "time" => push(with_icon(icon(cfg, "time", ""), &crate::util::format_time(&cfg.time.format)), "time", 1, "time"),
            "status" => {
                let failed_pipe = cfg.status.pipestatus && ctx.pipestatus.len() > 1 && ctx.pipestatus.iter().any(|c| *c != 0);
                if ctx.status != 0 || failed_pipe {
                    let body = if failed_pipe {
                        ctx.pipestatus.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("|")
                    } else {
                        match signal_name(ctx.status).filter(|_| cfg.status.signal_names) {
                            Some(s) => s.to_string(),
                            None => ctx.status.to_string(),
                        }
                    };
                    let role = if ctx.status != 0 { "status_err" } else { "status_ok" };
                    push(with_icon(icon(cfg, "status", g.fail), &body), role, 9, "status");
                } else if cfg.status.show_ok {
                    push(icon(cfg, "status_ok", g.ok).to_string(), "status_ok", 9, "status");
                }
            }
            other => {
                if let Some(n) = other.strip_prefix("custom:") {
                    if let Some(v) = ready.custom.get(n).and_then(|o| o.value.clone()).filter(|v| !v.is_empty()) {
                        push(with_icon(icon(cfg, other, ""), &v), other, 3, "custom");
                    }
                }
            }
        }
    }
    out
}
