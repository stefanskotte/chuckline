use crate::color::Color;
use crate::config::{ColorPair, ColorVal, Config};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ROLES: &[(&str, &str)] = &[
    ("user", "username"),
    ("user_root", "username when root"),
    ("host", "hostname"),
    ("ssh", "hostname over ssh"),
    ("cwd", "current directory"),
    ("cwd_home", "current directory when it is $HOME"),
    ("readonly", "read-only directory marker"),
    ("git_clean", "git: clean working tree"),
    ("git_dirty", "git: uncommitted changes"),
    ("git_conflict", "git: merge conflicts"),
    ("venv", "python virtualenv / conda"),
    ("aws", "AWS profile"),
    ("kube", "kubernetes context"),
    ("jobs", "background jobs"),
    ("duration", "last command duration"),
    ("time", "clock"),
    ("status_ok", "last command succeeded"),
    ("status_err", "last command failed"),
    ("custom", "default for custom segments"),
    ("prompt_ok", "prompt char after success (fg only)"),
    ("prompt_err", "prompt char after failure (fg only)"),
    ("warn", "chuckline warnings (config error, unhooked)"),
];

pub fn is_role(r: &str) -> bool {
    ROLES.iter().any(|(n, _)| *n == r)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ThemeFile {
    pub name: String,
    pub description: String,
    pub glyphs: Option<String>,
    pub roles: BTreeMap<String, ColorPair>,
}

pub struct Theme {
    pub roles: BTreeMap<String, (Color, Color)>,
}

type Pal = &'static [(&'static str, &'static str, &'static str)];

const DEFAULT: Pal = &[
    ("user", "250", "240"), ("user_root", "15", "124"), ("host", "250", "238"), ("ssh", "15", "166"),
    ("cwd", "15", "31"), ("cwd_home", "15", "31"), ("readonly", "15", "124"),
    ("git_clean", "0", "148"), ("git_dirty", "0", "214"), ("git_conflict", "15", "160"),
    ("venv", "0", "35"), ("aws", "0", "208"), ("kube", "15", "33"), ("jobs", "15", "61"),
    ("duration", "0", "178"), ("time", "250", "236"), ("status_ok", "15", "28"),
    ("status_err", "15", "160"), ("custom", "15", "240"), ("prompt_ok", "76", "default"),
    ("prompt_err", "196", "default"), ("warn", "0", "226"),
];

const BASIC16: Pal = &[
    ("user", "white", "bright_black"), ("user_root", "bright_white", "red"), ("host", "white", "black"),
    ("ssh", "black", "yellow"), ("cwd", "bright_white", "blue"), ("cwd_home", "bright_white", "blue"),
    ("readonly", "bright_white", "red"), ("git_clean", "black", "green"), ("git_dirty", "black", "yellow"),
    ("git_conflict", "bright_white", "red"), ("venv", "black", "cyan"), ("aws", "black", "yellow"),
    ("kube", "bright_white", "magenta"), ("jobs", "bright_white", "magenta"), ("duration", "black", "yellow"),
    ("time", "white", "black"), ("status_ok", "black", "green"), ("status_err", "bright_white", "red"),
    ("custom", "white", "bright_black"), ("prompt_ok", "green", "default"), ("prompt_err", "red", "default"),
    ("warn", "black", "bright_yellow"),
];

const NORD: Pal = &[
    ("user", "#ECEFF4", "#4C566A"), ("user_root", "#ECEFF4", "#BF616A"), ("host", "#ECEFF4", "#434C5E"),
    ("ssh", "#2E3440", "#D08770"), ("cwd", "#2E3440", "#88C0D0"), ("cwd_home", "#2E3440", "#81A1C1"),
    ("readonly", "#ECEFF4", "#BF616A"), ("git_clean", "#2E3440", "#A3BE8C"), ("git_dirty", "#2E3440", "#EBCB8B"),
    ("git_conflict", "#ECEFF4", "#BF616A"), ("venv", "#2E3440", "#8FBCBB"), ("aws", "#2E3440", "#D08770"),
    ("kube", "#2E3440", "#81A1C1"), ("jobs", "#2E3440", "#B48EAD"), ("duration", "#2E3440", "#D08770"),
    ("time", "#D8DEE9", "#3B4252"), ("status_ok", "#2E3440", "#A3BE8C"), ("status_err", "#ECEFF4", "#BF616A"),
    ("custom", "#ECEFF4", "#4C566A"), ("prompt_ok", "#A3BE8C", "default"), ("prompt_err", "#BF616A", "default"),
    ("warn", "#2E3440", "#EBCB8B"),
];

