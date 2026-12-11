//! The window's layout: the sidebar's width and visibility (saved as
//! `layout.json` beside `appearance.json`), and which title-bar items keep
//! their labels at a given window width.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The canvas's sidebar width.
pub const SIDEBAR_DEFAULT: f32 = 240.0;
pub const SIDEBAR_MIN: f32 = 180.0;
pub const SIDEBAR_MAX: f32 = 420.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub sidebar_width: f32,
    pub sidebar_visible: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            sidebar_width: SIDEBAR_DEFAULT,
            sidebar_visible: true,
        }
    }
}

impl Layout {
    pub fn path(app_data: &Path) -> PathBuf {
        app_data.join("layout.json")
    }

    /// The saved layout, or the default when there is none or it can't be
    /// read. A width out of range is brought back in.
    pub fn load(app_data: &Path) -> Self {
        let mut layout: Self = std::fs::read_to_string(Self::path(app_data))
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        layout.sidebar_width = clamp_sidebar(layout.sidebar_width);
        layout
    }

    pub fn save(&self, app_data: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(app_data)?;
        let json = serde_json::to_string_pretty(self).expect("a Layout always serializes");
        std::fs::write(Self::path(app_data), json)
    }
}

/// A sidebar width the user can drag to; not-a-number gives the default.
pub fn clamp_sidebar(width: f32) -> f32 {
    if width.is_nan() {
        SIDEBAR_DEFAULT
    } else {
        width.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
    }
}

/// Which title-bar items show their text at a window width. As the window
/// narrows, text goes in this order: the command search's prompt, the
/// Dashboard/AutoTune/Log labels, the connection pill's text, the Save/Burn
/// labels, then the ECU signature and the undo/redo pair. Icons stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleFit {
    pub search_prompt: bool,
    pub view_labels: bool,
    pub file_labels: bool,
    pub pill_text: bool,
    pub signature: bool,
    pub history: bool,
}

/// Window widths (px) below which each step of [`TitleFit`] applies, at the
/// default text size: what the M1 title bar measured to need at each step,
/// plus about 20 px.
const FIT_STEPS: [f32; 5] = [1180.0, 1025.0, 850.0, 720.0, 650.0];

pub fn title_fit(window_width: f32, text_scale: f32) -> TitleFit {
    // Larger text takes more room, so each step comes at a wider window.
    let at = |step: usize| window_width >= FIT_STEPS[step] * text_scale.max(1.0);
    TitleFit {
        search_prompt: at(0),
        view_labels: at(1),
        pill_text: at(2),
        file_labels: at(3),
        signature: at(4),
        history: at(4),
    }
}

#[cfg(test)]
mod tests {
    use super::{clamp_sidebar, title_fit, Layout, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN};

    #[test]
    fn the_sidebar_width_stays_in_range() {
        assert_eq!(clamp_sidebar(100.0), SIDEBAR_MIN);
        assert_eq!(clamp_sidebar(9000.0), SIDEBAR_MAX);
        assert_eq!(clamp_sidebar(300.0), 300.0);
        assert_eq!(clamp_sidebar(f32::NAN), SIDEBAR_DEFAULT);
    }

    #[test]
    fn a_layout_survives_a_save_and_load() {
        let dir = std::env::temp_dir().join(format!("lt-layout-{}", std::process::id()));
        assert_eq!(Layout::load(&dir), Layout::default());
        let layout = Layout {
            sidebar_width: 312.0,
            sidebar_visible: false,
        };
        layout.save(&dir).unwrap();
        assert_eq!(Layout::load(&dir), layout);
        std::fs::write(Layout::path(&dir), r#"{"sidebar_width": 5000}"#).unwrap();
        let loaded = Layout::load(&dir);
        assert_eq!(
            (loaded.sidebar_width, loaded.sidebar_visible),
            (SIDEBAR_MAX, true)
        );
        std::fs::write(Layout::path(&dir), "not json").unwrap();
        assert_eq!(Layout::load(&dir), Layout::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn title_text_goes_step_by_step_as_the_window_narrows() {
        let wide = title_fit(1440.0, 1.0);
        assert!(
            wide.search_prompt
                && wide.view_labels
                && wide.file_labels
                && wide.signature
                && wide.history
        );
        let count = |w: f32| {
            let f = title_fit(w, 1.0);
            [
                f.search_prompt,
                f.view_labels,
                f.file_labels,
                f.pill_text,
                f.signature,
                f.history,
            ]
            .iter()
            .filter(|on| **on)
            .count()
        };
        let mut last = usize::MAX;
        for width in (700..=1500).rev().step_by(20) {
            let now = count(width as f32);
            assert!(
                now <= last,
                "nothing comes back as the window narrows ({width} px)"
            );
            last = now;
        }
        assert_eq!(count(600.0), 0, "a very narrow window shows icons only");
        let min_window = title_fit(720.0, 1.0);
        assert!(min_window.file_labels && min_window.history && !min_window.pill_text);
        assert!(!title_fit(1100.0, 1.0).search_prompt);
        assert!(title_fit(1100.0, 1.0).view_labels);
        assert!(
            !title_fit(1250.0, 1.2).search_prompt,
            "larger text narrows earlier"
        );
        assert!(
            title_fit(1250.0, 0.93).search_prompt,
            "smaller text never widens the steps"
        );
    }
}
