//! Omarchy theme colours, live reloaded from the desktop theme, plus text scaling.
//!
//! On Windows (and on Linux without an Omarchy theme) this falls back to the
//! original warm dark palette so the app looks the same everywhere.

use eframe::egui::{self, Color32};

#[cfg(target_os = "linux")]
use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub field: Color32,
    pub button: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub track: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub green: Color32,
    pub red: Color32,
    pub task_colors: [Color32; 6],
    pub text_scale: f32,
}

impl Palette {
    /// The original app palette (warm dark, beige text, gold accent).
    pub fn fallback() -> Self {
        Self {
            dark: true,
            bg: rgb(26, 23, 19),
            panel: rgb(26, 23, 19),
            field: rgb(42, 37, 31),
            button: rgb(52, 46, 38),
            hover: rgb(74, 63, 48),
            selected: rgb(74, 63, 48),
            track: rgb(58, 53, 45),
            text: rgb(231, 220, 200),
            dim: rgb(168, 152, 128),
            faint: rgb(110, 100, 86),
            accent: rgb(212, 175, 105),
            on_accent: rgb(26, 23, 19),
            green: rgb(32, 178, 120),
            red: rgb(220, 38, 38),
            task_colors: [
                rgb(66, 135, 245),  // blue
                rgb(235, 98, 52),   // orange
                rgb(32, 178, 120),  // green
                rgb(230, 168, 40),  // yellow
                rgb(165, 110, 230), // purple
                rgb(60, 190, 200),  // teal
            ],
            text_scale: 1.0,
        }
    }

    pub fn task_color(&self, id: u64) -> Color32 {
        self.task_colors[(id as usize) % self.task_colors.len()]
    }

    pub fn small(&self) -> f32 {
        13.0 * self.text_scale
    }

    /// Colour blend: `t = 0` is `a`, `t = 1` is `b`.
    pub fn mix(&self, a: Color32, b: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let blend = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color32::from_rgba_unmultiplied(
            blend(a.r(), b.r()),
            blend(a.g(), b.g()),
            blend(a.b(), b.b()),
            blend(a.a(), b.a()),
        )
    }

    /// Slightly elevated surface used for cards and chrome.
    pub fn card(&self) -> Color32 {
        self.mix(self.panel, self.field, 0.55)
    }

    /// Quiet hairline border.
    pub fn border(&self) -> Color32 {
        self.mix(self.panel, self.faint, 0.35)
    }

    /// Accent-tinted surface for selected and active elements.
    pub fn soft_accent(&self) -> Color32 {
        self.mix(self.card(), self.accent, 0.16)
    }

    /// Red-tinted surface for quiet destructive actions.
    pub fn soft_red(&self) -> Color32 {
        self.mix(self.card(), self.red, 0.16)
    }

    /// Muted track colour for progress and share bars.
    pub fn soft_track(&self) -> Color32 {
        self.mix(self.card(), self.track, 0.36)
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Read the active palette. On Omarchy this follows the current desktop theme
/// and the shell's text size; elsewhere it is the built-in warm dark palette.
pub fn load() -> Palette {
    #[cfg(target_os = "linux")]
    {
        load_omarchy()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Palette::fallback()
    }
}

#[cfg(target_os = "linux")]
fn load_omarchy() -> Palette {
    let mut p = Palette::fallback();
    let colors = state_home().join("omarchy/current/theme/colors.toml");
    if let Ok(text) = std::fs::read_to_string(&colors) {
        let values = parse_values(&text);
        apply_theme_values(&mut p, &values);
    }
    // The theme's shell.toml carries a type scale; the user's own shell.toml
    // overrides it, matching how the Omarchy shell reads its settings.
    let mut base_size = None;
    for path in [
        state_home().join("omarchy/current/theme/shell.toml"),
        config_home().join("omarchy/shell.toml"),
    ] {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let values = parse_values(&text);
            if let Some(v) = values.get("font.base-size") {
                if let Ok(n) = v.parse::<f32>() {
                    if n > 0.0 {
                        base_size = Some(n);
                    }
                }
            }
        }
    }
    if let Some(n) = base_size {
        p.text_scale = (n / 12.0).clamp(0.7, 2.5);
    }
    p
}

#[cfg(target_os = "linux")]
fn state_home() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_STATE_HOME") {
        let p = PathBuf::from(x);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/state");
    }
    PathBuf::from(".local/state")
}

