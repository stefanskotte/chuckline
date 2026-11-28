//! Git info. The branch comes from reading .git/HEAD directly (microseconds, no
//! subprocess). Only the dirty/ahead/behind status needs `git status`, which runs
//! through the non-blocking slow-job machinery.
use crate::config::GitCfg;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicI32;

pub struct Repo {
    pub root: PathBuf,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
}

pub struct Head {
    pub branch: Option<String>,
    pub detached: Option<String>,
    pub state: Option<&'static str>,
    pub stash: usize,
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Status {
    pub ahead: u32,
    pub behind: u32,
    pub staged: u32,
    pub modified: u32,
    pub untracked: u32,
    pub conflicts: u32,
}

impl Status {
    pub fn encode(&self) -> String {
        format!("{} {} {} {} {} {}", self.ahead, self.behind, self.staged, self.modified, self.untracked, self.conflicts)
    }
    pub fn decode(s: &str) -> Option<Status> {
        let n: Vec<u32> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        (n.len() == 6).then(|| Status { ahead: n[0], behind: n[1], staged: n[2], modified: n[3], untracked: n[4], conflicts: n[5] })
    }
    pub fn dirty(&self) -> bool {
        self.staged + self.modified + self.untracked > 0
    }
}

pub fn find_repo(cwd: &str) -> Option<Repo> {
    let mut dir = Some(Path::new(cwd));
    while let Some(d) = dir {
        let dotgit = d.join(".git");
        if let Ok(meta) = std::fs::metadata(&dotgit) {
            let git_dir = if meta.is_dir() {
                dotgit
            } else {
                let s = std::fs::read_to_string(&dotgit).ok()?;
                let p = s.trim().strip_prefix("gitdir:")?.trim();
                let p = Path::new(p);
                if p.is_absolute() { p.to_path_buf() } else { d.join(p) }
            };
            let common_dir = std::fs::read_to_string(git_dir.join("commondir"))
                .ok()
                .map(|c| {
                    let c = Path::new(c.trim());
                    if c.is_absolute() { c.to_path_buf() } else { git_dir.join(c) }
                })
                .unwrap_or_else(|| git_dir.clone());
            return Some(Repo { root: d.to_path_buf(), git_dir, common_dir });
        }
        dir = d.parent();
    }
    None
}

pub fn read_head(repo: &Repo, want_stash: bool) -> Head {
    let head = std::fs::read_to_string(repo.git_dir.join("HEAD")).unwrap_or_default();
    let head = head.trim();
    let (branch, detached) = match head.strip_prefix("ref:") {
        Some(r) => {
            let r = r.trim();
            (Some(r.strip_prefix("refs/heads/").unwrap_or(r).to_string()), None)
        }
        None if head.len() >= 7 => (None, Some(head[..7].to_string())),
        None => (None, None),
    };
    let g = &repo.git_dir;
    let state = if g.join("rebase-merge").exists() || g.join("rebase-apply").exists() {
        Some("REBASE")
    } else if g.join("MERGE_HEAD").exists() {
        Some("MERGE")
    } else if g.join("CHERRY_PICK_HEAD").exists() {
        Some("CHERRY-PICK")
    } else if g.join("REVERT_HEAD").exists() {
        Some("REVERT")
    } else if g.join("BISECT_LOG").exists() {
        Some("BISECT")
    } else {
        None
    };
    let stash = if want_stash {
        std::fs::read(repo.common_dir.join("logs/refs/stash"))
            .map(|b| b.iter().filter(|c| **c == b'\n').count())
            .unwrap_or(0)
    } else {
        0
    };
    Head { branch, detached, state, stash }
}

pub fn parse_porcelain_v2(out: &str) -> Status {
    let mut s = Status::default();
    for line in out.lines() {
        if let Some(ab) = line.strip_prefix("# branch.ab ") {
            for p in ab.split_whitespace() {
                if let Some(a) = p.strip_prefix('+') {
                    s.ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = p.strip_prefix('-') {
                    s.behind = b.parse().unwrap_or(0);
                }
            }
            continue;
        }
        let mut chars = line.chars();
        match chars.next() {
            Some('1') | Some('2') => {
                let xy: Vec<char> = line.get(2..4).unwrap_or("..").chars().collect();
                if xy.first().is_some_and(|c| *c != '.') {
                    s.staged += 1;
                }
                if xy.get(1).is_some_and(|c| *c != '.') {
                    s.modified += 1;
                }
            }
            Some('u') => s.conflicts += 1,
            Some('?') => s.untracked += 1,
            _ => {}
        }
    }
    s
}

pub fn compute_status(root: &str, cfg: &GitCfg, pid: &AtomicI32) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root).args(["--no-optional-locks", "status", "--porcelain=v2", "--branch"]);
    cmd.arg(if cfg.untracked { "--untracked-files=normal" } else { "--untracked-files=no" });
    if cfg.ignore_submodules {
        cmd.arg("--ignore-submodules=dirty");
    }
    cmd.env("GIT_OPTIONAL_LOCKS", "0").env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0");
    let out = crate::slow::run_cmd(cmd, pid)?;
    Some(parse_porcelain_v2(&out).encode())
}
