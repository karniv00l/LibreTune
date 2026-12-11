//! The sidebar tree, built from the INI's `[Menu]` section.
//!
//! The INI's menus live only here (not in the menu bar): each top-level INI
//! menu becomes a group, its entries the rows under it.

use std::collections::HashSet;

use libretune_core::ini::{Menu, MenuItem};

/// What a row opens; decides its icon and the tab it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    /// A top-level INI menu or a submenu: a folder.
    Group,
    Dialog,
    Table,
    Curve,
    /// A built-in feature (`std_realtime`, `std_ms3Rtc`, ...).
    Builtin,
    Help,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Unique in the tree and stable while the INI is unchanged.
    pub id: String,
    pub label: String,
    pub kind: Kind,
    /// The INI name it opens (empty for groups).
    pub target: String,
    /// Greyed out (the INI's enable condition is false).
    pub enabled: bool,
    pub children: Vec<Node>,
}

/// The tree for `menus`. Hidden entries (visibility condition false) and
/// separators are left out; groups left empty are dropped. `curves` names the
/// INI's curves, which the parser files under the same kind as tables.
pub fn build(menus: &[Menu], curves: &HashSet<String>) -> Vec<Node> {
    menus
        .iter()
        .enumerate()
        .filter_map(|(i, menu)| {
            let id = format!("m{i}");
            let children = items(&menu.items, &id, curves);
            let label = if menu.title.trim().is_empty() {
                &menu.name
            } else {
                &menu.title
            };
            (!children.is_empty()).then(|| Node {
                label: clean_label(label),
                kind: Kind::Group,
                target: String::new(),
                enabled: true,
                children,
                id,
            })
        })
        .collect()
}

fn items(list: &[MenuItem], parent: &str, curves: &HashSet<String>) -> Vec<Node> {
    list.iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let id = format!("{parent}/{i}");
            let (label, target, kind, visible, enabled, children) = match item {
                MenuItem::Separator => return None,
                MenuItem::SubMenu {
                    label,
                    items: sub,
                    visible,
                    enabled,
                    ..
                } => {
                    let children = items(sub, &id, curves);
                    if children.is_empty() {
                        return None;
                    }
                    (label, "", Kind::Group, *visible, *enabled, children)
                }
                MenuItem::Dialog {
                    label,
                    target,
                    visible,
                    enabled,
                    ..
                } => (
                    label,
                    target.as_str(),
                    Kind::Dialog,
                    *visible,
                    *enabled,
                    Vec::new(),
                ),
                MenuItem::Table {
                    label,
                    target,
                    visible,
                    enabled,
                    ..
                } => {
                    let kind = if curves.contains(target) {
                        Kind::Curve
                    } else {
                        Kind::Table
                    };
                    (label, target.as_str(), kind, *visible, *enabled, Vec::new())
                }
                MenuItem::Std {
                    label,
                    target,
                    visible,
                    enabled,
                    ..
                } => (
                    label,
                    target.as_str(),
                    Kind::Builtin,
                    *visible,
                    *enabled,
                    Vec::new(),
                ),
                MenuItem::Help {
                    label,
                    target,
                    visible,
                    enabled,
                    ..
                } => (
                    label,
                    target.as_str(),
                    Kind::Help,
                    *visible,
                    *enabled,
                    Vec::new(),
                ),
            };
            if !visible {
                return None;
            }
            let label = clean_label(label);
            Some(Node {
                label: if label.is_empty() {
                    target.to_string()
                } else {
                    label
                },
                kind,
                target: target.to_string(),
                enabled,
                children,
                id,
            })
        })
        .collect()
}

/// An INI label without its access-key marker (`&Fuel` → `Fuel`; `&&` is a
/// literal `&`) and surrounding whitespace.
pub fn clean_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if chars.peek() == Some(&'&') {
                out.push('&');
                chars.next();
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// Every row that opens something, depth first, for lookups by id.
pub fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(&n.children, id)
        }
    })
}

