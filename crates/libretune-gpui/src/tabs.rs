//! The open tabs of one pane: what is open, which is active, and what
//! closing does. [`crate::panes`] arranges several of these side by side.

use serde::{Deserialize, Serialize};

use crate::menu_tree::Kind;

/// What a tab shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Content {
    /// The live view (front-page gauges until M4's dashboard). Always open.
    Dashboard,
    /// Something from the sidebar: an INI dialog, table, curve, ...
    Ini { kind: Kind, target: String },
    /// A tool from the Tools menu, by its id in `libretune_core::tools_menu`.
    Tool { id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    pub content: Content,
    pub title: String,
}

impl Tab {
    pub fn closable(&self) -> bool {
        self.content != Content::Dashboard
    }
}

/// One pane's tab strip. The first pane starts with the dashboard; a pane
/// made by splitting may be empty until something is opened or dropped in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    pub fn empty() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
        }
    }

    pub fn all(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn position(&self, content: &Content) -> Option<usize> {
        self.tabs.iter().position(|t| &t.content == content)
    }

    /// Show `content`: switch to its tab if one is open, else open one after
    /// the active tab.
    pub fn open(&mut self, content: Content, title: impl Into<String>) {
        if let Some(i) = self.position(&content) {
            self.active = i;
            return;
        }
        let at = if self.tabs.is_empty() {
            0
        } else {
            self.active + 1
        };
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
        self.remove(index);
        true
    }

    /// Take tab `index` out (closable or not), to put it in another pane.
    pub fn take(&mut self, index: usize) -> Option<Tab> {
        (index < self.tabs.len()).then(|| self.remove(index))
    }

    /// Put `tab` in at `index` (past the end: last) and make it active.
    pub fn insert(&mut self, index: usize, tab: Tab) {
        let at = index.min(self.tabs.len());
        self.tabs.insert(at, tab);
        self.active = at;
    }

    /// Remove tab `index`; if it was active, its right neighbour (or its left
    /// one at the end) becomes active.
    fn remove(&mut self, index: usize) -> Tab {
        let tab = self.tabs.remove(index);
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self
                .active
                .saturating_sub(1)
                .min(self.tabs.len().saturating_sub(1));
        }
        tab
    }

    /// Activate the next tab (`forward`) or the previous one, wrapping.
    pub fn cycle(&mut self, forward: bool) {
        let n = self.tabs.len();
        if n == 0 {
            return;
        }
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
        let active = self.tabs[self.active].content.clone();
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = self
            .tabs
            .iter()
            .position(|t| t.content == active)
            .unwrap_or(0);
    }

    /// Keep the tabs `keep` says to, with the title it gives (a restored
    /// layout's INI items may be gone or renamed). The active tab stays
    /// active if it is kept.
    pub fn retain_retitle(&mut self, mut keep: impl FnMut(&Tab) -> Option<String>) {
        let active = self.active().map(|t| t.content.clone());
        self.tabs = std::mem::take(&mut self.tabs)
            .into_iter()
            .filter_map(|mut t| {
                t.title = keep(&t)?;
                Some(t)
            })
            .collect();
        self.active = active.and_then(|a| self.position(&a)).unwrap_or(0);
    }

    /// A loaded layout's index brought back in range.
    pub(crate) fn repair(&mut self) {
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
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
        assert_eq!(tabs.active().unwrap().title, "C");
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
        assert!(!tabs.close(tabs.active_index()));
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
        assert!(tabs.close(tabs.active_index()));
        assert_eq!(tabs.active().unwrap().title, "C", "right neighbour");
        assert!(tabs.close(tabs.active_index()));
        assert_eq!(tabs.active().unwrap().title, "A", "left one at the end");
        tabs.open(ini("x"), "X");
        tabs.activate(2);
        assert!(tabs.close(1));
        assert_eq!(
            tabs.active().unwrap().title,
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
        assert_eq!(tabs.active().unwrap().title, "A");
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
        assert_eq!(tabs.active().unwrap().title, "A");
    }

    #[test]
    fn a_tab_taken_out_and_put_back_is_active_and_an_empty_strip_is_safe() {
        let mut tabs = Tabs::default();
        tabs.open(ini("a"), "A");
        let a = tabs.take(1).unwrap();
        assert_eq!(titles(&tabs), ["Dashboard"]);
        assert!(tabs.take(5).is_none());
        let dash = tabs.take(0).unwrap();
        assert!(tabs.is_empty() && tabs.active().is_none());
        tabs.cycle(true);
        assert!(!tabs.close(tabs.active_index()));
        tabs.insert(9, a);
        tabs.insert(0, dash);
        assert_eq!(titles(&tabs), ["Dashboard", "A"]);
        assert_eq!(tabs.active_index(), 0);
        let mut empty = Tabs::empty();
        empty.open(ini("b"), "B");
        assert_eq!(empty.active().unwrap().title, "B");
    }

    #[test]
    fn retaining_drops_and_renames_tabs_and_keeps_the_active_one() {
        let mut tabs = Tabs::default();
        tabs.open(ini("a"), "A");
        tabs.open(ini("keep"), "Keep");
        tabs.open(ini("b"), "B");
        tabs.activate(2);
        let keep = |t: &super::Tab| match &t.content {
            Content::Ini { target, .. } if target != "keep" => None,
            _ => Some(t.title.clone()),
        };
        tabs.retain_retitle(keep);
        assert_eq!(titles(&tabs), ["Dashboard", "Keep"]);
        assert_eq!(tabs.active().unwrap().title, "Keep");
        tabs.open(ini("c"), "C");
        tabs.retain_retitle(keep);
        assert_eq!(tabs.active().unwrap().title, "Dashboard");
        tabs.retain_retitle(|t| Some(t.title.to_uppercase()));
        assert_eq!(titles(&tabs), ["DASHBOARD", "KEEP"]);
    }
}
