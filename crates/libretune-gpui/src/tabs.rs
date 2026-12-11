//! The open tabs: what is open, which is active, and what closing does.

use crate::menu_tree::Kind;

/// What a tab shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Content {
    /// The live view (front-page gauges until M4's dashboard). Always open.
    Dashboard,
    /// Something from the sidebar: an INI dialog, table, curve, ...
    Ini {
        kind: Kind,
        target: String,
    },
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub content: Content,
    pub title: String,
}

impl Tab {
    pub fn closable(&self) -> bool {
        self.content != Content::Dashboard
    }
}

/// The tab strip. There is always at least the dashboard.
#[derive(Debug, Clone, PartialEq)]
pub struct Tabs {
    tabs: Vec<Tab>,
    active: usize,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            tabs: vec![Tab {
                content: Content::Dashboard,
                title: "Dashboard".into(),
            }],
            active: 0,
        }
    }
}

impl Tabs {
    pub fn all(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active]
    }

    /// Show `content`: switch to its tab if one is open, else open one after
    /// the active tab.
    pub fn open(&mut self, content: Content, title: impl Into<String>) {
        if let Some(i) = self.tabs.iter().position(|t| t.content == content) {
            self.active = i;
            return;
        }
        let at = self.active + 1;
        self.tabs.insert(
            at,
            Tab {
                content,
                title: title.into(),
            },
        );
        self.active = at;
    }

    pub fn activate(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
        }
    }

    /// Close tab `index`. The dashboard can't be closed. Closing the active
    /// tab activates its right neighbour, or its left one at the end.
    /// Returns whether a tab closed.
    pub fn close(&mut self, index: usize) -> bool {
        if !self.tabs.get(index).is_some_and(Tab::closable) {
            return false;
        }
        self.tabs.remove(index);
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        true
    }

    pub fn close_active(&mut self) -> bool {
        self.close(self.active)
    }

    /// Activate the next tab (`forward`) or the previous one, wrapping.
    pub fn cycle(&mut self, forward: bool) {
        let n = self.tabs.len();
        self.active = if forward {
            (self.active + 1) % n
        } else {
            (self.active + n - 1) % n
        };
    }

    /// Move tab `from` into slot `to` (as dragging it onto the tab at `to`
    /// does; `to` past the end moves it last). The active tab stays active.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() {
            return;
        }
        let to = to.min(self.tabs.len() - 1);
        if from == to {
            return;
        }
        let active = self.active().content.clone();
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = self
            .tabs
            .iter()
            .position(|t| t.content == active)
            .unwrap_or(0);
    }

    /// Drop every INI tab (a new INI was loaded); keeps the others.
    pub fn close_ini_tabs(&mut self) {
        let active = self.active().content.clone();
        self.tabs
            .retain(|t| !matches!(t.content, Content::Ini { .. }));
        self.active = self
            .tabs
            .iter()
            .position(|t| t.content == active)
            .unwrap_or(0);
    }
}

#[cfg(test)]
mod tests {
    use super::{Content, Tabs};
    use crate::menu_tree::Kind;

    fn ini(target: &str) -> Content {
        Content::Ini {
            kind: Kind::Dialog,
            target: target.into(),
        }
    }

    fn titles(tabs: &Tabs) -> Vec<&str> {
        tabs.all().iter().map(|t| t.title.as_str()).collect()
    }

    #[test]
    fn opening_adds_after_the_active_tab_or_switches_to_an_open_one() {
        let mut tabs = Tabs::default();
        tabs.open(ini("a"), "A");
        tabs.open(ini("b"), "B");
        tabs.activate(1);
        tabs.open(ini("c"), "C");
        assert_eq!(titles(&tabs), ["Dashboard", "A", "C", "B"]);
        assert_eq!(tabs.active().title, "C");
        tabs.open(ini("b"), "B again");
        assert_eq!(
            titles(&tabs),
            ["Dashboard", "A", "C", "B"],
            "not opened twice"
        );
        assert_eq!(tabs.active_index(), 3);
    }

    #[test]
    fn the_dashboard_never_closes() {
        let mut tabs = Tabs::default();
        assert!(!tabs.close_active());
        assert!(!tabs.close(7));
        assert_eq!(titles(&tabs), ["Dashboard"]);
    }

    #[test]
    fn closing_picks_a_neighbour() {
        let mut tabs = Tabs::default();
        for t in ["a", "b", "c"] {
            tabs.open(ini(t), t.to_uppercase());
        }
        tabs.activate(2);
        assert!(tabs.close_active());
        assert_eq!(tabs.active().title, "C", "right neighbour");
        assert!(tabs.close_active());
        assert_eq!(tabs.active().title, "A", "left one at the end");
        tabs.open(ini("x"), "X");
        tabs.activate(2);
        assert!(tabs.close(1));
        assert_eq!(
            tabs.active().title,
            "X",
            "closing a tab left of the active one keeps it active"
        );
    }

    #[test]
    fn cycling_wraps_both_ways() {
        let mut tabs = Tabs::default();
        tabs.open(ini("a"), "A");
        tabs.cycle(true);
        assert_eq!(tabs.active_index(), 0);
        tabs.cycle(false);
        assert_eq!(tabs.active_index(), 1);
        tabs.activate(99);
        assert_eq!(tabs.active_index(), 1, "out of range is ignored");
    }

    #[test]
    fn dragging_a_tab_takes_the_target_slot_and_keeps_the_active_tab() {
        let mut tabs = Tabs::default();
        for t in ["a", "b", "c"] {
            tabs.open(ini(t), t.to_uppercase());
        }
        tabs.activate(1);
        tabs.move_tab(1, 3);
        assert_eq!(
            titles(&tabs),
            ["Dashboard", "B", "C", "A"],
            "rightwards: after the target"
        );
        assert_eq!(tabs.active().title, "A");
        tabs.move_tab(3, 0);
        assert_eq!(
            titles(&tabs),
            ["A", "Dashboard", "B", "C"],
            "leftwards: before the target"
        );
        assert_eq!(tabs.active_index(), 0);
        tabs.move_tab(0, 99);
        assert_eq!(
            titles(&tabs),
            ["Dashboard", "B", "C", "A"],
            "past the end: last"
        );
        tabs.move_tab(9, 0);
        tabs.move_tab(2, 2);
        assert_eq!(
            titles(&tabs),
            ["Dashboard", "B", "C", "A"],
            "out of range or in place: nothing"
        );
        assert_eq!(tabs.active().title, "A");
    }

    #[test]
    fn a_new_ini_closes_its_tabs_and_keeps_the_rest() {
        let mut tabs = Tabs::default();
        tabs.open(ini("a"), "A");
        tabs.open(Content::Settings, "Settings");
        tabs.open(ini("b"), "B");
        tabs.activate(2);
        tabs.close_ini_tabs();
        assert_eq!(titles(&tabs), ["Dashboard", "Settings"]);
        assert_eq!(tabs.active().title, "Settings");
        tabs.open(ini("c"), "C");
        tabs.close_ini_tabs();
        assert_eq!(tabs.active().title, "Dashboard");
    }
}
