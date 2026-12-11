//! LibreTune's look, from the design system in `docs/gpui/lt.css`.
//!
//! `lt.css` is the source of truth: the palettes here are its tokens, and a
//! test fails when the two drift apart. A palette is turned into a gpui-kit
//! theme (so its own components pick it up) and also kept as a global for
//! LibreTune's own views, which need tokens gpui-kit has no slot for
//! (heatmap ramps, chart series, cell text).

use std::rc::Rc;

use gpui_kit::component::theme::{Theme, ThemeConfig, ThemeMode, ThemeSet};
use gpui_kit::{App, Global, Hsla, Rgba};

/// One palette of the design system: every colour token of an `lt.css`
/// block, as `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: &'static str,
    pub chrome: &'static str,
    pub panel: &'static str,
    pub raised: &'static str,
    pub overlay: &'static str,
    pub border: &'static str,
    pub border_strong: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub faint: &'static str,
    pub on_accent: &'static str,
    pub accent: &'static str,
    pub accent_hover: &'static str,
    pub ok: &'static str,
    pub warn: &'static str,
    pub danger: &'static str,
    /// Low → high heatmap ramp.
    pub heat: [&'static str; 8],
    /// Below → above average (diverging) ramp.
    pub div: [&'static str; 8],
    pub series: [&'static str; 6],
    pub cell_text: &'static str,
    pub live_ring: &'static str,
    /// Opacity of the accent / meaning tints (`--accent-tint` etc.).
    pub tint_alpha: f32,
    pub dark: bool,
}

/// Graphite, night: the default (`.lt`).
pub const GRAPHITE_NIGHT: Palette = Palette {
    bg: "#0e1012",
    chrome: "#131518",
    panel: "#16191c",
    raised: "#1d2125",
    overlay: "#20252a",
    border: "#272c32",
    border_strong: "#3a414a",
    text: "#e7e9ec",
    muted: "#9ba2ac",
    faint: "#717a85",
    on_accent: "#0a1424",
    accent: "#5b9cff",
    accent_hover: "#7aafff",
    ok: "#46b882",
    warn: "#e3a64a",
    danger: "#e5604f",
    heat: [
        "#1c2a3a", "#1d3644", "#1f4249", "#2a4f48", "#3f5a43", "#5a6040", "#77613d", "#8f5a3a",
    ],
    div: [
        "#1f3f6e", "#24456f", "#273f5c", "#1d2633", "#2a2620", "#5b4126", "#7a4c22", "#94541f",
    ],
    series: ["#5b9cff", "#e3a64a", "#46b882", "#c38bf0", "#ef7a8e", "#5cc6d0"],
    cell_text: "#f2f4f6",
    live_ring: "#ffffff",
    tint_alpha: 0.16,
    dark: true,
};

/// Graphite, day (`.lt.day`).
pub const GRAPHITE_DAY: Palette = Palette {
    bg: "#eef0f3",
    chrome: "#f6f7f9",
    panel: "#ffffff",
    raised: "#f2f4f6",
    overlay: "#ffffff",
    border: "#dde1e6",
    border_strong: "#c5ccd4",
    text: "#15181c",
    muted: "#56606c",
    faint: "#6f7984",
    on_accent: "#ffffff",
    accent: "#2f6fe4",
    accent_hover: "#2a62cc",
    ok: "#1f9a63",
    warn: "#a86f16",
    danger: "#c8432f",
    heat: [
        "#e8eef6", "#e2eef0", "#e4efe3", "#eef0dc", "#f5ecd3", "#f7e2c4", "#f5d3b0", "#f0c39d",
    ],
    div: [
        "#cfe0f7", "#dbe7f6", "#e7eef6", "#f1f2f4", "#f6efe4", "#f4dfc2", "#f0cc9f", "#eab67c",
    ],
    series: ["#2f6fe4", "#b4740f", "#1f9a63", "#8d4fd1", "#cc3f5c", "#178f9a"],
    cell_text: "#1b1f24",
    live_ring: "#15181c",
    tint_alpha: 0.12,
    dark: false,
};

impl Palette {
    /// Every colour token with its `lt.css` name (without the leading `--`).
    #[cfg(test)]
    pub fn tokens(&self) -> Vec<(String, &'static str)> {
        let mut out: Vec<(String, &'static str)> = [
            ("bg", self.bg),
            ("chrome", self.chrome),
            ("panel", self.panel),
            ("raised", self.raised),
            ("overlay", self.overlay),
            ("border", self.border),
            ("border-strong", self.border_strong),
            ("text", self.text),
            ("muted", self.muted),
            ("faint", self.faint),
            ("on-accent", self.on_accent),
            ("accent", self.accent),
            ("accent-hover", self.accent_hover),
            ("ok", self.ok),
            ("warn", self.warn),
            ("danger", self.danger),
            ("cell-text", self.cell_text),
            ("live-ring", self.live_ring),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        out.extend(self.heat.iter().enumerate().map(|(i, v)| (format!("heat-{i}"), *v)));
        out.extend(self.div.iter().enumerate().map(|(i, v)| (format!("div-{i}"), *v)));
        out.extend(self.series.iter().enumerate().map(|(i, v)| (format!("series-{}", i + 1), *v)));
        out
    }

    /// A token as a GPUI colour.
    pub fn color(hex: &str) -> Hsla {
        rgba_from_hex(hex).into()
    }

    /// `hex` at the palette's tint opacity, as `#rrggbbaa`.
    fn tint(&self, hex: &str) -> String {
        with_alpha(hex, self.tint_alpha)
    }

    /// Text drawn on a meaning colour (ok / warn / danger backgrounds).
    fn on_meaning(&self) -> &'static str {
        if self.dark {
            self.bg
        } else {
            "#ffffff"
        }
    }

    /// This palette as a gpui-kit theme, so gpui-kit's own components
    /// (buttons, inputs, lists, tabs, menus...) draw with it.
    pub fn theme_config(&self, name: &str) -> ThemeConfig {
        let p = self;
        let pairs: Vec<(&str, String)> = vec![
            ("background", p.bg.to_string()),
            ("foreground", p.text.to_string()),
            ("border", p.border.to_string()),
            ("window.border", p.border.to_string()),
            ("overlay", (if p.dark { "#0000008c" } else { "#0f172a4d"}).to_string()),
            ("caret", p.text.to_string()),
            ("ring", p.accent.to_string()),
            ("selection.background", with_alpha(p.accent, 0.32)),
            ("accent.background", p.raised.to_string()),
            ("accent.foreground", p.text.to_string()),
            ("muted.background", p.raised.to_string()),
            ("muted.foreground", p.muted.to_string()),
            ("primary.background", p.accent.to_string()),
            ("primary.hover.background", p.accent_hover.to_string()),
            ("primary.active.background", p.accent_hover.to_string()),
            ("primary.foreground", p.on_accent.to_string()),
            ("secondary.background", p.raised.to_string()),
            ("secondary.hover.background", p.overlay.to_string()),
            ("secondary.active.background", p.overlay.to_string()),
            ("secondary.foreground", p.text.to_string()),
            ("popover.background", p.overlay.to_string()),
            ("popover.foreground", p.text.to_string()),
            ("input.border", p.border_strong.to_string()),
            ("danger.background", p.danger.to_string()),
            ("danger.foreground", p.on_meaning().to_string()),
            ("success.background", p.ok.to_string()),
            ("success.foreground", p.on_meaning().to_string()),
            ("warning.background", p.warn.to_string()),
            ("warning.foreground", p.on_meaning().to_string()),
            ("info.background", p.accent.to_string()),
            ("info.foreground", p.on_accent.to_string()),
            ("sidebar.background", p.chrome.to_string()),
            ("sidebar.foreground", p.text.to_string()),
            ("sidebar.border", p.border.to_string()),
            ("sidebar.accent.background", p.raised.to_string()),
            ("sidebar.accent.foreground", p.text.to_string()),
            ("sidebar.primary.background", p.accent.to_string()),
            ("sidebar.primary.foreground", p.on_accent.to_string()),
            ("title_bar.background", p.chrome.to_string()),
            ("title_bar.border", p.border.to_string()),
            ("status_bar.background", p.chrome.to_string()),
            ("status_bar.border", p.border.to_string()),
            ("tab_bar.background", p.chrome.to_string()),
            ("tab_bar.segmented.background", p.raised.to_string()),
            ("tab.background", p.chrome.to_string()),
            ("tab.foreground", p.muted.to_string()),
            ("tab.active.background", p.panel.to_string()),
            ("tab.active.foreground", p.text.to_string()),
            ("list.background", p.panel.to_string()),
            ("list.even.background", p.panel.to_string()),
            ("list.head.background", p.chrome.to_string()),
            ("list.hover.background", p.raised.to_string()),
            ("list.active.background", p.tint(p.accent)),
            ("list.active.border", p.accent.to_string()),
            ("list.highlight.foreground", p.accent.to_string()),
            ("table.background", p.panel.to_string()),
            ("table.head.foreground", p.muted.to_string()),
            ("table.row.border", p.border.to_string()),
            ("group_box.background", p.panel.to_string()),
            ("group_box.foreground", p.text.to_string()),
            ("accordion.background", p.panel.to_string()),
            ("description_list_label.background", p.chrome.to_string()),
            ("description_list_label.foreground", p.muted.to_string()),
            ("link", p.accent.to_string()),
            ("link.hover", p.accent_hover.to_string()),
            ("link.active", p.accent.to_string()),
            ("drag_border", p.accent.to_string()),
            ("drop_target.background", p.tint(p.accent)),
            ("progress_bar.background", p.accent.to_string()),
            ("slider.bar.background", p.accent.to_string()),
            ("slider.thumb.background", "#ffffff".to_string()),
            ("switch.background", p.raised.to_string()),
            ("skeleton.background", p.raised.to_string()),
            ("scrollbar.background", "#00000000".to_string()),
            ("scrollbar.thumb.background", p.border_strong.to_string()),
            ("scrollbar.thumb.hover.background", p.faint.to_string()),
            ("chart.1", p.series[0].to_string()),
            ("chart.2", p.series[1].to_string()),
            ("chart.3", p.series[2].to_string()),
            ("chart.4", p.series[3].to_string()),
            ("chart.5", p.series[4].to_string()),
            ("chart.grid", p.border.to_string()),
            ("chart.bullish", p.ok.to_string()),
            ("chart.bearish", p.danger.to_string()),
        ];
        let colors: serde_json::Map<String, serde_json::Value> =
            pairs.into_iter().map(|(k, v)| (k.to_string(), v.into())).collect();
        let set = serde_json::json!({
            "name": "LibreTune",
            "themes": [{
                "name": name,
                "mode": if p.dark { "dark" } else { "light" },
                "font.size": text::BODY,
                "mono_font.size": 13,
                "radius": 6,
                "radius.lg": 8,
                "colors": colors,
            }],
        });
        let mut set: ThemeSet =
            serde_json::from_value(set).expect("the generated theme matches gpui-kit's schema");
        set.themes.remove(0)
    }
}

/// Text sizes in pixels, from `lt.css` (`--fs-body`, `.t-label`, ...).
/// Use these, not gpui's rem helpers (`text_xs` is 12 px: too small).
pub mod text {
    /// Body text and controls (`--fs-body`).
    pub const BODY: f32 = 14.0;
    /// Field and readout labels (`.t-label`).
    pub const LABEL: f32 = 13.0;
    /// Captions, status bar, hints (`.t-caption`).
    pub const CAPTION: f32 = 12.5;
    /// Panel titles (`.t-title`).
    pub const TITLE: f32 = 15.0;
}

/// The palette LibreTune's own views draw with. Set by [`install`].
#[derive(Debug, Clone, Copy)]
pub struct Lt {
    pub palette: Palette,
}

impl Global for Lt {}

impl Lt {
    pub fn get(cx: &App) -> &Palette {
        &cx.global::<Lt>().palette
    }
}

/// Night or day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Night,
    Day,
}

/// Install the Graphite theme in `appearance`: gpui-kit's theme for its
/// components, and [`Lt`] for LibreTune's own views.
pub fn install(appearance: Appearance, cx: &mut App) {
    let night = Rc::new(GRAPHITE_NIGHT.theme_config("Graphite Night"));
    let day = Rc::new(GRAPHITE_DAY.theme_config("Graphite Day"));
    Theme::update(cx, |theme| {
        theme.dark_theme = night;
        theme.light_theme = day;
    });
    let (mode, palette) = match appearance {
        Appearance::Night => (ThemeMode::Dark, GRAPHITE_NIGHT),
        Appearance::Day => (ThemeMode::Light, GRAPHITE_DAY),
    };
    cx.set_global(Lt { palette });
    Theme::change(mode, None, cx);
}

fn rgba_from_hex(hex: &str) -> Rgba {
    let h = hex.trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
    Rgba {
        r: byte(0),
        g: byte(2),
        b: byte(4),
        a: if h.len() >= 8 { byte(6) } else { 1.0 },
    }
}

fn with_alpha(hex: &str, alpha: f32) -> String {
    format!("{}{:02x}", &hex[..7], (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// The `#rrggbb` tokens of the CSS block that starts with `selector{`.
    fn css_block(css: &str, selector: &str) -> HashMap<String, String> {
        let start = css.find(&format!("{selector}{{")).expect("block present");
        let body = &css[start..start + css[start..].find('}').unwrap()];
        body.split(';')
            .filter_map(|decl| {
                let (name, value) = decl.split_once(':')?;
                let name = name.trim().rsplit("--").next()?.to_string();
                let value = value.trim();
                (decl.contains("--") && value.len() == 7 && value.starts_with('#'))
                    .then(|| (name, value.to_string()))
            })
            .collect()
    }

    fn assert_matches_css(palette: &Palette, selector: &str) {
        let css = include_str!("../../../docs/gpui/lt.css");
        let tokens = css_block(css, selector);
        let ours: HashMap<String, String> =
            palette.tokens().into_iter().map(|(k, v)| (k, v.to_string())).collect();
        for (name, value) in &tokens {
            assert_eq!(ours.get(name), Some(value), "--{name} in `{selector}` differs from lt.css");
        }
        for name in ours.keys() {
            assert!(tokens.contains_key(name), "--{name} is not in `{selector}` of lt.css");
        }
    }

    #[test]
    fn night_palette_is_lt_css() {
        assert_matches_css(&GRAPHITE_NIGHT, ".lt");
    }

    #[test]
    fn day_palette_is_lt_css() {
        assert_matches_css(&GRAPHITE_DAY, ".lt.day");
    }

    #[test]
    fn palettes_become_valid_gpui_kit_themes() {
        let night = GRAPHITE_NIGHT.theme_config("n");
        let day = GRAPHITE_DAY.theme_config("d");
        assert!(night.mode.is_dark());
        assert!(!day.mode.is_dark());
        assert_eq!(night.font_size, Some(text::BODY));
    }

    /// `property` (e.g. `font-size`) of the rule or token `selector` in lt.css, in px.
    fn css_px(selector: &str, property: &str) -> f32 {
        let css = include_str!("../../../docs/gpui/lt.css");
        let start = css.find(selector).unwrap_or_else(|| panic!("{selector} in lt.css"));
        let rest = &css[start..];
        let at = rest.find(&format!("{property}:")).unwrap() + property.len() + 1;
        rest[at..rest[at..].find("px").unwrap() + at].trim().parse().unwrap()
    }

    #[test]
    fn text_sizes_are_lt_css() {
        assert_eq!(text::BODY, css_px("--fs-body:", "--fs-body"));
        assert_eq!(text::LABEL, css_px(".t-label{", "font-size"));
        assert_eq!(text::CAPTION, css_px(".t-caption{", "font-size"));
        assert_eq!(text::TITLE, css_px(".t-title{", "font-size"));
    }

    #[test]
    fn hex_with_alpha() {
        assert_eq!(with_alpha("#5b9cff", 0.16), "#5b9cff29");
        let c = rgba_from_hex("#ff000080");
        assert_eq!((c.r, c.g, c.b), (1.0, 0.0, 0.0));
        assert!((c.a - 0.5).abs() < 0.01);
    }
}