const GRUVBOX: Pal = &[
    ("user", "#ebdbb2", "#504945"), ("user_root", "#fbf1c7", "#cc241d"), ("host", "#ebdbb2", "#3c3836"),
    ("ssh", "#282828", "#d65d0e"), ("cwd", "#282828", "#458588"), ("cwd_home", "#282828", "#83a598"),
    ("readonly", "#fbf1c7", "#cc241d"), ("git_clean", "#282828", "#98971a"), ("git_dirty", "#282828", "#d79921"),
    ("git_conflict", "#fbf1c7", "#cc241d"), ("venv", "#282828", "#689d6a"), ("aws", "#282828", "#d65d0e"),
    ("kube", "#282828", "#83a598"), ("jobs", "#fbf1c7", "#b16286"), ("duration", "#282828", "#fabd2f"),
    ("time", "#ebdbb2", "#3c3836"), ("status_ok", "#282828", "#98971a"), ("status_err", "#fbf1c7", "#cc241d"),
    ("custom", "#ebdbb2", "#504945"), ("prompt_ok", "#b8bb26", "default"), ("prompt_err", "#fb4934", "default"),
    ("warn", "#282828", "#fabd2f"),
];

const DRACULA: Pal = &[
    ("user", "#f8f8f2", "#6272a4"), ("user_root", "#282a36", "#ff5555"), ("host", "#f8f8f2", "#44475a"),
    ("ssh", "#282a36", "#ffb86c"), ("cwd", "#282a36", "#bd93f9"), ("cwd_home", "#282a36", "#bd93f9"),
    ("readonly", "#282a36", "#ff5555"), ("git_clean", "#282a36", "#50fa7b"), ("git_dirty", "#282a36", "#f1fa8c"),
    ("git_conflict", "#282a36", "#ff5555"), ("venv", "#282a36", "#8be9fd"), ("aws", "#282a36", "#ffb86c"),
    ("kube", "#282a36", "#8be9fd"), ("jobs", "#282a36", "#ff79c6"), ("duration", "#282a36", "#ffb86c"),
    ("time", "#f8f8f2", "#44475a"), ("status_ok", "#282a36", "#50fa7b"), ("status_err", "#282a36", "#ff5555"),
    ("custom", "#f8f8f2", "#6272a4"), ("prompt_ok", "#50fa7b", "default"), ("prompt_err", "#ff5555", "default"),
    ("warn", "#282a36", "#f1fa8c"),
];

const SOLARIZED: Pal = &[
    ("user", "#93a1a1", "#586e75"), ("user_root", "#fdf6e3", "#dc322f"), ("host", "#93a1a1", "#073642"),
    ("ssh", "#fdf6e3", "#cb4b16"), ("cwd", "#fdf6e3", "#268bd2"), ("cwd_home", "#fdf6e3", "#268bd2"),
    ("readonly", "#fdf6e3", "#dc322f"), ("git_clean", "#002b36", "#859900"), ("git_dirty", "#002b36", "#b58900"),
    ("git_conflict", "#fdf6e3", "#dc322f"), ("venv", "#002b36", "#2aa198"), ("aws", "#fdf6e3", "#cb4b16"),
    ("kube", "#fdf6e3", "#6c71c4"), ("jobs", "#fdf6e3", "#d33682"), ("duration", "#002b36", "#b58900"),
    ("time", "#93a1a1", "#073642"), ("status_ok", "#002b36", "#859900"), ("status_err", "#fdf6e3", "#dc322f"),
    ("custom", "#93a1a1", "#586e75"), ("prompt_ok", "#859900", "default"), ("prompt_err", "#dc322f", "default"),
    ("warn", "#002b36", "#b58900"),
];

const CATPPUCCIN: Pal = &[
    ("user", "#cdd6f4", "#45475a"), ("user_root", "#11111b", "#f38ba8"), ("host", "#cdd6f4", "#313244"),
    ("ssh", "#11111b", "#fab387"), ("cwd", "#11111b", "#89b4fa"), ("cwd_home", "#11111b", "#b4befe"),
    ("readonly", "#11111b", "#f38ba8"), ("git_clean", "#11111b", "#a6e3a1"), ("git_dirty", "#11111b", "#f9e2af"),
    ("git_conflict", "#11111b", "#f38ba8"), ("venv", "#11111b", "#94e2d5"), ("aws", "#11111b", "#fab387"),
    ("kube", "#11111b", "#74c7ec"), ("jobs", "#11111b", "#cba6f7"), ("duration", "#11111b", "#fab387"),
    ("time", "#cdd6f4", "#313244"), ("status_ok", "#11111b", "#a6e3a1"), ("status_err", "#11111b", "#f38ba8"),
    ("custom", "#cdd6f4", "#45475a"), ("prompt_ok", "#a6e3a1", "default"), ("prompt_err", "#f38ba8", "default"),
    ("warn", "#11111b", "#f9e2af"),
];

