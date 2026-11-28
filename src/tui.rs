//! `chuckline configure` — full-screen configurator with live preview.
use crate::color::{Color, Depth};
use crate::config::{self, Config};
use crate::ctx::Ctx;
use crate::render::{self, Chunk, Extra};
use crate::segments::{self, Ready};
use crate::theme;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color as TColor, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Tabs, Wrap};
use ratatui::Frame;
use std::time::{Duration, Instant};

enum Kind {
    Bool,
    Int { step: i64, min: i64, max: i64 },
    Choice(Vec<String>),
    Text,
    Color,
}

struct Row {
    label: String,
    path: String,
    kind: Kind,
    help: String,
}

fn row(label: &str, path: &str, kind: Kind, help: &str) -> Row {
    Row { label: label.into(), path: path.into(), kind, help: help.into() }
}

fn choice(v: &[&str]) -> Kind {
    Kind::Choice(v.iter().map(|s| s.to_string()).collect())
}

const TABS: [&str; 4] = ["Segments", "Look", "Colors", "Behaviour"];

struct App {
    doc: toml_edit::DocumentMut,
    cfg: Config,
    tab: usize,
    states: [ListState; 4],
    editing: Option<String>,
    msg: String,
    dirty: bool,
    quit_armed: bool,
    ctx: Ctx,
    ready: Ready,
    themes: Vec<String>,
}

impl App {
    fn rows(&self) -> Vec<Row> {
        match self.tab {
            1 => vec![
                row("Theme", "theme", Kind::Choice(self.themes.clone()), "Color theme. Import more with `chuckline theme import omp:<name>`."),
                row("Glyphs", "glyphs", choice(config::GLYPH_SETS), "powerline/round/slant need a patched (Nerd) font. flat and ascii work with any font."),
                row("Color depth", "color_depth", choice(config::DEPTHS), "auto detects truecolor via $COLORTERM. Terminal.app: use 256."),
                row("Two-line prompt", "newline", Kind::Bool, "Segments on one line, input on the next."),
                row("Prompt char", "prompt_char", Kind::Text, "Shown after the segments (empty = none; ❯ in two-line mode)."),
                row("Bold text", "bold", Kind::Bool, ""),
                row("Max width %", "max_width_pct", Kind::Int { step: 5, min: 10, max: 100 }, "Shrink the path and drop low-priority segments beyond this share of the width."),
                row("Path style", "cwd.style", choice(&["full", "fish", "basename"]), "fish: ~/D/c/project. basename: project."),
                row("Path depth", "cwd.max_depth", Kind::Int { step: 1, min: 1, max: 12 }, "Directories shown before eliding with …"),
                row("Thin path separators", "cwd.thin_separators", Kind::Bool, "Use the thin separator glyph between directories."),
                row("Home symbol", "cwd.home_symbol", Kind::Text, ""),
            ],
            2 => theme::ROLES
                .iter()
                .flat_map(|(r, d)| {
                    [
                        row(&format!("{r} fg"), &format!("colors.{r}.fg"), Kind::Color, d),
                        row(&format!("{r} bg"), &format!("colors.{r}.bg"), Kind::Color, d),
                    ]
                })
                .collect(),
            3 => vec![
                row("Slow-segment budget ms", "timeout_ms", Kind::Int { step: 5, min: 5, max: 1000 }, "Max wait for git status/custom commands. Slower results come from cache and refresh in the background."),
                row("Show user", "user.show", choice(&["auto", "always", "never"]), "auto: only as root, over ssh, or when not the default user."),
                row("Default user", "user.default_user", Kind::Text, "Hide the user segment for this name in auto mode."),
                row("Show host", "host.show", choice(&["auto", "always", "never"]), "auto: only over ssh."),
                row("Git status", "git.status", Kind::Bool, "Off = branch only (zero subprocesses)."),
                row("Git untracked", "git.untracked", Kind::Bool, "Counting untracked files is the slowest part in big repos."),
                row("Git counts", "git.counts", Kind::Bool, "Show numbers next to the git symbols."),
                row("Git stash", "git.stash", Kind::Bool, ""),
                row("Git stale marker", "git.stale_marker", Kind::Text, "Appended when git status is from cache (e.g. *)."),
                row("Show success status", "status.show_ok", Kind::Bool, ""),
                row("Pipe status", "status.pipestatus", Kind::Bool, "Show 0|1|0 when a pipeline stage fails."),
                row("Duration threshold ms", "duration.min_ms", Kind::Int { step: 500, min: 0, max: 600000 }, ""),
                row("Time format", "time.format", Kind::Text, "%H %M %S %I %p %d %m %Y %y"),
                row("Show conda base", "venv.conda_base", Kind::Bool, ""),
                row("Check for updates", "update.check", Kind::Bool, "Once a day in the background; the prompt shows a notice when a new version exists."),
                row("Auto-install updates", "update.auto_install", Kind::Bool, "Install new releases automatically instead of showing a notice."),
            ],
            _ => vec![],
        }
    }

