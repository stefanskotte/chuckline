use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Default,
    Idx(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    True,
    C256,
    C16,
}

const NAMES: [&str; 16] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    "bright_black", "bright_red", "bright_green", "bright_yellow", "bright_blue",
    "bright_magenta", "bright_cyan", "bright_white",
];

const BASE16: [(u8, u8, u8); 16] = [
    (0, 0, 0), (205, 0, 0), (0, 205, 0), (205, 205, 0), (0, 0, 238), (205, 0, 205),
    (0, 205, 205), (229, 229, 229), (127, 127, 127), (255, 0, 0), (0, 255, 0),
    (255, 255, 0), (92, 92, 255), (255, 0, 255), (0, 255, 255), (255, 255, 255),
];

const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

impl Color {
    pub fn parse(s: &str) -> Option<Color> {
        let s = s.trim();
        let l = s.to_ascii_lowercase().replace(['-', ' '], "_");
        if matches!(l.as_str(), "default" | "none" | "transparent" | "reset" | "") {
            return Some(Color::Default);
        }
        if let Some(i) = NAMES.iter().position(|n| *n == l) {
            return Some(Color::Idx(i as u8));
        }
        if l == "gray" || l == "grey" {
            return Some(Color::Idx(8));
        }
        if let Ok(n) = l.parse::<u16>() {
            return (n <= 255).then_some(Color::Idx(n as u8));
        }
        let hex = l.strip_prefix('#')?;
        let v = |a: &str| u8::from_str_radix(a, 16).ok();
        match hex.len() {
            6 => Some(Color::Rgb(v(&hex[0..2])?, v(&hex[2..4])?, v(&hex[4..6])?)),
            3 => {
                let d = |i: usize| v(&hex[i..i + 1]).map(|x| x * 17);
                Some(Color::Rgb(d(0)?, d(1)?, d(2)?))
            }
            _ => None,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Color::Default => "default".into(),
            Color::Idx(i) if *i < 16 => NAMES[*i as usize].into(),
            Color::Idx(i) => i.to_string(),
            Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        }
    }

    /// Nearest 256-palette index (for stepping through colors in the TUI).
    pub fn as_idx(&self) -> u8 {
        match *self {
            Color::Default => 0,
            Color::Idx(i) => i,
            Color::Rgb(r, g, b) => rgb_to_256(r, g, b),
        }
    }

    pub fn downgrade(self, depth: Depth) -> Color {
        match (self, depth) {
            (Color::Rgb(r, g, b), Depth::C256) => Color::Idx(rgb_to_256(r, g, b)),
            (Color::Rgb(r, g, b), Depth::C16) => Color::Idx(nearest16(r, g, b)),
            (Color::Idx(i), Depth::C16) if i >= 16 => {
                let (r, g, b) = idx_to_rgb(i);
                Color::Idx(nearest16(r, g, b))
            }
            (c, _) => c,
        }
    }
}

pub fn idx_to_rgb(i: u8) -> (u8, u8, u8) {
    match i {
        0..=15 => BASE16[i as usize],
        16..=231 => {
            let n = i - 16;
            (CUBE[(n / 36) as usize], CUBE[((n / 6) % 6) as usize], CUBE[(n % 6) as usize])
        }
        _ => {
            let g = 8 + (i - 232) * 10;
            (g, g, g)
        }
    }
}

fn dist(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let d = |x: u8, y: u8| (x as i32 - y as i32).pow(2) as u32;
    d(a.0, b.0) * 2 + d(a.1, b.1) * 4 + d(a.2, b.2) * 3
}

pub fn rgb_to_256(r: u8, g: u8, b: u8) -> u8 {
    let q = |v: u8| CUBE.iter().enumerate().min_by_key(|(_, c)| (**c as i32 - v as i32).abs()).unwrap().0 as u8;
    let (qr, qg, qb) = (q(r), q(g), q(b));
    let cube_idx = 16 + 36 * qr + 6 * qg + qb;
    let avg = (r as u32 + g as u32 + b as u32) / 3;
    let gray_i = if avg < 8 { 0 } else { ((avg - 8) / 10).min(23) } as u8;
    let gray_idx = 232 + gray_i;
    if dist((r, g, b), idx_to_rgb(gray_idx)) < dist((r, g, b), idx_to_rgb(cube_idx)) {
        gray_idx
    } else {
        cube_idx
    }
}

fn nearest16(r: u8, g: u8, b: u8) -> u8 {
    (0..16u8).min_by_key(|i| dist((r, g, b), BASE16[*i as usize])).unwrap()
}

pub fn detect_depth(setting: &str) -> Depth {
    match setting {
        "truecolor" | "24bit" | "true" => return Depth::True,
        "256" => return Depth::C256,
        "16" => return Depth::C16,
        _ => {}
    }
    let ct = std::env::var("COLORTERM").unwrap_or_default();
    if ct.contains("truecolor") || ct.contains("24bit") {
        return Depth::True;
    }
    let term = std::env::var("TERM").unwrap_or_default();
    if term.contains("256") || std::env::var("TERM_PROGRAM").is_ok() {
        return Depth::C256;
    }
    Depth::C16
}

fn push_color(out: &mut String, c: Color, bg: bool) {
    match c {
        Color::Default => out.push_str(if bg { ";49" } else { ";39" }),
        Color::Idx(i) if i < 8 => {
            let _ = write!(out, ";{}", if bg { 40 } else { 30 } + i as u32);
        }
        Color::Idx(i) if i < 16 => {
            let _ = write!(out, ";{}", if bg { 100 } else { 90 } + (i - 8) as u32);
        }
        Color::Idx(i) => {
            let _ = write!(out, ";{};5;{}", if bg { 48 } else { 38 }, i);
        }
        Color::Rgb(r, g, b) => {
            let _ = write!(out, ";{};2;{};{};{}", if bg { 48 } else { 38 }, r, g, b);
        }
    }
}

pub fn sgr(fg: Color, bg: Color, bold: bool, depth: Depth) -> String {
    let mut s = String::from("\x1b[0");
    if bold {
        s.push_str(";1");
    }
    push_color(&mut s, fg.downgrade(depth), false);
    push_color(&mut s, bg.downgrade(depth), true);
    s.push('m');
    s
}