const MONO: Pal = &[
    ("user", "252", "240"), ("user_root", "255", "88"), ("host", "252", "238"), ("ssh", "255", "242"),
    ("cwd", "255", "236"), ("cwd_home", "255", "236"), ("readonly", "255", "88"), ("git_clean", "255", "240"),
    ("git_dirty", "232", "250"), ("git_conflict", "255", "88"), ("venv", "252", "238"), ("aws", "252", "238"),
    ("kube", "252", "238"), ("jobs", "252", "242"), ("duration", "232", "248"), ("time", "250", "235"),
    ("status_ok", "252", "240"), ("status_err", "255", "88"), ("custom", "252", "240"),
    ("prompt_ok", "250", "default"), ("prompt_err", "160", "default"), ("warn", "232", "250"),
];

pub const BUILTIN: &[(&str, &str, Pal)] = &[
    ("default", "blue/green/orange, 256 colors", DEFAULT),
    ("basic16", "only the 16 ANSI colors: follows your terminal's palette", BASIC16),
    ("nord", "Nord palette", NORD),
    ("gruvbox", "Gruvbox dark", GRUVBOX),
    ("dracula", "Dracula", DRACULA),
    ("solarized", "Solarized dark", SOLARIZED),
    ("catppuccin", "Catppuccin mocha", CATPPUCCIN),
    ("mono", "grayscale with red errors", MONO),
];

pub fn user_theme_dir() -> std::path::PathBuf {
    crate::util::config_dir().join("themes")
}

/// (name, description, is_builtin)
pub fn list() -> Vec<(String, String, bool)> {
    let mut v: Vec<(String, String, bool)> =
        BUILTIN.iter().map(|(n, d, _)| (n.to_string(), d.to_string(), true)).collect();
    if let Ok(rd) = std::fs::read_dir(user_theme_dir()) {
        let mut user: Vec<(String, String, bool)> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.extension()? != "toml" {
                    return None;
                }
                let name = p.file_stem()?.to_string_lossy().into_owned();
                let desc = std::fs::read_to_string(&p)
                    .ok()
                    .and_then(|s| toml::from_str::<ThemeFile>(&s).ok())
                    .map(|t| t.description)
                    .unwrap_or_default();
                Some((name, if desc.is_empty() { "user theme".into() } else { desc }, false))
            })
            .collect();
        user.sort();
        v.extend(user);
    }
    v
}

fn from_pal(p: Pal) -> Theme {
    let mut roles = BTreeMap::new();
    for (r, fg, bg) in p {
        roles.insert(r.to_string(), (Color::parse(fg).unwrap_or(Color::Default), Color::parse(bg).unwrap_or(Color::Default)));
    }
    Theme { roles }
}

pub fn load(name: &str) -> Theme {
    if let Some((_, _, p)) = BUILTIN.iter().find(|(n, _, _)| *n == name) {
        return from_pal(p);
    }
    let mut base = from_pal(DEFAULT);
    let path = user_theme_dir().join(format!("{name}.toml"));
    if let Ok(s) = std::fs::read_to_string(path) {
        if let Ok(tf) = toml::from_str::<ThemeFile>(&s) {
            apply_pairs(&mut base, &tf.roles);
        }
    }
    base
}

fn apply_pairs(t: &mut Theme, pairs: &BTreeMap<String, ColorPair>) {
    for (role, pair) in pairs {
        let cur = t.roles.get(role).copied().unwrap_or((Color::Default, Color::Default));
        let fg = pair.fg.as_ref().and_then(ColorVal::to_color).unwrap_or(cur.0);
        let bg = pair.bg.as_ref().and_then(ColorVal::to_color).unwrap_or(cur.1);
        t.roles.insert(role.clone(), (fg, bg));
    }
}

/// Theme + user overrides, resolved for a role (custom:<name> falls back to "custom").
pub fn resolve(t: &Theme, cfg: &Config, role: &str) -> (Color, Color, bool) {
    let fallback = if role.starts_with("custom:") { "custom" } else { role };
    let (mut fg, mut bg) = t
        .roles
        .get(role)
        .or_else(|| t.roles.get(fallback))
        .copied()
        .unwrap_or((Color::Idx(15), Color::Idx(240)));
    let mut bold = cfg.bold;
    if let Some(name) = role.strip_prefix("custom:") {
        if let Some(cs) = cfg.custom.iter().find(|c| c.name == name) {
            if let Some(c) = cs.fg.as_ref().and_then(ColorVal::to_color) {
                fg = c;
            }
            if let Some(c) = cs.bg.as_ref().and_then(ColorVal::to_color) {
                bg = c;
            }
        }
    }
    if let Some(p) = cfg.colors.get(role) {
        if let Some(c) = p.fg.as_ref().and_then(ColorVal::to_color) {
            fg = c;
        }
        if let Some(c) = p.bg.as_ref().and_then(ColorVal::to_color) {
            bg = c;
        }
        if let Some(b) = p.bold {
            bold = b;
        }
    }
    (fg, bg, bold)
}