    fn seg_order(&self) -> Vec<(String, bool)> {
        let mut v: Vec<(String, bool)> = self.cfg.segments.iter().map(|s| (s.clone(), true)).collect();
        for (n, _) in segments::KNOWN {
            if !v.iter().any(|(x, _)| x == n) {
                v.push((n.to_string(), false));
            }
        }
        for c in &self.cfg.custom {
            let n = format!("custom:{}", c.name);
            if !v.iter().any(|(x, _)| *x == n) {
                v.push((n, false));
            }
        }
        v
    }

    fn reparse(&mut self, backup: toml_edit::DocumentMut) {
        match config::parse(&self.doc.to_string()) {
            Ok(c) => {
                self.cfg = c;
                self.dirty = true;
                self.quit_armed = false;
            }
            Err(e) => {
                self.doc = backup;
                self.msg = format!("rejected: {e}");
            }
        }
    }

    fn set(&mut self, path: &str, v: toml_edit::Value) {
        let backup = self.doc.clone();
        if let Err(e) = config::doc_set(&mut self.doc, path, v) {
            self.msg = e;
            return;
        }
        self.reparse(backup);
    }

    fn unset(&mut self, path: &str) {
        let backup = self.doc.clone();
        config::doc_unset(&mut self.doc, path);
        self.reparse(backup);
    }

    fn set_segments(&mut self, order: &[(String, bool)]) {
        let backup = self.doc.clone();
        let list: Vec<String> = order.iter().filter(|(_, e)| *e).map(|(n, _)| n.clone()).collect();
        let _ = config::doc_set_segments(&mut self.doc, &list);
        self.reparse(backup);
    }

    fn value_str(&self, r: &Row) -> String {
        if let Kind::Color = r.kind {
            return String::new();
        }
        match config::effective(&self.cfg, &r.path) {
            Some(toml::Value::String(s)) => {
                if s.is_empty() { "(empty)".into() } else { s }
            }
            Some(toml::Value::Boolean(b)) => if b { "[x]".into() } else { "[ ]".into() },
            Some(v) => v.to_string(),
            None => String::new(),
        }
    }

    fn role_color(&self, path: &str) -> (Color, bool) {
        // path = colors.<role>.<fg|bg>
        let parts: Vec<&str> = path.split('.').collect();
        let role = parts.get(1).copied().unwrap_or("");
        let is_bg = parts.get(2) == Some(&"bg");
        let th = theme::load(&self.cfg.theme);
        let (fg, bg, _) = theme::resolve(&th, &self.cfg, role);
        let overridden = self
            .cfg
            .colors
            .get(role)
            .map(|p| if is_bg { p.bg.is_some() } else { p.fg.is_some() })
            .unwrap_or(false);
        (if is_bg { bg } else { fg }, overridden)
    }