#[cfg(target_os = "linux")]
fn config_home() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        let p = PathBuf::from(x);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config");
    }
    PathBuf::from(".config")
}

#[cfg(target_os = "linux")]
fn apply_theme_values(p: &mut Palette, v: &HashMap<String, String>) {
    let get = |key: &str| v.get(key).and_then(|s| parse_hex(s));

    if let Some(mode) = v.get("mode") {
        p.dark = !mode.eq_ignore_ascii_case("light");
    }
    if let Some(c) = get("background") {
        p.bg = c;
        p.panel = c;
    }
    let lighter = get("lighter_background").or_else(|| get("selection"));
    if let Some(c) = lighter {
        p.field = c;
        p.button = c;
        p.track = c;
    }
    if let Some(c) = get("selection") {
        p.hover = c;
        p.selected = c;
        p.track = c;
    }
    if let Some(c) = get("muted") {
        p.track = c;
    }
    if let Some(c) = get("bright_foreground").or_else(|| get("foreground")) {
        p.text = c;
    }
    if let Some(c) = get("foreground") {
        p.dim = c;
    }
    if let Some(c) = get("dark_foreground") {
        p.faint = c;
    }
    if let Some(c) = get("accent") {
        p.accent = c;
        p.on_accent = readable_on(c, p.bg);
    }
    if let Some(c) = get("green") {
        p.green = c;
    }
    if let Some(c) = get("red") {
        p.red = c;
    }
    let defaults = Palette::fallback().task_colors;
    p.task_colors = [
        get("blue").unwrap_or(defaults[0]),
        get("orange").unwrap_or(defaults[1]),
        get("green").unwrap_or(defaults[2]),
        get("yellow")
            .or_else(|| get("bright_yellow"))
            .unwrap_or(defaults[3]),
        get("magenta")
            .or_else(|| get("bright_magenta"))
            .unwrap_or(defaults[4]),
        get("cyan")
            .or_else(|| get("bright_cyan"))
            .unwrap_or(defaults[5]),
    ];
}

#[cfg(target_os = "linux")]
fn parse_hex(raw: &str) -> Option<Color32> {
    let s = raw.trim().trim_matches('"').trim_start_matches('#');
    let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&s[range], 16).ok();
    match s.len() {
        6 => Some(rgb(parse(0..2)?, parse(2..4)?, parse(4..6)?)),
        8 => Some(Color32::from_rgba_unmultiplied(
            parse(0..2)?,
            parse(2..4)?,
            parse(4..6)?,
            parse(6..8)?,
        )),
        _ => None,
    }
}

/// Parse the subset of TOML used by colors.toml and shell.toml: `key = value`
/// (quoted or bare) under optional `[section]` headers, with trailing comments.
#[cfg(target_os = "linux")]
fn parse_values(text: &str) -> HashMap<String, String> {
    let mut section = String::new();
    let mut map = HashMap::new();
    for raw in text.lines() {
        let line = strip_comment(raw);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            if let Some(end) = rest.find(']') {
                section = rest[..end].trim().trim_matches('"').to_owned();
            }
            continue;
        }
        if let Some(eq) = line.find('=') {
            let key = line[..eq].trim().trim_matches('"');
            let value = parse_value(line[eq + 1..].trim());
            let full = if section.is_empty() {
                key.to_owned()
            } else {
                format!("{section}.{key}")
            };
            map.insert(full, value);
        }
    }
    map
}

/// Remove a trailing comment without eating a bare `#rrggbb` value.
#[cfg(target_os = "linux")]
fn strip_comment(raw: &str) -> &str {
    if raw.trim_start().starts_with('#') {
        return "";
    }
    let bytes = raw.as_bytes();
    let mut quote: Option<u8> = None;
    for i in 0..bytes.len() {
        let c = bytes[i];
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        if c == b'"' || c == b'\'' {
            quote = Some(c);
        } else if c == b'#' {
            let before = &raw[..i];
            match before.find('=') {
                Some(eq) if !before[eq + 1..].trim().is_empty() => return before,
                // Nothing after `=` yet: this `#` starts a bare colour value.
                _ => continue,
            }
        }
    }
    raw
}

#[cfg(target_os = "linux")]
fn parse_value(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_owned();
        }
    }
    if let Some(rest) = raw.strip_prefix('\'') {
        if let Some(end) = rest.find('\'') {
            return rest[..end].to_owned();
        }
    }
    raw.split_whitespace().next().unwrap_or("").to_owned()
}

