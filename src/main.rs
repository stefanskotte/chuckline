mod cache;
mod color;
mod config;
mod ctx;
mod doctor;
mod git;
mod glyphs;
mod import;
mod render;
mod segments;
mod shell;
mod slow;
mod theme;
mod tui;
mod update;
mod util;

use std::io::Write;
use std::time::{Duration, Instant};

const AGENT_GUIDE: &str = include_str!("../docs/AGENT_GUIDE.md");
const SKILL: &str = include_str!("../docs/SKILL.md");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    let code = match cmd {
        "prompt" => prompt(rest),
        "__refresh" => slow::refresh_main(rest),
        "init" => {
            print!("{}", shell::init_script());
            0
        }
        "install" => doctor::install(),
        "update" | "upgrade" => update::cmd_update(rest),
        "__update-check" => update::background_check(),
        "__post-update" => shell::write_init().map(|_| 0).unwrap_or(1),
        "repair" => doctor::repair(),
        "doctor" => doctor::doctor(),
        "uninstall" => doctor::uninstall(),
        "configure" | "tui" | "setup" => tui::run(),
        "config" => cmd_config(rest),
        "segments" => cmd_segments(rest),
        "segment" => cmd_segment(rest),
        "themes" => cmd_themes(rest),
        "theme" => cmd_theme(rest),
        "roles" => cmd_roles(rest),
        "color" => cmd_color(rest),
        "custom" => cmd_custom(rest),
        "preview" => cmd_preview(rest),
        "bench" => cmd_bench(rest),
        "agent-guide" => {
            print!("{AGENT_GUIDE}");
            0
        }
        "install-skill" => install_skill(),
        "version" | "--version" | "-V" => {
            println!("chuckline {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "help" | "--help" | "-h" => {
            help();
            0
        }
        other => {
            eprintln!("unknown command {other:?}. Try `chuckline help`.");
            2
        }
    };
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

fn help() {
    println!(
        "chuckline {} — fast powerline-style prompt for bash

Setup
  install               write config, init script, ~/.bashrc + login-file hooks
  configure             full-screen configurator with live preview
  doctor                diagnose shell files, hooks, config, fonts, speed
  repair                fix everything doctor can fix (backs up files first)
  update [--check]      update to the latest release (--from-source builds from git)
  uninstall             remove the shell hooks (keeps config)

Config (all changes are validated; bad values are refused)
  config path|show [--json]|get <key>|set <key> <value>|unset <key>|edit|reset
  segments [--json]     list segments, enabled ones in order
  segment add <name> [--before X|--after X] | remove <name> | move <name> <index>
  themes [--json]       list themes      theme set <name>
  theme import <omp:name|psh:name|url|file> [--name N] [--layout] [--no-apply]
  roles [--json]        list color roles    color <role> <fg> [bg]
  custom add <name> --command CMD [--when-file F]... [--when-env V]... [--ttl S] [--fg C] [--bg C]
  custom remove <name>  custom list

Inspect
  preview [--status N] [--jobs N] [--duration MS] [--width N] [--theme T] [--glyphs G]
  bench [--n N]         time the prompt in this directory
  agent-guide           instructions for AI agents (Claude etc.)
  install-skill         install a Claude Code skill for chuckline",
        env!("CARGO_PKG_VERSION")
    );
}

// ---------------- prompt (hot path) ----------------

fn prompt(args: &[String]) -> i32 {
    std::panic::set_hook(Box::new(|_| {}));
    let res = std::panic::catch_unwind(|| render_prompt(args));
    match res {
        Ok(s) => {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(s.as_bytes());
            0
        }
        Err(_) => 1, // empty output → the shell falls back to the original PS1
    }
}

fn render_prompt(args: &[String]) -> String {
    let start = Instant::now();
    let ctx = ctx::Ctx::from_args(args);
    let (cfg, err) = config::load();
    let deadline = start + Duration::from_millis(cfg.timeout_ms.max(1));
    let pending = segments::start(&cfg, &ctx);
    let g = glyphs::get(&cfg.glyphs);
    let th = theme::load(&cfg.theme);
    let depth = color::detect_depth(&cfg.color_depth);
    let ready = segments::finish(pending, deadline);
    let warn = if ctx.unhooked {
        Some("⚠ hook lost: run chuckline repair".to_string())
    } else if err.is_some() {
        Some("⚠ config error: run chuckline doctor".to_string())
    } else {
        update::prompt_hook(&cfg.update)
    };
    let chunks = render::compose(&cfg, &ctx, &g, &th, &ready, &render::Extra { warn });
    render::to_ansi(&chunks, depth, true)
}

// ---------------- helpers ----------------

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn flags<'a>(args: &'a [String], name: &str) -> Vec<&'a str> {
    args.windows(2).filter(|w| w[0] == name).map(|w| w[1].as_str()).collect()
}

fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn edit_doc(f: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<(), String>) -> i32 {
    let mut doc = match config::load_doc() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if let Err(e) = f(&mut doc) {
        eprintln!("error: {e}");
        return 1;
    }
    match config::save_doc(&doc) {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("refused (config unchanged): {e}");
            1
        }
    }
}

fn load_cfg() -> Result<config::Config, i32> {
    match std::fs::read_to_string(util::config_file()) {
        Ok(s) => config::parse(&s).map_err(|e| {
            eprintln!("config error: {e}");
            1
        }),
        Err(_) => Ok(config::Config::default()),
    }
}

fn print_value(v: &toml::Value) {
    match v {
        toml::Value::String(s) => println!("{s}"),
        toml::Value::Table(_) => print!("{}", toml::to_string_pretty(v).unwrap_or_default()),
        other => println!("{other}"),
    }
}

// ---------------- config ----------------

fn cmd_config(a: &[String]) -> i32 {
    match a.first().map(String::as_str).unwrap_or("show") {
        "path" => {
            println!("{}", util::config_file().display());
            0
        }
        "show" => {
            let Ok(cfg) = load_cfg() else { return 1 };
            if has(a, "--json") {
                println!("{}", serde_json::to_string_pretty(&cfg).unwrap_or_default());
            } else {
                print!("{}", toml::to_string_pretty(&cfg).unwrap_or_default());
            }
            0
        }
        "get" => {
            let Ok(cfg) = load_cfg() else { return 1 };
            match a.get(1).and_then(|k| config::effective(&cfg, k)) {
                Some(v) => {
                    if has(a, "--json") {
                        println!("{}", serde_json::to_string(&v).unwrap_or_default());
                    } else {
                        print_value(&v);
                    }
                    0
                }
                None => {
                    eprintln!("no such key; see `chuckline config show`");
                    1
                }
            }
        }
        "set" => {
            let (Some(k), Some(v)) = (a.get(1), a.get(2)) else {
                eprintln!("usage: chuckline config set <key> <value>");
                return 2;
            };
            // Coerce to the type the key already has, so `set prompt_char 1` stays a string.
            let cfg = load_cfg().unwrap_or_default();
            let val = match config::effective(&cfg, k) {
                Some(toml::Value::String(_)) => toml_edit::Value::from(v.as_str()),
                _ => config::parse_value(v),
            };
            let r = edit_doc(|d| config::doc_set(d, k, val));
            if r == 0 {
                println!("{k} = {v}");
            }
            r
        }
        "unset" => {
            let Some(k) = a.get(1) else { return 2 };
            edit_doc(|d| {
                config::doc_unset(d, k);
                Ok(())
            })
        }
        "edit" => {
            let ed = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR")).unwrap_or_else(|_| "vi".into());
            let p = util::config_file();
            if !p.exists() {
                let _ = util::atomic_write(&p, config::template().as_bytes());
            }
            let st = std::process::Command::new("/bin/sh").arg("-c").arg(format!("{ed} \"$0\"")).arg(&p).status();
            match std::fs::read_to_string(&p).map(|s| config::parse(&s)) {
                Ok(Err(e)) => {
                    eprintln!("warning: config now has an error: {e}");
                    1
                }
                _ => st.map(|s| s.code().unwrap_or(0)).unwrap_or(1),
            }
        }
        "reset" => {
            let p = util::config_file();
            if p.exists() {
                let b = p.with_extension(format!("toml.{}", util::timestamp()));
                let _ = std::fs::copy(&p, &b);
                println!("old config saved to {}", b.display());
            }
            let _ = util::atomic_write(&p, config::template().as_bytes());
            0
        }
        other => {
            eprintln!("unknown config command {other:?}");
            2
        }
    }
}