    fn adjust(&mut self, delta: i64) {
        if self.tab == 0 {
            return;
        }
        let rows = self.rows();
        let Some(r) = self.states[self.tab].selected().and_then(|i| rows.get(i)) else { return };
        let path = r.path.clone();
        match &r.kind {
            Kind::Bool => {
                let cur = matches!(config::effective(&self.cfg, &path), Some(toml::Value::Boolean(true)));
                self.set(&path, toml_edit::Value::from(!cur));
            }
            Kind::Int { step, min, max } => {
                let cur = config::effective(&self.cfg, &path).and_then(|v| v.as_integer()).unwrap_or(0);
                self.set(&path, toml_edit::Value::from((cur + delta * step).clamp(*min, *max)));
            }
            Kind::Choice(opts) => {
                if opts.is_empty() {
                    return;
                }
                let cur = config::effective(&self.cfg, &path).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                let i = opts.iter().position(|o| *o == cur).unwrap_or(0) as i64;
                let n = (i + delta).rem_euclid(opts.len() as i64) as usize;
                let v = opts[n].clone();
                self.set(&path, toml_edit::Value::from(v));
            }
            Kind::Color => {
                let (c, _) = self.role_color(&path);
                let idx = (c.as_idx() as i64 + delta).rem_euclid(256);
                self.set(&path, toml_edit::Value::from(idx));
            }
            Kind::Text => {}
        }
    }

    fn preview(&self, status: i32, jobs: u32, dur: u64) -> Vec<Line<'static>> {
        let g = crate::glyphs::get(&self.cfg.glyphs);
        let th = theme::load(&self.cfg.theme);
        let depth = crate::color::detect_depth(&self.cfg.color_depth);
        let ctx = Ctx {
            status,
            pipestatus: vec![],
            jobs,
            duration_ms: dur,
            columns: 0,
            cwd: self.ctx.cwd.clone(),
            home: self.ctx.home.clone(),
            user: self.ctx.user.clone(),
            host: self.ctx.host.clone(),
            root: self.ctx.root,
            ssh: self.ctx.ssh,
            unhooked: false,
        };
        let chunks = render::compose(&self.cfg, &ctx, &g, &th, &self.ready, &Extra { warn: None });
        chunks_to_lines(&chunks, depth)
    }
}

fn tcolor(c: Color, depth: Depth) -> TColor {
    match c.downgrade(depth) {
        Color::Default => TColor::Reset,
        Color::Idx(i) => TColor::Indexed(i),
        Color::Rgb(r, g, b) => TColor::Rgb(r, g, b),
    }
}

fn chunks_to_lines(chunks: &[Chunk], depth: Depth) -> Vec<Line<'static>> {
    let mut lines = vec![];
    let mut cur: Vec<Span<'static>> = vec![];
    for c in chunks {
        if c.text == "\n" {
            lines.push(Line::from(std::mem::take(&mut cur)));
            continue;
        }
        let mut st = Style::default().fg(tcolor(c.fg, depth)).bg(tcolor(c.bg, depth));
        if c.bold {
            st = st.add_modifier(Modifier::BOLD);
        }
        cur.push(Span::styled(c.text.clone(), st));
    }
    cur.push(Span::raw("ls -la"));
    lines.push(Line::from(cur));
    lines
}

fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let [tabs_a, main_a, help_a, prev_a, foot_a] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(3),
        Constraint::Length(if app.cfg.newline { 8 } else { 6 }),
        Constraint::Length(1),
    ])
    .areas(area);

    let tabs = Tabs::new(TABS.to_vec())
        .select(app.tab)
        .block(Block::bordered().title(" chuckline configure "))
        .highlight_style(Style::default().fg(TColor::Black).bg(TColor::Cyan));
    f.render_widget(tabs, tabs_a);

    let hl = Style::default().add_modifier(Modifier::REVERSED);
    let mut help = String::new();
    if app.tab == 0 {
        let order = app.seg_order();
        let items: Vec<ListItem> = order
            .iter()
            .map(|(n, e)| {
                let desc = segments::KNOWN
                    .iter()
                    .find(|(k, _)| k == n)
                    .map(|(_, d)| d.to_string())
                    .or_else(|| app.cfg.custom.iter().find(|c| format!("custom:{}", c.name) == *n).map(|c| format!("custom: {}", c.command)))
                    .unwrap_or_default();
                ListItem::new(Line::from(vec![
                    Span::styled(if *e { " [x] " } else { " [ ] " }, Style::default().fg(if *e { TColor::Green } else { TColor::DarkGray })),
                    Span::styled(format!("{n:<14}"), Style::default().add_modifier(Modifier::BOLD)),
                    Span::raw(desc),
                ]))
            })
            .collect();
        help = "space: enable/disable   shift+↑/↓ or K/J: move   enabled segments render in this order".into();
        f.render_stateful_widget(List::new(items).block(Block::bordered()).highlight_style(hl), main_a, &mut app.states[0]);
    } else {
        let rows = app.rows();
        let depth = crate::color::detect_depth(&app.cfg.color_depth);
        let sel = app.states[app.tab].selected().unwrap_or(0);
        let items: Vec<ListItem> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mut spans = vec![Span::styled(format!(" {:<26}", r.label), Style::default().add_modifier(Modifier::BOLD))];
                if let Kind::Color = r.kind {
                    let (c, over) = app.role_color(&r.path);
                    spans.push(Span::styled("  ██  ", Style::default().fg(tcolor(c, depth))));
                    spans.push(Span::raw(format!("{}{}", c.describe(), if over { "  (custom)" } else { "" })));
                } else if i == sel && app.editing.is_some() {
                    spans.push(Span::styled(format!("{}▏", app.editing.as_deref().unwrap_or("")), Style::default().fg(TColor::Yellow)));
                } else {
                    spans.push(Span::raw(app.value_str(r)));
                }
                ListItem::new(Line::from(spans))
            })
            .collect();
        if let Some(r) = rows.get(sel) {
            let keys = match r.kind {
                Kind::Bool => "space/←/→: toggle",
                Kind::Int { .. } | Kind::Choice(_) => "←/→: change",
                Kind::Text => "enter: edit",
                Kind::Color => "←/→: step palette   enter: type color (name, 0-255, #hex)   r: reset to theme",
            };
            help = format!("{keys}   {}", r.help);
        }
        f.render_stateful_widget(List::new(items).block(Block::bordered()).highlight_style(hl), main_a, &mut app.states[app.tab]);
    }
    let help_text = if app.msg.is_empty() { help } else { app.msg.clone() };
    f.render_widget(Paragraph::new(help_text).wrap(Wrap { trim: true }).block(Block::bordered()), help_a);

    let mut lines = vec![Line::styled(" this directory:", Style::default().fg(TColor::DarkGray))];
    lines.extend(app.preview(0, 0, 0));
    lines.push(Line::styled(" after a failing, slow command with 2 background jobs:", Style::default().fg(TColor::DarkGray)));
    lines.extend(app.preview(1, 2, 4300));
    f.render_widget(Paragraph::new(lines).block(Block::bordered().title(" preview ")), prev_a);

    let foot = format!(
        " tab/←→ switch  ↑↓ select  s save  q quit {}",
        if app.dirty { " • unsaved changes" } else { "" }
    );
    f.render_widget(Paragraph::new(foot).style(Style::default().fg(TColor::DarkGray)), foot_a);
}

