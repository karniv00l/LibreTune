//! The app's menus (File, Edit, View, Tools, Help), actions and shortcuts.
//!
//! Only app commands live here; the INI's menus are in the sidebar. On macOS
//! these are the system menu bar; on Windows and Linux the title bar shows
//! them (gpui-kit's `AppMenuBar` reads the same list). An action with no
//! handler yet is shown greyed out: that is how later milestones' commands
//! appear before they exist.

use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::*;

actions!(
    libretune,
    [
        // App
        Quit,
        About,
        OpenSettings,
        // File (M5 wires the project and tune commands). There is no Save:
        // every change is kept as it happens (PLAN.md, "Autosave and
        // history"); ⌘S adds a named checkpoint to the history instead.
        NewProject,
        OpenProject,
        CloseProject,
        AddCheckpoint,
        ShowHistory,
        LoadTune,
        ExportTune,
        BurnTune,
        CloseTab,
        // ECU (M5)
        Connect,
        Disconnect,
        // View
        ToggleSidebar,
        /// ⌘K or "/": the sidebar's search, until M9's command palette.
        SearchSidebar,
        SidebarOnLeft,
        SidebarOnRight,
        NextTab,
        PreviousTab,
        // View › Panes (#424)
        SplitRight,
        SplitDown,
        FocusNextPane,
        FocusPreviousPane,
        MoveTabToNextPane,
        MoveTabToPreviousPane,
        MergePanes,
        // Window (#425)
        Minimize,
        Zoom,
        CloseWindow,
        TextLarger,
        TextSmaller,
        TextReset,
        ToggleCompact,
        AppearanceSystem,
        AppearanceNight,
        AppearanceDay,
        // Help (M8)
        UserManual,
    ]
);

/// The action a shortcut runs, by its id in `libretune_core::hotkeys`.
/// `None` for shortcuts whose actions belong to a view (tables, from M2).
pub fn action_for(id: &str) -> Option<Box<dyn Action>> {
    Some(match id {
        "app.settings" => Box::new(OpenSettings),
        "app.new_project" => Box::new(NewProject),
        "app.load_tune" => Box::new(OpenProject),
        "app.checkpoint" => Box::new(AddCheckpoint),
        "app.export_tune" => Box::new(ExportTune),
        "app.burn" => Box::new(BurnTune),
        "app.connect" => Box::new(Connect),
        "app.disconnect" => Box::new(Disconnect),
        "app.quit" => Box::new(Quit),
        "view.search_sidebar" => Box::new(SearchSidebar),
        "view.toggle_sidebar" => Box::new(ToggleSidebar),
        "view.text_larger" => Box::new(TextLarger),
        "view.text_smaller" => Box::new(TextSmaller),
        "view.text_reset" => Box::new(TextReset),
        "tabs.close" => Box::new(CloseTab),
        "tabs.next" => Box::new(NextTab),
        "tabs.previous" => Box::new(PreviousTab),
        "panes.split_right" => Box::new(SplitRight),
        "panes.split_down" => Box::new(SplitDown),
        "panes.focus_next" => Box::new(FocusNextPane),
        "panes.focus_previous" => Box::new(FocusPreviousPane),
        "panes.move_tab_next" => Box::new(MoveTabToNextPane),
        "panes.move_tab_previous" => Box::new(MoveTabToPreviousPane),
        "window.close" => Box::new(CloseWindow),
        "window.minimize" => Box::new(Minimize),
        _ => return None,
    })
}

pub fn menus() -> Vec<Menu> {
    vec![
        Menu::new("LibreTune").items([
            MenuItem::action("About LibreTune", About),
            MenuItem::separator(),
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Quit LibreTune", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("New Project…", NewProject),
            MenuItem::action("Open Project…", OpenProject),
            MenuItem::action("Close Project", CloseProject),
            MenuItem::separator(),
            MenuItem::action("Add Checkpoint…", AddCheckpoint),
            MenuItem::action("History…", ShowHistory),
            MenuItem::separator(),
            MenuItem::action("Load Tune…", LoadTune),
            MenuItem::action("Export Tune…", ExportTune),
            MenuItem::separator(),
            MenuItem::action("Burn to ECU", BurnTune),
            MenuItem::separator(),
            MenuItem::action("Close Tab", CloseTab),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("View").items([
            MenuItem::action("Show/Hide Sidebar", ToggleSidebar),
            MenuItem::action("Search the Sidebar", SearchSidebar),
            MenuItem::action("Sidebar on the Left", SidebarOnLeft),
            MenuItem::action("Sidebar on the Right", SidebarOnRight),
            MenuItem::separator(),
            MenuItem::action("Next Tab", NextTab),
            MenuItem::action("Previous Tab", PreviousTab),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new("Panes").items([
                MenuItem::action("Split Right", SplitRight),
                MenuItem::action("Split Down", SplitDown),
                MenuItem::separator(),
                MenuItem::action("Focus Next Pane", FocusNextPane),
                MenuItem::action("Focus Previous Pane", FocusPreviousPane),
                MenuItem::action("Move Tab to Next Pane", MoveTabToNextPane),
                MenuItem::action("Move Tab to Previous Pane", MoveTabToPreviousPane),
                MenuItem::separator(),
                MenuItem::action("Merge All Panes", MergePanes),
            ])),
            MenuItem::separator(),
            MenuItem::action("Bigger Text", TextLarger),
            MenuItem::action("Smaller Text", TextSmaller),
            MenuItem::action("Default Text Size", TextReset),
            MenuItem::action("Compact Layout", ToggleCompact),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new("Appearance").items([
                MenuItem::action("Follow System", AppearanceSystem),
                MenuItem::action("Night", AppearanceNight),
                MenuItem::action("Day", AppearanceDay),
            ])),
        ]),
        Menu::new("ECU").items([
            MenuItem::action("Connect…", Connect),
            MenuItem::action("Disconnect", Disconnect),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
            MenuItem::separator(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Help").items([MenuItem::action("User Manual", UserManual)]),
    ]
}

#[cfg(test)]
mod tests {
    use super::{action_for, menus};
    use gpui_kit::{Keystroke, OperatingSystem};
    use libretune_core::hotkeys::{Scope, SHORTCUTS};

    #[test]
    fn every_app_shortcut_has_an_action_and_keys_gpui_reads() {
        for s in SHORTCUTS {
            assert_eq!(
                action_for(s.id).is_some(),
                s.scope == Scope::App,
                "{} has an action exactly when it works app-wide",
                s.id
            );
            for keys in s.defaults {
                for os in [OperatingSystem::Mac, OperatingSystem::Linux] {
                    for stroke in keys.split_whitespace() {
                        assert!(Keystroke::parse_with_os(stroke, os).is_ok(), "{keys:?}");
                    }
                }
            }
        }
        assert!(menus().iter().all(|m| !m.items.is_empty()));
    }
}
