//! The units values are shown in (Settings › Units), saved in `units.json`
//! beside the appearance. The conversions themselves are in core
//! (`libretune_core::display_units`); this only keeps the choice.

use std::path::{Path, PathBuf};

use gpui_kit::{App, Global};
use libretune_core::display_units::UnitPrefs;

use crate::look::AppData;

/// The user's units, app-wide.
#[derive(Debug, Clone, Copy, Default)]
pub struct Units(pub UnitPrefs);

impl Global for Units {}

impl Units {
    pub fn get(cx: &App) -> UnitPrefs {
        cx.try_global::<Units>().map(|u| u.0).unwrap_or_default()
    }
}

fn path(app_data: &Path) -> PathBuf {
    app_data.join("units.json")
}

/// The saved units, or metric when there are none or they can't be read.
pub fn load(app_data: &Path) -> UnitPrefs {
    std::fs::read_to_string(path(app_data))
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

pub fn save(prefs: &UnitPrefs, app_data: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(app_data)?;
    let json = serde_json::to_string_pretty(prefs).expect("units always serialize");
    std::fs::write(path(app_data), json)
}

/// Change the units, save them, and redraw. Saving is best-effort: units
/// that can't be written still apply for this session.
pub fn change(cx: &mut App, edit: impl FnOnce(&mut UnitPrefs)) {
    let mut prefs = Units::get(cx);
    edit(&mut prefs);
    if prefs == Units::get(cx) {
        return;
    }
    if let Some(AppData(dir)) = cx.try_global::<AppData>() {
        if let Err(e) = save(&prefs, dir) {
            eprintln!("could not save the units: {e}");
        }
    }
    cx.set_global(Units(prefs));
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;
    use libretune_core::display_units::{Mixture, Pressure};

    #[test]
    fn units_round_trip_and_default_to_metric() {
        let dir = std::env::temp_dir().join(format!("lt-units-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir), UnitPrefs::metric());
        let prefs = UnitPrefs {
            pressure: Pressure::Bar,
            mixture: Mixture::Lambda,
            ..UnitPrefs::imperial()
        };
        save(&prefs, &dir).unwrap();
        assert_eq!(load(&dir), prefs);
        std::fs::write(path(&dir), "{not json").unwrap();
        assert_eq!(load(&dir), UnitPrefs::metric());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