/// The ids of every folder (group) in the tree.
pub fn folder_ids(nodes: &[Node]) -> std::collections::BTreeSet<String> {
    fn walk(nodes: &[Node], out: &mut std::collections::BTreeSet<String>) {
        for n in nodes.iter().filter(|n| n.kind == Kind::Group) {
            out.insert(n.id.clone());
            walk(&n.children, out);
        }
    }
    let mut out = std::collections::BTreeSet::new();
    walk(nodes, &mut out);
    out
}

/// The first item that opens `target` (an INI dialog, table or curve name).
pub fn find_target<'a>(nodes: &'a [Node], target: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if n.kind != Kind::Group && n.target == target {
            Some(n)
        } else {
            find_target(&n.children, target)
        }
    })
}

/// The rows matching `query` (case-insensitive, in the label or the INI
/// name), with the groups that lead to them. A group whose own label matches
/// keeps all its rows. An empty query keeps everything.
pub fn filter(nodes: &[Node], query: &str) -> Vec<Node> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return nodes.to_vec();
    }
    fn keep(node: &Node, query: &str) -> Option<Node> {
        let hit =
            node.label.to_lowercase().contains(query) || node.target.to_lowercase().contains(query);
        if hit {
            return Some(node.clone());
        }
        let children: Vec<Node> = node
            .children
            .iter()
            .filter_map(|c| keep(c, query))
            .collect();
        (!children.is_empty()).then(|| Node {
            children,
            ..node.clone()
        })
    }
    nodes.iter().filter_map(|n| keep(n, &query)).collect()
}