fn cmd_segments(a: &[String]) -> i32 {
    let Ok(cfg) = load_cfg() else { return 1 };
    let mut all: Vec<(String, String, Option<usize>)> = vec![];
    for (n, d) in segments::KNOWN {
        all.push((n.to_string(), d.to_string(), cfg.segments.iter().position(|s| s == n)));
    }
    for c in &cfg.custom {
        let n = format!("custom:{}", c.name);
        let pos = cfg.segments.iter().position(|s| *s == n);
        all.push((n, format!("custom command: {}", c.command), pos));
    }
    all.sort_by_key(|x| x.2.unwrap_or(usize::MAX));
    if has(a, "--json") {
        let v: Vec<_> = all
            .iter()
            .map(|(n, d, p)| serde_json::json!({"name": n, "description": d, "enabled": p.is_some(), "position": p}))
            .collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    } else {
        for (n, d, p) in all {
            println!("{} {:<16} {}", if p.is_some() { "[x]" } else { "[ ]" }, n, d);
        }
    }
    0
}

fn cmd_segment(a: &[String]) -> i32 {
    let (Some(op), Some(name)) = (a.first().map(String::as_str), a.get(1).cloned()) else {
        eprintln!("usage: chuckline segment add|remove|move <name> ...");
        return 2;
    };
    let Ok(cfg) = load_cfg() else { return 1 };
    let mut segs = cfg.segments.clone();
    match op {
        "add" => {
            segs.retain(|s| *s != name);
            let pos = if let Some(b) = flag(a, "--before") {
                segs.iter().position(|s| s == b).unwrap_or(segs.len())
            } else if let Some(af) = flag(a, "--after") {
                segs.iter().position(|s| s == af).map(|i| i + 1).unwrap_or(segs.len())
            } else {
                segs.len()
            };
            segs.insert(pos, name);
        }
        "remove" => segs.retain(|s| *s != name),
        "move" => {
            let Some(i) = a.get(2).and_then(|x| x.parse::<usize>().ok()) else {
                eprintln!("usage: chuckline segment move <name> <index>");
                return 2;
            };
            segs.retain(|s| *s != name);
            segs.insert(i.min(segs.len()), name);
        }
        _ => {
            eprintln!("unknown op {op:?}");
            return 2;
        }
    }
    let r = edit_doc(|d| config::doc_set_segments(d, &segs));
    if r == 0 {
        println!("segments = {segs:?}");
    }
    r
}