#[cfg(target_os = "linux")]
fn channel_luminance(v: u8) -> f32 {
    let v = v as f32 / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(target_os = "linux")]
fn luminance(c: Color32) -> f32 {
    0.2126 * channel_luminance(c.r())
        + 0.7152 * channel_luminance(c.g())
        + 0.0722 * channel_luminance(c.b())
}

#[cfg(target_os = "linux")]
fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Pick the text colour with the most contrast when drawn on `background`.
#[cfg(target_os = "linux")]
fn readable_on(background: Color32, preferred_dark: Color32) -> Color32 {
    let white = Color32::WHITE;
    if contrast(background, preferred_dark) >= contrast(background, white) {
        preferred_dark
    } else {
        white
    }
}

/// Apply palette and text scale to the egui context. Safe to call on every
/// theme or language change.
pub fn apply(ctx: &egui::Context, p: &Palette) {
    let theme = if p.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(if p.dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });

    let mut style = (*ctx.style_of(theme)).clone();
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = p.card();
    visuals.window_stroke = egui::Stroke::new(1.0, p.border());
    visuals.window_corner_radius = egui::CornerRadius::same(14);
    visuals.window_shadow = egui::Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    visuals.menu_corner_radius = egui::CornerRadius::same(10);
    visuals.popup_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(70),
    };
    visuals.panel_fill = p.panel;
    visuals.override_text_color = Some(p.text);
    visuals.extreme_bg_color = p.field;
    visuals.faint_bg_color = p.field;
    visuals.selection.bg_fill = p.mix(p.card(), p.accent, 0.35);
    visuals.selection.stroke = egui::Stroke::new(1.0, p.text);
    visuals.hyperlink_color = p.accent;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);

    let widget_border = p.border();
    for (widget, fill, hover, border, fg) in [
        (
            &mut visuals.widgets.noninteractive,
            p.card(),
            p.card(),
            p.border(),
            p.dim,
        ),
        (
            &mut visuals.widgets.inactive,
            p.field,
            p.field,
            widget_border,
            p.text,
        ),
        (
            &mut visuals.widgets.hovered,
            p.hover,
            p.hover,
            p.mix(widget_border, p.accent, 0.45),
            p.text,
        ),
        (
            &mut visuals.widgets.active,
            p.selected,
            p.selected,
            p.mix(widget_border, p.accent, 0.65),
            p.text,
        ),
        (
            &mut visuals.widgets.open,
            p.selected,
            p.selected,
            p.mix(widget_border, p.accent, 0.65),
            p.text,
        ),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = hover;
        widget.bg_stroke = egui::Stroke::new(1.0, border);
        widget.fg_stroke = egui::Stroke::new(1.0, fg);
        widget.corner_radius = egui::CornerRadius::same(8);
    }
    style.visuals = visuals;

    let s = p.text_scale;
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(16.0 * s, FontFamily::Monospace),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(15.0 * s, FontFamily::Monospace),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(24.0 * s, FontFamily::Monospace),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(13.0 * s, FontFamily::Monospace),
    );
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 4.0);
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating_width = 4.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    ctx.set_style_of(theme, style);
}

/// Use a system monospace font when one is installed (Omarchy ships
/// JetBrainsMono Nerd Font), so box-drawing and glyphs render consistently.
pub fn install_fonts(ctx: &egui::Context) {
    #[cfg(target_os = "linux")]
    if let Some(bytes) = find_mono_font() {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "app-mono".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, "app-mono".to_owned());
        }
        ctx.set_fonts(fonts);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = ctx;
}

#[cfg(target_os = "linux")]
fn find_mono_font() -> Option<Vec<u8>> {
    let mut candidates = vec![
        PathBuf::from("/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/jetbrains-mono/JetBrainsMonoNerdFont-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/JetBrainsMonoNerdFont-Regular.ttf"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(home.join(".local/share/fonts/JetBrainsMonoNerdFont-Regular.ttf"));
    }
    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            return Some(bytes);
        }
    }
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "monospace"])
        .output()
        .ok()?;
    if out.status.success() {
        let path = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !path.is_empty() {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(bytes);
            }
        }
    }
    None
}