pub fn run() -> i32 {
    let doc = match config::load_doc() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("cannot open config: {e}\nRun `chuckline repair` to reset it.");
            return 1;
        }
    };
    let cfg = match config::parse(&doc.to_string()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config error: {e}\nFix it or run `chuckline repair`.");
            return 1;
        }
    };
    let ctx = Ctx::from_env();
    // Gather git + custom values once, with everything enabled, for the preview.
    let mut all = cfg.clone();
    all.segments = segments::KNOWN.iter().map(|(n, _)| n.to_string()).chain(cfg.custom.iter().map(|c| format!("custom:{}", c.name))).collect();
    let ready = segments::finish(segments::start(&all, &ctx), Instant::now() + Duration::from_millis(800));
    let mut states: [ListState; 4] = Default::default();
    for s in states.iter_mut() {
        s.select(Some(0));
    }
    let mut app = App {
        doc,
        cfg,
        tab: 0,
        states,
        editing: None,
        msg: String::new(),
        dirty: false,
        quit_armed: false,
        ctx,
        ready,
        themes: theme::list().into_iter().map(|(n, _, _)| n).collect(),
    };
    let res = ratatui::run(|terminal| -> std::io::Result<()> {
        loop {
            terminal.draw(|f| draw(f, &mut app))?;
            let Event::Key(k) = event::read()? else { continue };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            let shift = k.modifiers.contains(KeyModifiers::SHIFT);
            if app.editing.is_some() {
                match k.code {
                    KeyCode::Esc => app.editing = None,
                    KeyCode::Enter => {
                        let buf = app.editing.take().unwrap_or_default();
                        let rows = app.rows();
                        if let Some(r) = app.states[app.tab].selected().and_then(|i| rows.get(i)) {
                            let path = r.path.clone();
                            if let Kind::Color = r.kind {
                                if Color::parse(&buf).is_none() {
                                    app.msg = format!("not a color: {buf:?}");
                                    continue;
                                }
                            }
                            app.set(&path, toml_edit::Value::from(buf));
                        }
                    }
                    KeyCode::Backspace => {
                        if let Some(b) = app.editing.as_mut() {
                            b.pop();
                        }
                    }
                    KeyCode::Char(c) => {
                        if let Some(b) = app.editing.as_mut() {
                            b.push(c);
                        }
                    }
                    _ => {}
                }
                continue;
            }
            app.msg.clear();
            let len = if app.tab == 0 { app.seg_order().len() } else { app.rows().len() };
            let sel = app.states[app.tab].selected().unwrap_or(0);
            match k.code {
                KeyCode::Char('q') | KeyCode::Esc => {
                    if app.dirty && !app.quit_armed {
                        app.quit_armed = true;
                        app.msg = "Unsaved changes — press q again to discard, or s to save.".into();
                    } else {
                        return Ok(());
                    }
                }
                KeyCode::Char('s') => match config::save_doc(&app.doc) {
                    Ok(_) => {
                        app.dirty = false;
                        app.msg = format!("Saved {} — your next prompt uses it.", crate::util::config_file().display());
                    }
                    Err(e) => app.msg = format!("not saved: {e}"),
                },
                KeyCode::Tab => app.tab = (app.tab + 1) % TABS.len(),
                KeyCode::BackTab => app.tab = (app.tab + TABS.len() - 1) % TABS.len(),
                KeyCode::Up if shift && app.tab == 0 => move_seg(&mut app, sel, -1),
                KeyCode::Down if shift && app.tab == 0 => move_seg(&mut app, sel, 1),
                KeyCode::Char('K') if app.tab == 0 => move_seg(&mut app, sel, -1),
                KeyCode::Char('J') if app.tab == 0 => move_seg(&mut app, sel, 1),
                KeyCode::Up | KeyCode::Char('k') => app.states[app.tab].select(Some(sel.saturating_sub(1))),
                KeyCode::Down | KeyCode::Char('j') => app.states[app.tab].select(Some((sel + 1).min(len.saturating_sub(1)))),
                KeyCode::PageUp => app.adjust(-10),
                KeyCode::PageDown => app.adjust(10),
                KeyCode::Left | KeyCode::Char('h') => {
                    if app.tab == 0 { app.tab = TABS.len() - 1 } else { app.adjust(-1) }
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    if app.tab == 0 { app.tab = 1 } else { app.adjust(1) }
                }
                KeyCode::Char(' ') => {
                    if app.tab == 0 {
                        let mut order = app.seg_order();
                        if let Some(e) = order.get_mut(sel) {
                            e.1 = !e.1;
                        }
                        app.set_segments(&order);
                    } else {
                        app.adjust(1)
                    }
                }
                KeyCode::Char('r') if app.tab == 2 => {
                    let rows = app.rows();
                    if let Some(r) = rows.get(sel) {
                        let p = r.path.clone();
                        app.unset(&p);
                    }
                }
                KeyCode::Enter => {
                    let rows = app.rows();
                    match rows.get(sel).map(|r| &r.kind) {
                        Some(Kind::Text) | Some(Kind::Color) => {
                            let r = &rows[sel];
                            let cur = if let Kind::Color = r.kind {
                                app.role_color(&r.path).0.describe()
                            } else {
                                config::effective(&app.cfg, &r.path).and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
                            };
                            app.editing = Some(cur);
                        }
                        Some(_) => app.adjust(1),
                        None => {}
                    }
                }
                _ => {}
            }
        }
    });
    match res {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("configure: {e}");
            1
        }
    }
}

fn move_seg(app: &mut App, sel: usize, d: i64) {
    let mut order = app.seg_order();
    let n = sel as i64 + d;
    if n < 0 || n as usize >= order.len() {
        return;
    }
    order.swap(sel, n as usize);
    app.set_segments(&order);
    app.states[0].select(Some(n as usize));
}
