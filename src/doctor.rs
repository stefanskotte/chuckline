//! install / doctor / repair / uninstall.
use crate::shell::{self, BEGIN, END, LOGIN_BEGIN, LOGIN_END};
use crate::util;
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Report {
    problems: usize,
    warnings: usize,
}

impl Report {
    fn ok(&self, m: &str) {
        println!("  \x1b[32m✔\x1b[0m {m}");
    }
    fn warn(&mut self, m: &str, fix: &str) {
        self.warnings += 1;
        println!("  \x1b[33m!\x1b[0m {m}");
        if !fix.is_empty() {
            println!("      → {fix}");
        }
    }
    fn bad(&mut self, m: &str, fix: &str) {
        self.problems += 1;
        println!("  \x1b[31m✘\x1b[0m {m}");
        if !fix.is_empty() {
            println!("      → {fix}");
        }
    }
}

fn backup(path: &Path) -> Option<PathBuf> {
    if !path.exists() {
        return None;
    }
    let dir = util::config_dir().join("backups");
    let _ = std::fs::create_dir_all(&dir);
    let name = path.file_name()?.to_string_lossy().trim_start_matches('.').to_string();
    let dst = dir.join(format!("{name}.{}", util::timestamp()));
    std::fs::copy(path, &dst).ok()?;
    Some(dst)
}

fn write_if_changed(path: &Path, new: &str, what: &str) -> std::io::Result<()> {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    if old == new {
        return Ok(());
    }
    if let Some(b) = backup(path) {
        println!("  backed up {} → {}", path.display(), b.display());
    }
    std::fs::write(path, new)?;
    println!("  updated {} ({what})", path.display());
    Ok(())
}

fn ensure_trailing_newline(s: &mut String) {
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
}

/// Make the shell files correct. Idempotent; backs up anything it edits.
fn fix_files(quiet_config: bool) -> std::io::Result<()> {
    let home = util::home();
    // 1. config: create if missing; back up & reset if unparseable.
    let cfgp = util::config_file();
    match std::fs::read_to_string(&cfgp) {
        Err(_) => {
            util::atomic_write(&cfgp, crate::config::template().as_bytes())?;
            println!("  created {}", cfgp.display());
        }
        Ok(s) => {
            if let Err(e) = crate::config::parse(&s) {
                let b = backup(&cfgp);
                util::atomic_write(&cfgp, crate::config::template().as_bytes())?;
                println!("  config was invalid ({e}); reset to defaults, old file saved at {}", b.map(|p| p.display().to_string()).unwrap_or_default());
            } else if !quiet_config {
                println!("  config OK: {}", cfgp.display());
            }
        }
    }
    // 2. init script
    let p = shell::write_init()?;
    println!("  wrote {}", p.display());
    // 3. ~/.bashrc: exactly one block, at the very end.
    let rc = home.join(".bashrc");
    let text = std::fs::read_to_string(&rc).unwrap_or_default();
    let (mut stripped, _) = shell::strip_blocks(&text, BEGIN, END);
    // drop stray manual init lines from older setups
    stripped = stripped
        .split_inclusive('\n')
        .filter(|l| !(l.contains("chuckline init") && !l.trim_start().starts_with('#')))
        .collect();
    while stripped.ends_with("\n\n") {
        stripped.pop();
    }
    ensure_trailing_newline(&mut stripped);
    if !stripped.is_empty() {
        stripped.push('\n');
    }
    stripped.push_str(&shell::block());
    write_if_changed(&rc, &stripped, "chuckline block at end")?;
    // 4. login file must source ~/.bashrc (macOS opens login shells).
    let lf = shell::login_file(&home);
    let ltext = std::fs::read_to_string(&lf).unwrap_or_default();
    let (lstripped, had) = shell::strip_blocks(&ltext, LOGIN_BEGIN, LOGIN_END);
    if !shell::sources_bashrc(&lstripped) || had > 0 {
        let mut n = lstripped.clone();
        if !shell::sources_bashrc(&lstripped) {
            while n.ends_with("\n\n") {
                n.pop();
            }
            ensure_trailing_newline(&mut n);
            if !n.is_empty() {
                n.push('\n');
            }
            n.push_str(&shell::login_block());
        }
        write_if_changed(&lf, &n, "loads ~/.bashrc")?;
    }
    Ok(())
}

pub fn install() -> i32 {
    println!("chuckline install");
    if let Err(e) = fix_files(false) {
        eprintln!("install failed: {e}");
        return 1;
    }
    println!("\nDone. Open a new terminal tab (or run: source ~/.bashrc).");
    println!("Next: `chuckline configure` for the setup screen, or ask your AI agent to");
    println!("run `chuckline agent-guide` and set it up for you.");
    login_shell_hint();
    0
}