fn cmd_themes(a: &[String]) -> i32 {
    let cur = load_cfg().map(|c| c.theme).unwrap_or_default();
    let l = theme::list();
    if has(a, "--json") {
        let v: Vec<_> = l.iter().map(|(n, d, b)| serde_json::json!({"name": n, "description": d, "builtin": b, "active": *n == cur})).collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    let cfg = load_cfg().unwrap_or_default();
    for (n, d, b) in l {
        let mut c = cfg.clone();
        c.theme = n.clone();
        let sample = sample_line(&c, 0, 0, 0, 0);
        println!("{} {:<14} {}  {}{}", if n == cur { "*" } else { " " }, n, sample, d, if b { "" } else { " (user)" });
    }
    0
}

fn cmd_theme(a: &[String]) -> i32 {
    match a.first().map(String::as_str) {
        Some("set") => {
            let Some(n) = a.get(1) else { return 2 };
            if !theme::list().iter().any(|(x, _, _)| x == n) {
                eprintln!("no theme {n:?}; see `chuckline themes`");
                return 1;
            }
            edit_doc(|d| config::doc_set(d, "theme", toml_edit::Value::from(n.as_str())))
        }
        Some("import") => {
            let Some(src) = a.get(1) else {
                eprintln!("usage: chuckline theme import <omp:name|psh:name|url|file> [--name N] [--layout] [--no-apply]");
                return 2;
            };
            let (text, base) = match import::fetch(src) {
                Ok(x) => x,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let name = flag(a, "--name").map(String::from).unwrap_or(base);
            let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
            let mut imp = match import::parse(&text, &name) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            imp.theme.name = name.clone();
            let path = theme::user_theme_dir().join(format!("{name}.toml"));
            let body = toml::to_string_pretty(&imp.theme).unwrap_or_default();
            if let Err(e) = util::atomic_write(&path, format!("# imported from {src}\n{body}").as_bytes()) {
                eprintln!("{e}");
                return 1;
            }
            println!("saved theme {name:?} → {}", path.display());
            for n in &imp.notes {
                println!("  note: {n}");
            }
            if has(a, "--no-apply") {
                return 0;
            }
            let layout = has(a, "--layout");
            let r = edit_doc(|d| {
                config::doc_set(d, "theme", toml_edit::Value::from(name.as_str()))?;
                if let Some(g) = &imp.theme.glyphs {
                    config::doc_set(d, "glyphs", toml_edit::Value::from(g.as_str()))?;
                }
                if layout && !imp.segments.is_empty() {
                    let cfg = config::parse(&d.to_string()).unwrap_or_default();
                    let mut custom = cfg.custom.clone();
                    for c in &imp.custom {
                        if !custom.iter().any(|x| x.name == c.name) {
                            custom.push(c.clone());
                        }
                    }
                    config::doc_set_custom(d, &custom)?;
                    config::doc_set_segments(d, &imp.segments)?;
                }
                Ok(())
            });
            if r == 0 {
                println!("active theme: {name}{}", if layout { " (with its segment layout)" } else { "" });
                if !layout && !imp.segments.is_empty() {
                    println!("  its layout would be {:?} — re-run with --layout to use it", imp.segments);
                }
                if let Some(g) = &imp.theme.glyphs {
                    if glyphs::get(g).needs_patched_font {
                        println!("  glyphs set to {g:?} (needs a Nerd Font). If you see boxes: chuckline config set glyphs flat");
                    }
                }
            }
            r
        }
        _ => {
            eprintln!("usage: chuckline theme set <name> | theme import <src>");
            2
        }
    }
}

fn cmd_roles(a: &[String]) -> i32 {
    let cfg = load_cfg().unwrap_or_default();
    let th = theme::load(&cfg.theme);
    let mut v = vec![];
    for (r, d) in theme::ROLES {
        let (fg, bg, _) = theme::resolve(&th, &cfg, r);
        v.push((r.to_string(), d.to_string(), fg, bg));
    }
    if has(a, "--json") {
        let j: Vec<_> = v.iter().map(|(r, d, f, b)| serde_json::json!({"role": r, "description": d, "fg": f.describe(), "bg": b.describe()})).collect();
        println!("{}", serde_json::to_string_pretty(&j).unwrap_or_default());
    } else {
        let depth = color::detect_depth(&cfg.color_depth);
        for (r, d, f, b) in v {
            println!("{} {:<12} \x1b[0m {:<14} fg={:<9} bg={:<9} {}", color::sgr(f, b, false, depth), r, "", f.describe(), b.describe(), d);
        }
    }
    0
}

fn cmd_color(a: &[String]) -> i32 {
    let (Some(role), Some(fg)) = (a.first(), a.get(1)) else {
        eprintln!("usage: chuckline color <role> <fg|-> [bg]   (`-` keeps the theme color, `reset` removes the override)");
        return 2;
    };
    edit_doc(|d| {
        if fg == "reset" {
            config::doc_unset(d, &format!("colors.{role}"));
            return Ok(());
        }
        for (k, v) in [("fg", Some(fg)), ("bg", a.get(2))] {
            let Some(v) = v else { continue };
            if v == "-" {
                continue;
            }
            if color::Color::parse(v).is_none() {
                return Err(format!("not a color: {v:?} (name, 0-255 or #rrggbb)"));
            }
            config::doc_set(d, &format!("colors.{role}.{k}"), config::parse_value(v))?;
        }
        Ok(())
    })
}

fn cmd_custom(a: &[String]) -> i32 {
    let Ok(cfg) = load_cfg() else { return 1 };
    match a.first().map(String::as_str) {
        Some("list") | None => {
            for c in &cfg.custom {
                println!("{}: {}  (when_file {:?}, ttl {}s)", c.name, c.command, c.when_file, c.ttl_secs);
            }
            0
        }
        Some("add") => {
            let (Some(name), Some(command)) = (a.get(1), flag(a, "--command")) else {
                eprintln!("usage: chuckline custom add <name> --command CMD [--when-file F] [--when-env V] [--ttl S] [--fg C] [--bg C] [--timeout MS]");
                return 2;
            };
            let mut custom = cfg.custom.clone();
            custom.retain(|c| c.name != *name);
            custom.push(config::CustomSeg {
                name: name.clone(),
                command: command.to_string(),
                when_file: flags(a, "--when-file").into_iter().map(String::from).collect(),
                when_env: flags(a, "--when-env").into_iter().map(String::from).collect(),
                ttl_secs: flag(a, "--ttl").and_then(|t| t.parse().ok()).unwrap_or(0),
                timeout_ms: flag(a, "--timeout").and_then(|t| t.parse().ok()),
                fg: flag(a, "--fg").map(|c| config::ColorVal::Str(c.into())),
                bg: flag(a, "--bg").map(|c| config::ColorVal::Str(c.into())),
            });
            let seg = format!("custom:{name}");
            let mut segs = cfg.segments.clone();
            if !segs.contains(&seg) {
                let pos = segs.iter().position(|s| s == "status").unwrap_or(segs.len());
                segs.insert(pos, seg.clone());
            }
            let r = edit_doc(|d| {
                config::doc_set_custom(d, &custom)?;
                config::doc_set_segments(d, &segs)
            });
            if r == 0 {
                println!("added {seg}; segments = {segs:?}");
            }
            r
        }
        Some("remove") => {
            let Some(name) = a.get(1) else { return 2 };
            let custom: Vec<_> = cfg.custom.iter().filter(|c| c.name != *name).cloned().collect();
            let segs: Vec<String> = cfg.segments.iter().filter(|s| **s != format!("custom:{name}")).cloned().collect();
            edit_doc(|d| {
                config::doc_set_segments(d, &segs)?;
                config::doc_set_custom(d, &custom)
            })
        }
        Some(o) => {
            eprintln!("unknown custom command {o:?}");
            2
        }
    }
}

fn sample_line(cfg: &config::Config, status: i32, jobs: u32, dur: u64, width: usize) -> String {
    let mut ctx = ctx::Ctx::from_env();
    ctx.status = status;
    ctx.jobs = jobs;
    ctx.duration_ms = dur;
    ctx.columns = width;
    let g = glyphs::get(&cfg.glyphs);
    let th = theme::load(&cfg.theme);
    let ready = segments::finish(segments::start(cfg, &ctx), Instant::now() + Duration::from_millis(cfg.timeout_ms.max(200)));
    let chunks = render::compose(cfg, &ctx, &g, &th, &ready, &render::Extra { warn: None });
    render::to_ansi(&chunks, color::detect_depth(&cfg.color_depth), false)
}

fn cmd_preview(a: &[String]) -> i32 {
    let Ok(mut cfg) = load_cfg() else { return 1 };
    if let Some(t) = flag(a, "--theme") {
        cfg.theme = t.into();
    }
    if let Some(g) = flag(a, "--glyphs") {
        cfg.glyphs = g.into();
    }
    let n = |k: &str| flag(a, k).and_then(|v| v.parse::<u64>().ok());
    let out = sample_line(
        &cfg,
        n("--status").unwrap_or(0) as i32,
        n("--jobs").unwrap_or(0) as u32,
        n("--duration").unwrap_or(0),
        n("--width").unwrap_or(0) as usize,
    );
    if has(a, "--raw") {
        println!("{out:?}");
    } else {
        println!("{out}");
    }
    0
}

fn cmd_bench(a: &[String]) -> i32 {
    let n: usize = flag(a, "--n").and_then(|v| v.parse().ok()).unwrap_or(50);
    let bin = util::bin_path();
    let run = |n: usize| {
        let mut v: Vec<f64> = (0..n)
            .map(|_| {
                let t = Instant::now();
                let _ = std::process::Command::new(&bin).args(["prompt", "--columns", "120"]).output();
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v
    };
    let v = run(n);
    let p = |q: f64| v[((v.len() as f64 - 1.0) * q) as usize];
    println!("chuckline prompt in {} — {n} runs (full process spawn, like bash does):", std::env::var("PWD").unwrap_or_default());
    println!("  median {:.2} ms   p90 {:.2} ms   max {:.2} ms", p(0.5), p(0.9), p(1.0));
    let cfg = config::load().0;
    let ctx = ctx::Ctx::from_env();
    if let Some(repo) = git::find_repo(&ctx.cwd) {
        let pid = std::sync::atomic::AtomicI32::new(0);
        let t = Instant::now();
        let _ = git::compute_status(&repo.root.to_string_lossy(), &cfg.git, &pid);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        println!("  git status alone: {ms:.1} ms (budget {} ms{})", cfg.timeout_ms, if ms as u64 > cfg.timeout_ms { " — exceeds budget: served from cache, refreshed in background" } else { "" });
    }
    0
}

fn install_skill() -> i32 {
    let dir = util::home().join(".claude/skills/chuckline");
    match util::atomic_write(&dir.join("SKILL.md"), SKILL.as_bytes()) {
        Ok(()) => {
            println!("installed {}", dir.join("SKILL.md").display());
            println!("Claude Code will now know how to configure your prompt: try \"make my prompt two-line with the nord theme\".");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
