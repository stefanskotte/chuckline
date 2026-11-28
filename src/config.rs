use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColorVal {
    Int(u8),
    Str(String),
}

impl ColorVal {
    pub fn to_color(&self) -> Option<crate::color::Color> {
        match self {
            ColorVal::Int(i) => Some(crate::color::Color::Idx(*i)),
            ColorVal::Str(s) => crate::color::Color::parse(s),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ColorPair {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fg: Option<ColorVal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<ColorVal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Built-in theme name or a file in ~/.config/chuckline/themes/<name>.toml
    pub theme: String,
    /// powerline | round | slant | flat | ascii
    pub glyphs: String,
    /// auto | truecolor | 256 | 16
    pub color_depth: String,
    /// Ordered list of segments. Custom segments are "custom:<name>".
    pub segments: Vec<String>,
    /// Put the input on its own line below the segments.
    pub newline: bool,
    /// Character after the segments ("" = none; newline mode defaults to ❯).
    pub prompt_char: String,
    pub prompt_char_root: String,
    /// Hard budget for slow segments (git status, custom commands), in ms.
    pub timeout_ms: u64,
    /// Max share of the terminal width the prompt may use before shrinking.
    pub max_width_pct: u8,
    pub bold: bool,
    pub cwd: CwdCfg,
    pub user: ShowCfg,
    pub host: HostCfg,
    pub git: GitCfg,
    pub status: StatusCfg,
    pub duration: DurationCfg,
    pub time: TimeCfg,
    pub venv: VenvCfg,
    /// Per-segment icon/prefix overrides, e.g. icons.git = "git:".
    pub icons: BTreeMap<String, String>,
    /// Per-role color overrides on top of the theme.
    pub colors: BTreeMap<String, ColorPair>,
    pub custom: Vec<CustomSeg>,
    pub update: UpdateCfg,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateCfg {
    /// Check GitHub for a new release once a day (in the background, never blocking).
    pub check: bool,
    /// Install new releases automatically instead of just showing a notice.
    pub auto_install: bool,
}

impl Default for UpdateCfg {
    fn default() -> Self {
        UpdateCfg { check: true, auto_install: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CwdCfg {
    pub max_depth: usize,
    /// full | fish | basename
    pub style: String,
    pub home_symbol: String,
    /// Use the thin powerline separator between directories.
    pub thin_separators: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShowCfg {
    /// auto (root / ssh / not default_user) | always | never
    pub show: String,
    pub default_user: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HostCfg {
    /// auto (only over ssh) | always | never
    pub show: String,
    pub short: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GitCfg {
    /// Run `git status` for dirty/ahead/behind info (branch is always instant).
    pub status: bool,
    pub untracked: bool,
    pub counts: bool,
    pub stash: bool,
    pub ignore_submodules: bool,
    /// Marker shown when the status is from cache because git was too slow.
    pub stale_marker: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StatusCfg {
    pub show_ok: bool,
    pub pipestatus: bool,
    pub signal_names: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DurationCfg {
    pub min_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimeCfg {
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VenvCfg {
    pub conda_base: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CustomSeg {
    pub name: String,
    /// Shell command (run with /bin/sh -c in the current directory). First line of stdout is shown.
    pub command: String,
    /// Only run when one of these files exists in the current directory.
    pub when_file: Vec<String>,
    /// Only run when one of these environment variables is set.
    pub when_env: Vec<String>,
    /// Cache the output this many seconds per directory (0 = run every prompt).
    pub ttl_secs: u64,
    pub timeout_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fg: Option<ColorVal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<ColorVal>,
}

impl Default for CustomSeg {
    fn default() -> Self {
        CustomSeg {
            name: String::new(),
            command: String::new(),
            when_file: vec![],
            when_env: vec![],
            ttl_secs: 0,
            timeout_ms: None,
            fg: None,
            bg: None,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: "default".into(),
            glyphs: "flat".into(),
            color_depth: "auto".into(),
            segments: ["user", "host", "cwd", "readonly", "git", "venv", "jobs", "duration", "status"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            newline: false,
            prompt_char: String::new(),
            prompt_char_root: "#".into(),
            timeout_ms: 40,
            max_width_pct: 70,
            bold: false,
            cwd: CwdCfg::default(),
            user: ShowCfg::default(),
            host: HostCfg::default(),
            git: GitCfg::default(),
            status: StatusCfg::default(),
            duration: DurationCfg::default(),
            time: TimeCfg::default(),
            venv: VenvCfg::default(),
            icons: BTreeMap::new(),
            colors: BTreeMap::new(),
            custom: vec![],
            update: UpdateCfg::default(),
        }
    }
}
impl Default for CwdCfg {
    fn default() -> Self {
        CwdCfg { max_depth: 4, style: "full".into(), home_symbol: "~".into(), thin_separators: false }
    }
}
impl Default for ShowCfg {
    fn default() -> Self {
        ShowCfg { show: "auto".into(), default_user: String::new() }
    }
}
impl Default for HostCfg {
    fn default() -> Self {
        HostCfg { show: "auto".into(), short: true }
    }
}
impl Default for GitCfg {
    fn default() -> Self {
        GitCfg {
            status: true,
            untracked: true,
            counts: true,
            stash: true,
            ignore_submodules: true,
            stale_marker: String::new(),
        }
    }
}
impl Default for StatusCfg {
    fn default() -> Self {
        StatusCfg { show_ok: false, pipestatus: true, signal_names: true }
    }
}
impl Default for DurationCfg {
    fn default() -> Self {
        DurationCfg { min_ms: 2000 }
    }
}
impl Default for TimeCfg {
    fn default() -> Self {
        TimeCfg { format: "%H:%M:%S".into() }
    }
}
impl Default for VenvCfg {
    fn default() -> Self {
        VenvCfg { conda_base: false }
    }
}

pub const GLYPH_SETS: &[&str] = &["powerline", "round", "slant", "flat", "ascii"];
pub const DEPTHS: &[&str] = &["auto", "truecolor", "256", "16"];

/// Fast path used by the prompt. Never fails: returns defaults plus an error message.
pub fn load() -> (Config, Option<String>) {
    let path = crate::util::config_file();
    match std::fs::read_to_string(&path) {
        Ok(s) => match parse(&s) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(e)),
        },
        Err(_) => (Config::default(), None),
    }
}

pub fn parse(s: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(s).map_err(|e| e.to_string())?;
    validate(&c)?;
    Ok(c)
}

pub fn validate(c: &Config) -> Result<(), String> {
    if !GLYPH_SETS.contains(&c.glyphs.as_str()) {
        return Err(format!("glyphs must be one of {GLYPH_SETS:?}, got {:?}", c.glyphs));
    }
    if !DEPTHS.contains(&c.color_depth.as_str()) {
        return Err(format!("color_depth must be one of {DEPTHS:?}, got {:?}", c.color_depth));
    }
    for s in &c.segments {
        if let Some(name) = s.strip_prefix("custom:") {
            if !c.custom.iter().any(|x| x.name == name) {
                return Err(format!("segment {s:?} has no matching [[custom]] entry with name = {name:?}"));
            }
        } else if !crate::segments::KNOWN.iter().any(|(n, _)| n == s) {
            return Err(format!("unknown segment {s:?}; run `chuckline segments` for the list"));
        }
    }
    for (role, pair) in &c.colors {
        if !crate::theme::is_role(role) && !role.starts_with("custom:") {
            return Err(format!("unknown color role {role:?}; run `chuckline roles`"));
        }
        for v in [&pair.fg, &pair.bg].into_iter().flatten() {
            if v.to_color().is_none() {
                return Err(format!("invalid color {v:?} for role {role:?} (use a name, 0-255 or #rrggbb)"));
            }
        }
    }
    if !["full", "fish", "basename"].contains(&c.cwd.style.as_str()) {
        return Err("cwd.style must be full | fish | basename".into());
    }
    for (k, v) in [("user.show", &c.user.show), ("host.show", &c.host.show)] {
        if !["auto", "always", "never"].contains(&v.as_str()) {
            return Err(format!("{k} must be auto | always | never"));
        }
    }
    for cs in &c.custom {
        if cs.name.is_empty() || cs.name.contains(char::is_whitespace) {
            return Err("every [[custom]] needs a name without spaces".into());
        }
        if cs.command.is_empty() {
            return Err(format!("custom segment {:?} has no command", cs.name));
        }
    }
    Ok(())
}

// ---------- format-preserving editing (used by CLI + TUI) ----------

pub fn load_doc() -> Result<toml_edit::DocumentMut, String> {
    let path = crate::util::config_file();
    let s = std::fs::read_to_string(&path).unwrap_or_default();
    s.parse::<toml_edit::DocumentMut>().map_err(|e| format!("{}: {e}", path.display()))
}

pub fn save_doc(doc: &toml_edit::DocumentMut) -> Result<Config, String> {
    let s = doc.to_string();
    let cfg = parse(&s)?;
    crate::util::atomic_write(&crate::util::config_file(), s.as_bytes()).map_err(|e| e.to_string())?;
    Ok(cfg)
}

pub fn parse_value(raw: &str) -> toml_edit::Value {
    match raw.trim().parse::<toml_edit::Value>() {
        Ok(v) => v,
        Err(_) => toml_edit::Value::from(raw),
    }
}

pub fn doc_set(doc: &mut toml_edit::DocumentMut, path: &str, value: toml_edit::Value) -> Result<(), String> {
    let parts: Vec<&str> = path.split('.').collect();
    let (last, parents) = parts.split_last().ok_or("empty key")?;
    let mut item: &mut toml_edit::Item = doc.as_item_mut();
    for p in parents {
        if item.get(p).is_none() {
            let mut t = toml_edit::Table::new();
            t.set_implicit(true);
            item.as_table_like_mut().ok_or(format!("{p} is not a table"))?.insert(p, toml_edit::Item::Table(t));
        }
        item = item.get_mut(p).ok_or("bad path")?;
    }
    let t = item.as_table_like_mut().ok_or(format!("cannot set {path}: parent is not a table"))?;
    t.insert(last, toml_edit::Item::Value(value));
    Ok(())
}

pub fn doc_unset(doc: &mut toml_edit::DocumentMut, path: &str) -> bool {
    let parts: Vec<&str> = path.split('.').collect();
    let Some((last, parents)) = parts.split_last() else { return false };
    let mut item: &mut toml_edit::Item = doc.as_item_mut();
    for p in parents {
        match item.get_mut(p) {
            Some(i) => item = i,
            None => return false,
        }
    }
    item.as_table_like_mut().map(|t| t.remove(last).is_some()).unwrap_or(false)
}

/// Replace the whole [[custom]] array from structs.
pub fn doc_set_custom(doc: &mut toml_edit::DocumentMut, custom: &[CustomSeg]) -> Result<(), String> {
    #[derive(Serialize)]
    struct W<'a> {
        custom: &'a [CustomSeg],
    }
    doc.remove("custom");
    if custom.is_empty() {
        return Ok(());
    }
    let s = toml::to_string(&W { custom }).map_err(|e| e.to_string())?;
    let d: toml_edit::DocumentMut = s.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    if let Some(item) = d.get("custom") {
        doc.insert("custom", item.clone());
    }
    Ok(())
}

pub fn doc_set_segments(doc: &mut toml_edit::DocumentMut, segs: &[String]) -> Result<(), String> {
    let mut arr = toml_edit::Array::new();
    for s in segs {
        arr.push(s.as_str());
    }
    doc_set(doc, "segments", toml_edit::Value::Array(arr))
}

/// Effective value at a dotted path (defaults merged in).
pub fn effective(cfg: &Config, path: &str) -> Option<toml::Value> {
    let mut v = toml::Value::try_from(cfg).ok()?;
    if path.is_empty() {
        return Some(v);
    }
    for p in path.split('.') {
        v = match v {
            toml::Value::Table(mut t) => t.remove(p)?,
            toml::Value::Array(mut a) => {
                let i: usize = p.parse().ok()?;
                if i < a.len() { a.swap_remove(i) } else { return None }
            }
            _ => return None,
        };
    }
    Some(v)
}

pub fn template() -> String {
    let body = toml::to_string_pretty(&Config::default()).unwrap_or_default();
    format!(
        "# chuckline configuration\n\
         # Edit with `chuckline configure` (TUI), `chuckline config set <key> <value>`,\n\
         # or ask an AI agent: it can run `chuckline agent-guide` to learn the commands.\n\
         # Any key you delete falls back to its default.\n\n{body}"
    )
}