pub fn repair() -> i32 {
    println!("chuckline repair");
    if let Err(e) = fix_files(false) {
        eprintln!("repair failed: {e}");
        return 1;
    }
    let _ = std::fs::remove_dir_all(util::cache_dir());
    println!("  cleared cache");
    println!();
    doctor()
}

pub fn uninstall() -> i32 {
    let home = util::home();
    for (f, b, e) in [(home.join(".bashrc"), BEGIN, END), (shell::login_file(&home), LOGIN_BEGIN, LOGIN_END)] {
        if let Ok(t) = std::fs::read_to_string(&f) {
            let (s, n) = shell::strip_blocks(&t, b, e);
            if n > 0 {
                let _ = write_if_changed(&f, &s, "removed chuckline block");
            }
        }
    }
    let _ = std::fs::remove_file(shell::init_path());
    let _ = std::fs::remove_dir_all(util::cache_dir());
    println!("chuckline removed from your shell files. Config kept in {}.", util::config_dir().display());
    println!("Delete the binary with: rm {}", util::bin_path().display());
    0
}

fn login_shell() -> Option<String> {
    // getpwuid reads the account database on both macOS (Open Directory) and Linux.
    unsafe {
        let pw = libc::getpwuid(libc::geteuid());
        if pw.is_null() || (*pw).pw_shell.is_null() {
            return std::env::var("SHELL").ok();
        }
        Some(std::ffi::CStr::from_ptr((*pw).pw_shell).to_string_lossy().into_owned())
    }
}

fn brew_bash() -> Option<String> {
    ["/opt/homebrew/bin/bash", "/usr/local/bin/bash"].iter().find(|p| Path::new(p).exists()).map(|s| s.to_string())
}

fn login_shell_hint() {
    if !cfg!(target_os = "macos") {
        if let Some(sh) = login_shell().filter(|s| !s.ends_with("/bash")) {
            println!("\nYour login shell is {sh}. To use bash by default: chsh -s \"$(command -v bash)\"");
        }
        return;
    }
    if let (Some(sh), Some(bb)) = (login_shell(), brew_bash()) {
        if sh != bb {
            println!("\nYour login shell is {sh}. To make Homebrew bash the default:");
            let shells = std::fs::read_to_string("/etc/shells").unwrap_or_default();
            if !shells.lines().any(|l| l.trim() == bb) {
                println!("  echo {bb} | sudo tee -a /etc/shells");
            }
            println!("  chsh -s {bb}");
        }
    }
}

