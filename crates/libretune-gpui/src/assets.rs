//! Icons: gpui-kit's own set, plus the few Lucide icons LibreTune adds
//! (`assets/icons`, ISC-licensed: `assets/LICENSE-LUCIDE`).

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

/// Icons LibreTune adds to gpui-kit's set, by asset path.
const EXTRA: &[(&str, &[u8])] = &[
    (
        "icons/table-2.svg",
        include_bytes!("../assets/icons/table-2.svg"),
    ),
    (
        "icons/spline.svg",
        include_bytes!("../assets/icons/spline.svg"),
    ),
    (
        "icons/sliders-horizontal.svg",
        include_bytes!("../assets/icons/sliders-horizontal.svg"),
    ),
    (
        "icons/gauge.svg",
        include_bytes!("../assets/icons/gauge.svg"),
    ),
    (
        "icons/circle-question-mark.svg",
        include_bytes!("../assets/icons/circle-question-mark.svg"),
    ),
    (
        "icons/flame.svg",
        include_bytes!("../assets/icons/flame.svg"),
    ),
    ("icons/save.svg", include_bytes!("../assets/icons/save.svg")),
];

/// Icon paths for the views (`Icon::empty().path(...)`).
pub mod icon {
    pub const TABLE: &str = "icons/table-2.svg";
    pub const CURVE: &str = "icons/spline.svg";
    pub const DIALOG: &str = "icons/sliders-horizontal.svg";
    pub const GAUGE: &str = "icons/gauge.svg";
    pub const HELP: &str = "icons/circle-question-mark.svg";
    pub const BURN: &str = "icons/flame.svg";
    pub const SAVE: &str = "icons/save.svg";
    // From gpui-kit's own set.
    pub const FOLDER: &str = "icons/folder.svg";
    pub const DASHBOARD: &str = "icons/layout-dashboard.svg";
    pub const SETTINGS: &str = "icons/settings.svg";
    pub const SIDEBAR: &str = "icons/panel-left.svg";
    pub const CLOSE: &str = "icons/close.svg";
}

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match EXTRA.iter().find(|(p, _)| *p == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut all = gpui_kit::assets::Assets.list(path)?;
        all.extend(
            EXTRA
                .iter()
                .filter(|(p, _)| p.starts_with(path))
                .map(|(p, _)| SharedString::from(*p)),
        );
        all.sort();
        all.dedup();
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::{icon, AppAssets};
    use gpui_kit::AssetSource;

    #[test]
    fn every_icon_the_views_use_loads() {
        for path in [
            icon::TABLE,
            icon::CURVE,
            icon::DIALOG,
            icon::GAUGE,
            icon::HELP,
            icon::BURN,
            icon::SAVE,
            icon::FOLDER,
            icon::DASHBOARD,
            icon::SETTINGS,
            icon::SIDEBAR,
            icon::CLOSE,
        ] {
            let svg = AppAssets
                .load(path)
                .unwrap()
                .unwrap_or_else(|| panic!("{path} missing"));
            assert!(svg.starts_with(b"<svg"), "{path} is an SVG");
        }
        assert!(
            AppAssets.load("icons/no-such-icon.svg").is_err(),
            "a missing icon is an error, as in gpui-kit"
        );
        assert!(AppAssets
            .list("icons/")
            .unwrap()
            .iter()
            .any(|p| p.as_ref() == icon::TABLE));
    }
}