/// The ids from the top down to the first node labelled `label`.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn path_to_label(nodes: &[Node], label: &str) -> Option<Vec<String>> {
    nodes.iter().find_map(|n| {
        if n.label == label {
            return Some(vec![n.id.clone()]);
        }
        path_to_label(&n.children, label).map(|mut rest| {
            rest.insert(0, n.id.clone());
            rest
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{build, clean_label, filter, find, path_to_label, Kind};
    use libretune_core::ini::{Menu, MenuItem};
    use std::collections::HashSet;

    fn dialog(label: &str, target: &str) -> MenuItem {
        MenuItem::Dialog {
            label: label.into(),
            target: target.into(),
            visibility_condition: None,
            enabled_condition: None,
            visible: true,
            enabled: true,
        }
    }

    fn table(label: &str, target: &str) -> MenuItem {
        MenuItem::Table {
            label: label.into(),
            target: target.into(),
            visibility_condition: None,
            enabled_condition: None,
            visible: true,
            enabled: true,
        }
    }

    fn menu(title: &str, items: Vec<MenuItem>) -> Menu {
        Menu {
            name: title.to_lowercase(),
            title: title.into(),
            items,
        }
    }

    #[test]
    fn menus_become_groups_and_entries_get_their_kind() {
        let curves = HashSet::from(["cltCurve".to_string()]);
        let menus = vec![menu(
            "&Fuel",
            vec![
                table("&VE Table", "veTable1Map"),
                table("Warmup", "cltCurve"),
                MenuItem::Separator,
                dialog("Injector &Settings", "injectorDialog"),
                MenuItem::Std {
                    label: "Realtime".into(),
                    target: "std_realtime".into(),
                    visibility_condition: None,
                    enabled_condition: None,
                    visible: true,
                    enabled: true,
                },
            ],
        )];
        let tree = build(&menus, &curves);
        assert_eq!(tree.len(), 1);
        assert_eq!(
            (tree[0].label.as_str(), tree[0].kind),
            ("Fuel", Kind::Group)
        );
        let rows: Vec<_> = tree[0]
            .children
            .iter()
            .map(|n| (n.label.as_str(), n.kind, n.target.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("VE Table", Kind::Table, "veTable1Map"),
                ("Warmup", Kind::Curve, "cltCurve"),
                ("Injector Settings", Kind::Dialog, "injectorDialog"),
                ("Realtime", Kind::Builtin, "std_realtime"),
            ]
        );
    }

    #[test]
    fn hidden_entries_and_empty_groups_are_left_out_disabled_ones_kept() {
        let hidden = MenuItem::Dialog {
            label: "Hidden".into(),
            target: "h".into(),
            visibility_condition: Some("{ x }".into()),
            enabled_condition: None,
            visible: false,
            enabled: true,
        };
        let disabled = MenuItem::Dialog {
            label: "Greyed".into(),
            target: "g".into(),
            visibility_condition: None,
            enabled_condition: Some("{ y }".into()),
            visible: true,
            enabled: false,
        };
        let empty_sub = MenuItem::SubMenu {
            label: "Empty".into(),
            items: vec![hidden.clone()],
            visibility_condition: None,
            enabled_condition: None,
            visible: true,
            enabled: true,
        };
        let sub = MenuItem::SubMenu {
            label: "More".into(),
            items: vec![disabled],
            visibility_condition: None,
            enabled_condition: None,
            visible: true,
            enabled: true,
        };
        let menus = vec![
            menu("A", vec![hidden, empty_sub, sub]),
            menu("Nothing", vec![MenuItem::Separator]),
        ];
        let tree = build(&menus, &HashSet::new());
        assert_eq!(tree.len(), 1, "a menu with nothing visible is dropped");
        let more = &tree[0].children;
        assert_eq!(more.len(), 1);
        assert_eq!(
            (more[0].label.as_str(), more[0].kind),
            ("More", Kind::Group)
        );
        assert!(!more[0].children[0].enabled);
        assert_eq!(
            find(&tree, &more[0].children[0].id).unwrap().label,
            "Greyed"
        );
        assert!(find(&tree, "nope").is_none());
        assert_eq!(
            path_to_label(&tree, "Greyed").unwrap(),
            ["m0", "m0/2", "m0/2/0"]
        );
        assert!(path_to_label(&tree, "nope").is_none());
    }

    #[test]
    fn filtering_keeps_matches_and_the_groups_leading_to_them() {
        let tree = build(
            &[
                menu(
                    "Fuel",
                    vec![
                        table("VE Table", "veTable1Map"),
                        dialog("Injectors", "injDlg"),
                    ],
                ),
                menu("Ignition", vec![table("Spark Table", "sparkMap")]),
            ],
            &HashSet::new(),
        );
        let labels = |nodes: &[super::Node]| -> Vec<String> {
            nodes
                .iter()
                .flat_map(|n| {
                    std::iter::once(n.label.clone())
                        .chain(n.children.iter().map(|c| c.label.clone()))
                })
                .collect()
        };
        assert_eq!(labels(&filter(&tree, "ve tab")), ["Fuel", "VE Table"]);
        assert_eq!(
            labels(&filter(&tree, "TABLE")),
            ["Fuel", "VE Table", "Ignition", "Spark Table"]
        );
        assert_eq!(
            labels(&filter(&tree, "injdlg")),
            ["Fuel", "Injectors"],
            "matches the INI name too"
        );
        assert_eq!(
            labels(&filter(&tree, "ignition")),
            ["Ignition", "Spark Table"],
            "a matching group keeps its rows"
        );
        assert!(filter(&tree, "nothing like it").is_empty());
        assert_eq!(filter(&tree, "  "), tree);
    }

    #[test]
    fn ids_are_unique_even_for_the_same_target() {
        let tree = build(
            &[menu("A", vec![dialog("One", "d"), dialog("Two", "d")])],
            &HashSet::new(),
        );
        assert_ne!(tree[0].children[0].id, tree[0].children[1].id);
    }

    #[test]
    fn labels_lose_their_access_key_marker() {
        assert_eq!(clean_label("&Fuel"), "Fuel");
        assert_eq!(clean_label(" Accel && Decel "), "Accel & Decel");
        assert_eq!(clean_label("Plain"), "Plain");
        let untitled = build(
            &[menu("A", vec![dialog("  ", "fallbackTarget")])],
            &HashSet::new(),
        );
        assert_eq!(untitled[0].children[0].label, "fallbackTarget");
    }
}