pub fn doctor() -> i32 {
    let mut r = Report { problems: 0, warnings: 0 };
    let home = util::home();
    println!("chuckline doctor  (v{})", env!("CARGO_PKG_VERSION"));

    println!("\nBinary");
    let bin = util::bin_path();
    r.ok(&format!("running {}", bin.display()));
    match std::env::var("PATH").ok().and_then(|p| {
        p.split(':').map(|d| Path::new(d).join("chuckline")).find(|c| c.exists())
    }) {
        Some(found) if found.canonicalize().ok() == Some(bin.clone()) => r.ok("on PATH"),
        Some(found) => r.warn(&format!("PATH finds a different chuckline: {}", found.display()), "remove the old copy"),
        None => r.warn("not on PATH (the prompt still works; the `chuckline` command may not)", "add ~/.local/bin to PATH"),
    }

    println!("\nShell files");
    let rc = home.join(".bashrc");
    let text = std::fs::read_to_string(&rc).unwrap_or_default();
    let (_, nblocks) = shell::strip_blocks(&text, BEGIN, END);
    match nblocks {
        0 => r.bad("~/.bashrc has no chuckline block", "chuckline repair"),
        1 => r.ok("~/.bashrc has the chuckline block"),
        n => r.bad(&format!("~/.bashrc has {n} chuckline blocks"), "chuckline repair"),
    }
    if nblocks > 0 {
        let after: String = text.rsplit(END).next().unwrap_or("").to_string();
        let tail: Vec<&str> = after.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        if tail.is_empty() {
            r.ok("block is last in ~/.bashrc");
        } else {
            r.warn(
                &format!("{} line(s) after the chuckline block (installers often append here): {}", tail.len(), tail.first().unwrap_or(&"")),
                "chuckline repair (moves the block back to the end)",
            );
        }
    }
    for (line, l) in shell::conflicting_lines(&text) {
        r.warn(&format!("~/.bashrc:{line} may fight with chuckline: {}", l.trim()), "comment it out if your prompt looks wrong");
    }
    let lf = shell::login_file(&home);
    let ltext = std::fs::read_to_string(&lf).unwrap_or_default();
    if shell::sources_bashrc(&ltext) {
        r.ok(&format!("{} loads ~/.bashrc", lf.display()));
    } else {
        r.bad(&format!("{} does not load ~/.bashrc (macOS terminals open login shells)", lf.display()), "chuckline repair");
    }
    for (line, l) in shell::conflicting_lines(&ltext) {
        r.warn(&format!("{}:{line} may fight with chuckline: {}", lf.display(), l.trim()), "");
    }
    let initp = shell::init_path();
    match std::fs::read_to_string(&initp) {
        Ok(s) if s == shell::init_script() => r.ok("init script up to date"),
        Ok(_) => r.bad("init script is outdated or points at another binary", "chuckline repair"),
        Err(_) => r.bad(&format!("missing {}", initp.display()), "chuckline repair"),
    }

    println!("\nConfig");
    match std::fs::read_to_string(util::config_file()) {
        Ok(s) => match crate::config::parse(&s) {
            Ok(c) => {
                r.ok(&format!("{} parses (theme {}, glyphs {})", util::config_file().display(), c.theme, c.glyphs));
                if !crate::theme::list().iter().any(|(n, _, _)| *n == c.theme) {
                    r.warn(&format!("theme {:?} not found, falling back to default", c.theme), "chuckline themes");
                }
            }
            Err(e) => r.bad(&format!("config error: {e}"), "fix it, or `chuckline repair` to reset (keeps a backup)"),
        },
        Err(_) => r.warn("no config file (defaults in use)", "chuckline repair"),
    }

    println!("\nEnvironment");
    let lang = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty())).unwrap_or_default();
    if lang.to_uppercase().contains("UTF-8") || lang.to_uppercase().contains("UTF8") {
        r.ok(&format!("UTF-8 locale ({lang})"));
    } else {
        r.warn(&format!("locale {lang:?} is not UTF-8: glyphs may break"), "export LANG=en_US.UTF-8 in ~/.bash_profile");
    }
    let depth = crate::color::detect_depth("auto");
    r.ok(&format!("color depth detected: {depth:?} (TERM={}, COLORTERM={})", std::env::var("TERM").unwrap_or_default(), std::env::var("COLORTERM").unwrap_or_default()));
    if let Some(sh) = login_shell() {
        let good = if cfg!(target_os = "macos") {
            sh.contains("homebrew") || sh.contains("/usr/local/bin/bash")
        } else {
            sh.ends_with("/bash")
        };
        if good {
            r.ok(&format!("login shell {sh}"));
        } else {
            r.warn(&format!("login shell is {sh}"), "see `chuckline install` output for chsh instructions");
        }
    }

    if std::env::var("CHUCKLINE_LIVE").is_ok() {
        println!("\nThis shell");
        let bv = std::env::var("CHUCKLINE_LIVE_BASH").unwrap_or_default();
        if bv.starts_with('3') || bv.starts_with("4.0") || bv.starts_with("4.1") || bv.starts_with("4.2") || bv.starts_with("4.3") {
            r.warn(&format!("bash {bv}: no command timing (needs bash ≥ 5)"), "use Homebrew bash: brew install bash");
        } else {
            r.ok(&format!("bash {bv}"));
        }
        let pc = std::env::var("CHUCKLINE_LIVE_PC").unwrap_or_default();
        if pc.contains("__chuckline_capture") && pc.contains("__chuckline_precmd") {
            r.ok("PROMPT_COMMAND hooks installed");
        } else {
            r.bad("PROMPT_COMMAND lost the chuckline hooks (something overwrote it after us)", "chuckline repair");
        }
        if std::env::var("CHUCKLINE_LIVE_PROMPTVARS").as_deref() == Ok("off") {
            r.bad("shopt promptvars is off", "shopt -s promptvars");
        }
    } else {
        println!("\n(run `chuckline doctor` from an interactive shell to also check the live prompt hooks)");
    }

    println!("\nSpeed");
    let t = Instant::now();
    let n = 20;
    for _ in 0..n {
        let _ = std::process::Command::new(&bin).args(["prompt", "--columns", "120"]).output();
    }
    let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let msg = format!("prompt renders in {per:.1} ms here (incl. process start; budget for slow parts: {} ms)", crate::config::load().0.timeout_ms);
    if per < 50.0 { r.ok(&msg) } else { r.warn(&msg, "run `chuckline bench` in the slow directory") }

    println!("\nGlyph test (powerline / round fonts need a patched or Nerd Font):");
    println!("  powerline: \u{e0b0} \u{e0b1} \u{e0a0}   round: \u{e0b4} \u{e0b5}   symbols: ✘ ✔ ↑ ↓ ● ✚ ⚑ ❯");
    println!("  If the first group shows boxes, use `chuckline config set glyphs flat`.");

    println!();
    if r.problems == 0 && r.warnings == 0 {
        println!("All good.");
    } else {
        println!("{} problem(s), {} warning(s).{}", r.problems, r.warnings, if r.problems > 0 { " Run `chuckline repair`." } else { "" });
    }
    if r.problems > 0 { 1 } else { 0 }
}
