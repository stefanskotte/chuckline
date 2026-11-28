use crate::color::{self, Color, Depth};
use crate::config::Config;
use crate::ctx::Ctx;
use crate::glyphs::Glyphs;
use crate::segments::{self, Ready, Seg};
use crate::theme::{self, Theme};

#[derive(Clone, Debug)]
pub struct Chunk {
    pub text: String,
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
}

pub struct Extra {
    pub warn: Option<String>,
}

pub fn layout(cfg: &Config, ctx: &Ctx, g: &Glyphs, th: &Theme, segs: &[Seg], extra: &Extra) -> Vec<Chunk> {
    let mut resolved: Vec<(String, Color, Color, bool)> = Vec::new();
    if let Some(w) = &extra.warn {
        let (fg, bg, b) = theme::resolve(th, cfg, "warn");
        resolved.push((format!("⚠ {w}"), fg, bg, b));
    }
    for s in segs {
        let (fg, bg, b) = theme::resolve(th, cfg, &s.role);
        resolved.push((s.text.clone(), fg, bg, b));
    }
    let mut out = Vec::new();
    for (i, (text, fg, bg, bold)) in resolved.iter().enumerate() {
        out.push(Chunk { text: format!(" {text} "), fg: *fg, bg: *bg, bold: *bold });
        let next = resolved.get(i + 1);
        let next_bg = next.map(|n| n.2).unwrap_or(Color::Default);
        if next.is_some() && next_bg == *bg {
            if !g.thin.is_empty() {
                out.push(Chunk { text: g.thin.to_string(), fg: *fg, bg: *bg, bold: false });
            }
        } else if !g.sep.is_empty() {
            let sep_fg = if *bg == Color::Default { *fg } else { *bg };
            out.push(Chunk { text: g.sep.to_string(), fg: sep_fg, bg: next_bg, bold: false });
        }
    }
    let ok = ctx.status == 0;
    let pc = if ctx.root { cfg.prompt_char_root.as_str() } else { cfg.prompt_char.as_str() };
    let pc = if pc.is_empty() && cfg.newline { g.prompt } else { pc };
    if cfg.newline {
        out.push(Chunk { text: "\n".into(), fg: Color::Default, bg: Color::Default, bold: false });
    } else if !resolved.is_empty() {
        out.push(Chunk { text: " ".into(), fg: Color::Default, bg: Color::Default, bold: false });
    }
    if !pc.is_empty() {
        let (fg, _, b) = theme::resolve(th, cfg, if ok { "prompt_ok" } else { "prompt_err" });
        out.push(Chunk { text: format!("{pc} "), fg, bg: Color::Default, bold: b });
    }
    out
}

pub fn visible_width(chunks: &[Chunk]) -> usize {
    chunks.iter().map(|c| crate::util::width(&c.text)).sum()
}

/// `wrap` = surround escapes with \001 \002 so readline can measure the prompt.
pub fn to_ansi(chunks: &[Chunk], depth: Depth, wrap: bool) -> String {
    let (open, close) = if wrap { ("\x01", "\x02") } else { ("", "") };
    let mut s = String::with_capacity(256);
    let mut last: Option<(Color, Color, bool)> = None;
    for c in chunks {
        if c.text == "\n" {
            s.push_str(open);
            s.push_str("\x1b[0m");
            s.push_str(close);
            s.push('\n');
            last = None;
            continue;
        }
        let st = (c.fg, c.bg, c.bold);
        if last != Some(st) {
            s.push_str(open);
            s.push_str(&color::sgr(c.fg, c.bg, c.bold, depth));
            s.push_str(close);
            last = Some(st);
        }
        s.push_str(&c.text);
    }
    s.push_str(open);
    s.push_str("\x1b[0m");
    s.push_str(close);
    s
}

/// Build the segments and shrink to fit the terminal width.
pub fn compose(cfg: &Config, ctx: &Ctx, g: &Glyphs, th: &Theme, ready: &Ready, extra: &Extra) -> Vec<Chunk> {
    let mut depth = cfg.cwd.max_depth.max(1);
    let mut segs = segments::build(cfg, ctx, g, ready, depth);
    let mut chunks = layout(cfg, ctx, g, th, &segs, extra);
    if ctx.columns == 0 {
        return chunks;
    }
    let max = (ctx.columns * cfg.max_width_pct.clamp(10, 100) as usize / 100).max(10);
    while visible_width(&chunks) > max && depth > 1 {
        depth -= 1;
        segs = segments::build(cfg, ctx, g, ready, depth);
        chunks = layout(cfg, ctx, g, th, &segs, extra);
    }
    while visible_width(&chunks) > max {
        let Some(idx) = segs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind != "cwd")
            .min_by_key(|(_, s)| s.priority)
            .map(|(i, _)| i)
        else {
            break;
        };
        segs.remove(idx);
        chunks = layout(cfg, ctx, g, th, &segs, extra);
    }
    chunks
}
