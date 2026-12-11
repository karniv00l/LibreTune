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

/// `primary!("q", Quit)`: ⌘Q on macOS, Ctrl+Q elsewhere.
macro_rules! primary {
    ($keys:literal, $action:expr) => {
        if cfg!(target_os = "macos") {
            KeyBinding::new(concat!("cmd-", $keys), $action, None)
        } else {
            KeyBinding::new(concat!("ctrl-", $keys), $action, None)
        }
    };
}

pub fn key_bindings() -> Vec<KeyBinding> {
    let mut bindings = vec![
        primary!("q", Quit),
        primary!(",", OpenSettings),
        primary!("n", NewProject),
        primary!("o", OpenProject),
        primary!("s", AddCheckpoint),
        primary!("shift-s", ExportTune),
        primary!("b", BurnTune),
        // ⌘W closes a tab, never the window (#425); ⇧⌘W closes the window.
        primary!("w", CloseTab),
        primary!("shift-w", CloseWindow),
        primary!("m", Minimize),
        primary!("alt-\\", SplitRight),
        primary!("alt--", SplitDown),
        primary!("alt-right", FocusNextPane),
        primary!("alt-left", FocusPreviousPane),
        primary!("alt-shift-right", MoveTabToNextPane),
        primary!("alt-shift-left", MoveTabToPreviousPane),
        primary!("shift-c", Connect),
        primary!("shift-d", Disconnect),
        primary!("\\", ToggleSidebar),
        primary!("k", SearchSidebar),
        // "/" only when not typing in a text box.
        KeyBinding::new("/", SearchSidebar, Some("Workspace && !Input")),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        primary!("=", TextLarger),
        primary!("shift-=", TextLarger),
        primary!("-", TextSmaller),
        primary!("0", TextReset),
    ];
    // macOS's own show/hide-sidebar shortcut (Finder, Mail, Notes).
    if cfg!(target_os = "macos") {
        bindings.push(KeyBinding::new("ctrl-cmd-s", ToggleSidebar, None));
    }
    bindings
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
    use super::{key_bindings, menus};

    #[test]
    fn every_shortcut_parses_and_every_menu_has_items() {
        // KeyBinding::new panics on a keystroke gpui can't read.
        assert!(key_bindings().len() > 10);
        assert!(menus().iter().all(|m| !m.items.is_empty()));
    }
}