/// Watch the Omarchy theme and shell settings, sending a fresh palette on
/// every change. A theme switch replaces files and symlinks, so the watcher
/// is rebuilt after each batch of events.
#[cfg(target_os = "linux")]
pub fn watch(ctx: egui::Context) -> Option<std::sync::mpsc::Receiver<Palette>> {
    use notify::{RecursiveMode, Watcher};

    let (tx, rx) = std::sync::mpsc::channel();
    let (event_tx, event_rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        loop {
            let event_tx = event_tx.clone();
            let mut watcher =
                match notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                    if result.is_ok() {
                        let _ = event_tx.send(());
                    }
                }) {
                    Ok(w) => w,
                    Err(_) => break,
                };
            let mut watched = 0;
            for dir in watch_dirs() {
                if dir.is_dir() && watcher.watch(&dir, RecursiveMode::NonRecursive).is_ok() {
                    watched += 1;
                }
            }
            if watched == 0 {
                // Omarchy is not installed yet; nothing to follow.
                break;
            }
            if event_rx.recv().is_err() {
                break;
            }
            // Debounce bursts (a theme switch writes several files at once).
            std::thread::sleep(std::time::Duration::from_millis(120));
            while event_rx.try_recv().is_ok() {}
            if tx.send(load_omarchy()).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    Some(rx)
}

#[cfg(target_os = "linux")]
fn watch_dirs() -> Vec<PathBuf> {
    let state = state_home().join("omarchy");
    let current = state.join("current");
    vec![
        state,
        current.clone(),
        current.join("theme"),
        config_home().join("omarchy"),
    ]
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_bare_and_commented_colors() {
        let text = r##"
mode = "light" # picked by user
accent = "#7aa2f7" # blue
background = #1a1b26
foreground = '#c0caf5'
 "##;
        let v = parse_values(text);
        assert_eq!(v.get("mode").map(String::as_str), Some("light"));
        assert_eq!(
            parse_hex(v.get("accent").unwrap()),
            Some(rgb(0x7a, 0xa2, 0xf7))
        );
        assert_eq!(
            parse_hex(v.get("background").unwrap()),
            Some(rgb(0x1a, 0x1b, 0x26))
        );
        assert_eq!(
            parse_hex(v.get("foreground").unwrap()),
            Some(rgb(0xc0, 0xca, 0xf5))
        );
    }

    #[test]
    fn reads_sectioned_base_size() {
        let text = "[font]\nbase-size = 14 # bigger\n[other]\nbase-size = 3\n";
        let v = parse_values(text);
        assert_eq!(v.get("font.base-size").map(String::as_str), Some("14"));
        assert_eq!(v.get("other.base-size").map(String::as_str), Some("3"));
    }

    #[test]
    fn theme_values_build_palette() {
        let text = r##"
mode = "dark"
accent = "#7aa2f7"
background = "#1a1b26"
lighter_background = "#24283b"
foreground = "#a9b1d6"
bright_foreground = "#c0caf5"
dark_foreground = "#565f89"
selection = "#292e42"
muted = "#414868"
green = "#9ece6a"
red = "#f7768e"
blue = "#7aa2f7"
orange = "#ff9e64"
yellow = "#e0af68"
magenta = "#bb9af7"
cyan = "#7dcfff"
 "##;
        let mut p = Palette::fallback();
        apply_theme_values(&mut p, &parse_values(text));
        assert!(p.dark);
        assert_eq!(p.bg, rgb(0x1a, 0x1b, 0x26));
        assert_eq!(p.field, rgb(0x24, 0x28, 0x3b));
        assert_eq!(p.hover, rgb(0x29, 0x2e, 0x42));
        assert_eq!(p.text, rgb(0xc0, 0xca, 0xf5));
        assert_eq!(p.dim, rgb(0xa9, 0xb1, 0xd6));
        assert_eq!(p.accent, rgb(0x7a, 0xa2, 0xf7));
        assert_eq!(p.task_colors[2], rgb(0x9e, 0xce, 0x6a));
    }

    #[test]
    fn picks_readable_text_on_accent() {
        assert!(contrast(rgb(0x7a, 0xa2, 0xf7), rgb(0x1a, 0x1b, 0x26)) > 3.0);
        assert_eq!(
            readable_on(rgb(0x7a, 0xa2, 0xf7), rgb(0x1a, 0x1b, 0x26)),
            rgb(0x1a, 0x1b, 0x26)
        );
        assert_eq!(
            readable_on(rgb(0x11, 0x11, 0x11), rgb(0x1a, 0x1b, 0x26)),
            Color32::WHITE
        );
    }
}
