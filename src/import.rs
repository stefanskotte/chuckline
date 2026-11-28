//! Import colors (and optionally layout) from other prompt themes.
//!
//! Supported:
//!   omp:<name>  oh-my-posh theme from the official repo (JSON)
//!   psh:<name>  powerline-shell theme from the official repo (Python)
//!   <url>       any http(s) URL of either format (fetched with curl)
//!   <path>      a local .omp.json / .omp.toml / powerline-shell .py file
//!
//! Only colors, segment order and the separator style carry over. Template logic
//! (Go templates, Python code) is not portable, by design.
use crate::config::{ColorPair, ColorVal, CustomSeg};
use crate::theme::ThemeFile;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub struct Imported {
    pub theme: ThemeFile,
    pub segments: Vec<String>,
    pub custom: Vec<CustomSeg>,
    pub notes: Vec<String>,
}

pub fn fetch(src: &str) -> Result<(String, String), String> {
    let (url, name) = if let Some(n) = src.strip_prefix("omp:") {
        (format!("https://raw.githubusercontent.com/JanDeDobbeleer/oh-my-posh/main/themes/{n}.omp.json"), n.to_string())
    } else if let Some(n) = src.strip_prefix("psh:") {
        (format!("https://raw.githubusercontent.com/b-ryan/powerline-shell/master/powerline_shell/themes/{n}.py"), n.to_string())
    } else if src.starts_with("http://") || src.starts_with("https://") {
        let n = src.rsplit('/').next().unwrap_or("imported").split('.').next().unwrap_or("imported").to_string();
        (src.to_string(), n)
    } else {
        let p = std::path::Path::new(src);
        let text = std::fs::read_to_string(p).map_err(|e| format!("{src}: {e}"))?;
        let n = p.file_name().map(|f| f.to_string_lossy().split('.').next().unwrap_or("imported").to_string()).unwrap_or_default();
        return Ok((text, n));
    };
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "20", &url])
        .output()
        .map_err(|e| format!("could not run curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("download failed: {url} ({})", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok((String::from_utf8_lossy(&out.stdout).into_owned(), name))
}

pub fn parse(text: &str, name: &str) -> Result<Imported, String> {
    let t = text.trim_start();
    if t.starts_with('{') {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
        return Ok(from_omp(&v, name));
    }
    if text.contains("_BG") && text.contains("class ") {
        return Ok(from_psh(text, name));
    }
    if let Ok(v) = toml::from_str::<Value>(text) {
        if v.get("blocks").is_some() {
            return Ok(from_omp(&v, name));
        }
    }
    Err("unrecognized theme format (expected oh-my-posh JSON/TOML or powerline-shell .py). \
         YAML oh-my-posh themes: convert with `oh-my-posh config export --format json` first."
        .into())
}

fn set(roles: &mut BTreeMap<String, ColorPair>, role: &str, fg: Option<String>, bg: Option<String>) {
    if fg.is_none() && bg.is_none() {
        return;
    }
    let e = roles.entry(role.to_string()).or_default();
    if let Some(f) = fg {
        e.fg = Some(ColorVal::Str(f));
    }
    if let Some(b) = bg {
        e.bg = Some(ColorVal::Str(b));
    }
}

fn omp_color(v: Option<&Value>, palette: &HashMap<String, String>) -> Option<String> {
    let s = v?.as_str()?.trim();
    let s = match s.strip_prefix("p:") {
        Some(k) => palette.get(k)?.as_str(),
        None => s,
    };
    crate::color::Color::parse(s).filter(|c| *c != crate::color::Color::Default).map(|c| c.describe())
}

fn template_color(seg: &Value, key: &str, needle: &[&str], palette: &HashMap<String, String>) -> Option<String> {
    let arr = seg.get(key)?.as_array()?;
    for t in arr {
        let s = t.as_str()?;
        if needle.iter().any(|n| s.contains(n)) {
            // the color is what's between "}}" and "{{ end"
            let c = s.split("}}").nth(1)?.split("{{").next()?.trim();
            let v = Value::String(c.to_string());
            if let Some(c) = omp_color(Some(&v), palette) {
                return Some(c);
            }
        }
    }
    None
}

fn from_omp(v: &Value, name: &str) -> Imported {
    let mut palette = HashMap::new();
    if let Some(p) = v.get("palette").and_then(|p| p.as_object()) {
        for (k, val) in p {
            if let Some(s) = val.as_str() {
                palette.insert(k.clone(), s.to_string());
            }
        }
    }
    let mut roles = BTreeMap::new();
    let mut segments: Vec<String> = Vec::new();
    let mut custom = Vec::new();
    let mut notes = Vec::new();
    let mut glyphs = None;
    let add_seg = |s: &str, segs: &mut Vec<String>| {
        if !segs.iter().any(|x| x == s) {
            segs.push(s.to_string());
        }
    };
    let blocks = v.get("blocks").and_then(|b| b.as_array()).cloned().unwrap_or_default();
    for b in &blocks {
        let right = b.get("alignment").and_then(|a| a.as_str()) == Some("right") || b.get("type").and_then(|t| t.as_str()) == Some("rprompt");
        for seg in b.get("segments").and_then(|s| s.as_array()).cloned().unwrap_or_default() {
            let ty = seg.get("type").and_then(|t| t.as_str()).unwrap_or("");
            let fg = omp_color(seg.get("foreground"), &palette);
            let bg = omp_color(seg.get("background"), &palette);
            if glyphs.is_none() {
                let sym = seg.get("powerline_symbol").or(seg.get("trailing_diamond")).and_then(|s| s.as_str()).unwrap_or("");
                glyphs = match sym {
                    "\u{e0b0}" => Some("powerline"),
                    "\u{e0b4}" => Some("round"),
                    "\u{e0bc}" => Some("slant"),
                    _ => None,
                };
            }
            let mut mapped = true;
            match ty {
                "root" => set(&mut roles, "user_root", fg, bg),
                "session" => {
                    set(&mut roles, "user", fg.clone(), bg.clone());
                    set(&mut roles, "host", fg.clone(), bg.clone());
                    set(&mut roles, "ssh", fg, bg);
                    add_seg("user", &mut segments);
                    add_seg("host", &mut segments);
                }
                "path" => {
                    set(&mut roles, "cwd", fg.clone(), bg.clone());
                    set(&mut roles, "cwd_home", fg, bg);
                    add_seg("cwd", &mut segments);
                    add_seg("readonly", &mut segments);
                }
                "git" => {
                    set(&mut roles, "git_clean", fg.clone(), bg.clone());
                    let dirty_bg = template_color(&seg, "background_templates", &["Changed", "Working", "Staging"], &palette);
                    let dirty_fg = template_color(&seg, "foreground_templates", &["Changed", "Working", "Staging"], &palette);
                    set(&mut roles, "git_dirty", dirty_fg.or(fg.clone()), dirty_bg.or(bg.clone()));
                    let ab = template_color(&seg, "background_templates", &["Ahead", "Behind"], &palette);
                    if let Some(c) = ab {
                        notes.push(format!("ahead/behind color {c} has no chuckline role; ignored"));
                    }
                    add_seg("git", &mut segments);
                }
                "python" => {
                    set(&mut roles, "venv", fg, bg);
                    add_seg("venv", &mut segments);
                }
                "aws" => {
                    set(&mut roles, "aws", fg, bg);
                    add_seg("aws", &mut segments);
                }
                "kubectl" => {
                    set(&mut roles, "kube", fg, bg);
                    add_seg("kube", &mut segments);
                }
                "executiontime" => {
                    set(&mut roles, "duration", fg, bg);
                    add_seg("duration", &mut segments);
                }
                "time" => {
                    set(&mut roles, "time", fg, bg);
                    add_seg("time", &mut segments);
                }
                "status" | "exit" => {
                    let err_bg = template_color(&seg, "background_templates", &[".Code", ".Error"], &palette);
                    let err_fg = template_color(&seg, "foreground_templates", &[".Code", ".Error"], &palette);
                    set(&mut roles, "status_ok", fg.clone(), bg.clone());
                    set(&mut roles, "status_err", err_fg.or(fg), err_bg.or(bg));
                    add_seg("status", &mut segments);
                }
                "node" | "go" | "ruby" | "rust" | "java" | "php" | "dotnet" => {
                    let (cmd, files): (&str, &[&str]) = match ty {
                        "node" => ("node --version", &["package.json", ".nvmrc"]),
                        "go" => ("go env GOVERSION", &["go.mod"]),
                        "ruby" => ("ruby -e 'print RUBY_VERSION'", &["Gemfile", ".ruby-version"]),
                        "rust" => ("rustc --version | cut -d' ' -f2", &["Cargo.toml"]),
                        "java" => ("java -version 2>&1 | head -1 | cut -d'\"' -f2", &["pom.xml", "build.gradle"]),
                        "php" => ("php -r 'echo PHP_VERSION;'", &["composer.json"]),
                        _ => ("dotnet --version", &["global.json"]),
                    };
                    custom.push(CustomSeg {
                        name: ty.to_string(),
                        command: cmd.to_string(),
                        when_file: files.iter().map(|s| s.to_string()).collect(),
                        ttl_secs: 300,
                        fg: fg.map(ColorVal::Str),
                        bg: bg.map(ColorVal::Str),
                        ..Default::default()
                    });
                    add_seg(&format!("custom:{ty}"), &mut segments);
                }
                _ => mapped = false,
            }
            if !mapped && !ty.is_empty() {
                notes.push(format!("oh-my-posh segment type {ty:?} has no chuckline equivalent; skipped"));
            }
            if right && mapped {
                notes.push(format!("{ty:?} was right-aligned in oh-my-posh; bash has no right prompt, placed on the left"));
            }
        }
    }
    if segments.contains(&"user".to_string()) && !segments.contains(&"status".to_string()) {
        segments.push("status".into());
    }
    Imported {
        theme: ThemeFile {
            name: name.to_string(),
            description: format!("imported from oh-my-posh theme {name}"),
            glyphs: glyphs.map(String::from),
            roles,
        },
        segments,
        custom,
        notes,
    }
}

fn from_psh(text: &str, name: &str) -> Imported {
    let mut vals: HashMap<String, i64> = HashMap::new();
    for line in text.lines() {
        let l = line.trim();
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim().split('#').next().unwrap_or("").trim());
        if !k.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()) {
            continue;
        }
        if let Ok(n) = v.parse::<i64>() {
            vals.insert(k.to_string(), n);
        } else if let Some(n) = vals.get(v).copied() {
            vals.insert(k.to_string(), n);
        }
    }
    let c = |k: &str| vals.get(k).filter(|n| (0..=255).contains(*n)).map(|n| n.to_string());
    let mut roles = BTreeMap::new();
    set(&mut roles, "user", c("USERNAME_FG"), c("USERNAME_BG"));
    set(&mut roles, "user_root", c("USERNAME_FG"), c("USERNAME_ROOT_BG"));
    set(&mut roles, "host", c("HOSTNAME_FG"), c("HOSTNAME_BG"));
    set(&mut roles, "ssh", c("SSH_FG"), c("SSH_BG"));
    set(&mut roles, "cwd", c("CWD_FG").or(c("PATH_FG")), c("PATH_BG"));
    set(&mut roles, "cwd_home", c("HOME_FG").or(c("CWD_FG")), c("HOME_BG").or(c("PATH_BG")));
    set(&mut roles, "readonly", c("READONLY_FG"), c("READONLY_BG"));
    set(&mut roles, "git_clean", c("REPO_CLEAN_FG"), c("REPO_CLEAN_BG"));
    set(&mut roles, "git_dirty", c("REPO_DIRTY_FG"), c("REPO_DIRTY_BG"));
    set(&mut roles, "git_conflict", c("GIT_CONFLICTED_FG"), c("GIT_CONFLICTED_BG"));
    set(&mut roles, "jobs", c("JOBS_FG"), c("JOBS_BG"));
    set(&mut roles, "status_ok", c("CMD_PASSED_FG"), c("CMD_PASSED_BG"));
    set(&mut roles, "status_err", c("CMD_FAILED_FG"), c("CMD_FAILED_BG"));
    set(&mut roles, "venv", c("VIRTUAL_ENV_FG"), c("VIRTUAL_ENV_BG"));
    set(&mut roles, "aws", c("AWS_PROFILE_FG"), c("AWS_PROFILE_BG"));
    set(&mut roles, "time", c("TIME_FG"), c("TIME_BG"));
    Imported {
        theme: ThemeFile {
            name: name.to_string(),
            description: format!("imported from powerline-shell theme {name}"),
            glyphs: None,
            roles,
        },
        segments: vec![],
        custom: vec![],
        notes: vec!["powerline-shell themes use the 16/256 palette, so colors follow your terminal's ANSI colors".into()],
    }
}
