//! The designer's model: the cards being edited, in order, with undo, and
//! how they go back into the dashboard file.
//!
//! Each card keeps the cluster it came from, so a saved file keeps its
//! clusters (and their conditions); within each, the gauges are written in
//! the cards' order and the cluster is marked as laid out by the app
//! (`lt_grid`), so the order is read back as the grid's.

use libretune_core::dash::{DashComponent, DashFile, GaugeCluster, GaugeConfig, GaugePainter};

use super::model::{gauge_order, Kind, Tile};

#[derive(Clone, Debug)]
pub struct Card {
    pub cluster: usize,
    pub gauge: GaugeConfig,
}

/// How many steps Undo keeps.
const UNDO: usize = 100;

pub struct Layout {
    pub cards: Vec<Card>,
    undo: Vec<Vec<Card>>,
    redo: Vec<Vec<Card>>,
    /// The card whose settings are being typed into: further changes to
    /// it join the last step instead of making new ones.
    typing: Option<usize>,
}

impl Layout {
    pub fn from_file(file: &DashFile) -> Self {
        let clusters: Vec<&GaugeCluster> = file.clusters().collect();
        let cards = gauge_order(file)
            .into_iter()
            .map(|p| Card {
                // The cluster that holds this very gauge.
                cluster: clusters
                    .iter()
                    .position(|c| {
                        c.components.iter().any(|comp| match comp {
                            DashComponent::Gauge(g) => std::ptr::eq(g.as_ref(), p.item),
                            DashComponent::Indicator(_) => false,
                        })
                    })
                    .unwrap_or(0),
                gauge: p.item.clone(),
            })
            .collect();
        Self {
            cards,
            undo: Vec::new(),
            redo: Vec::new(),
            typing: None,
        }
    }

    /// Change the cards as one step to undo.
    pub fn change(&mut self, f: impl FnOnce(&mut Vec<Card>)) {
        let before = self.cards.clone();
        f(&mut self.cards);
        self.undo.push(before);
        if self.undo.len() > UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.typing = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.cards, before));
        self.typing = None;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.cards, after));
        self.typing = None;
        true
    }

    /// Whether anything was changed since opening.
    pub fn changed(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Move card `from` to where card `to` is.
    pub fn move_card(&mut self, from: usize, to: usize) {
        let n = self.cards.len();
        if from == to || from >= n || to >= n {
            return;
        }
        self.change(|cards| {
            let card = cards.remove(from);
            cards.insert(to, card);
        });
    }

    /// A copy of card `i` right after it, with a new id; its index.
    pub fn duplicate(&mut self, i: usize) -> Option<usize> {
        let mut card = self.cards.get(i)?.clone();
        card.gauge.id = self.new_id();
        self.change(|cards| cards.insert(i + 1, card));
        Some(i + 1)
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.cards.len() {
            self.change(|cards| {
                cards.remove(i);
            });
        }
    }

    /// A new card at the end; its index.
    pub fn add(&mut self, mut gauge: GaugeConfig) -> usize {
        gauge.id = self.new_id();
        let card = Card { cluster: 0, gauge };
        self.change(|cards| cards.push(card));
        self.cards.len() - 1
    }

    /// Change card `i`'s settings as one step (nothing when they are the
    /// same).
    pub fn set(&mut self, i: usize, gauge: GaugeConfig) {
        if self.cards.get(i).is_some_and(|c| !same(&c.gauge, &gauge)) {
            self.change(|cards| cards[i].gauge = gauge);
        }
    }

    /// Card `i`'s settings as typed: the first change is a step, the
    /// following ones join it until something else changes.
    pub fn type_into(&mut self, i: usize, gauge: GaugeConfig) {
        if self.cards.get(i).is_none_or(|c| same(&c.gauge, &gauge)) {
            return;
        }
        if self.typing == Some(i) {
            self.cards[i].gauge = gauge;
        } else {
            self.change(|cards| cards[i].gauge = gauge);
            self.typing = Some(i);
        }
    }

    /// Typing into a card is over (another card or field was picked).
    pub fn stop_typing(&mut self) {
        self.typing = None;
    }

    fn new_id(&self) -> String {
        (1..)
            .map(|n| format!("card_{n}"))
            .find(|id| !self.cards.iter().any(|c| &c.gauge.id == id))
            .unwrap_or_default()
    }

    /// The file with these cards: each cluster's gauges in the cards'
    /// order, its indicators after them, marked as laid out on the grid.
    pub fn apply(&self, file: &DashFile) -> DashFile {
        let mut out = file.clone();
        let count = 1 + out.additional_clusters.len();
        for (index, cluster) in out.clusters_mut().enumerate() {
            let indicators: Vec<DashComponent> = cluster
                .components
                .drain(..)
                .filter(|c| matches!(c, DashComponent::Indicator(_)))
                .collect();
            cluster.components = self
                .cards
                .iter()
                .filter(|c| c.cluster.min(count - 1) == index)
                .map(|c| DashComponent::Gauge(Box::new(c.gauge.clone())))
                .chain(indicators)
                .collect();
            cluster.extra_attrs.insert("lt_grid".into(), "1".into());
        }
        out
    }
}

/// Whether two gauges' settings are the same (`GaugeConfig` has no
/// equality; its serialised form does).
fn same(a: &GaugeConfig, b: &GaugeConfig) -> bool {
    serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}

/// A card's kind, set so both the app (`lt_kind`) and other programs (the
/// TS painter nearest to it) read it.
pub fn set_kind(g: &mut GaugeConfig, kind: Kind) {
    g.extra_attrs.insert("lt_kind".into(), kind.key().into());
    g.gauge_painter = match kind {
        Kind::Dial => GaugePainter::RoundGauge,
        Kind::Bar => GaugePainter::HorizontalBarGauge,
        Kind::Number => GaugePainter::BasicReadout,
        Kind::Graph => GaugePainter::LineGraph,
        Kind::Trend => GaugePainter::MultiChannelTrend,
    };
}

pub fn set_tile(g: &mut GaugeConfig, tile: Tile) {
    g.extra_attrs.insert("lt_tile".into(), tile.key().into());
}

#[cfg(test)]
mod tests {
    use super::{set_kind, Layout};
    use crate::dash::model::{kind_of, Kind};
    use libretune_core::dash::{DashComponent, DashFile, GaugeCluster, GaugeConfig};

    fn gauge(id: &str, y: f64) -> DashComponent {
        DashComponent::Gauge(Box::new(GaugeConfig {
            id: id.into(),
            relative_y: y,
            ..GaugeConfig::default()
        }))
    }

    fn ids(l: &Layout) -> Vec<String> {
        l.cards.iter().map(|c| c.gauge.id.clone()).collect()
    }

    fn file() -> DashFile {
        let mut f = DashFile::default();
        f.gauge_cluster.components = vec![
            gauge("b", 0.5),
            DashComponent::Indicator(Box::default()),
            gauge("a", 0.),
        ];
        f.additional_clusters.push(GaugeCluster {
            components: vec![gauge("x", 0.)],
            enabled_condition: Some("hasWideband".into()),
            ..GaugeCluster::default()
        });
        f
    }

    #[test]
    fn moves_undo_and_redo() {
        let mut l = Layout::from_file(&file());
        assert_eq!(ids(&l), ["a", "b", "x"]);
        assert!(!l.changed());
        l.move_card(2, 0);
        assert_eq!(ids(&l), ["x", "a", "b"]);
        let copy = l.duplicate(1).unwrap();
        assert_eq!(ids(&l), ["x", "a", "card_1", "b"]);
        assert_eq!(copy, 2);
        l.remove(0);
        assert_eq!(ids(&l), ["a", "card_1", "b"]);
        assert!(l.undo() && l.undo());
        assert_eq!(ids(&l), ["x", "a", "b"]);
        assert!(l.redo());
        assert_eq!(ids(&l), ["x", "a", "card_1", "b"]);
        // A change drops what could be redone.
        l.move_card(0, 1);
        assert!(!l.can_redo());
    }

    #[test]
    fn setting_the_same_values_is_not_a_step() {
        let mut l = Layout::from_file(&file());
        let same = l.cards[0].gauge.clone();
        l.set(0, same);
        assert!(!l.changed());
        let mut g = l.cards[0].gauge.clone();
        set_kind(&mut g, Kind::Dial);
        l.set(0, g);
        assert!(l.changed());
        assert_eq!(kind_of(&l.cards[0].gauge), Kind::Dial);
    }

    #[test]
    fn saving_keeps_clusters_and_indicators_in_card_order() {
        let f = file();
        let mut l = Layout::from_file(&f);
        l.move_card(1, 0);
        let new = l.add(GaugeConfig::default());
        assert_eq!(l.cards[new].gauge.id, "card_1");
        let out = l.apply(&f);
        let first: Vec<String> = out
            .gauge_cluster
            .components
            .iter()
            .map(|c| match c {
                DashComponent::Gauge(g) => g.id.clone(),
                DashComponent::Indicator(_) => "light".into(),
            })
            .collect();
        assert_eq!(first, ["b", "a", "card_1", "light"]);
        assert_eq!(
            out.gauge_cluster
                .extra_attrs
                .get("lt_grid")
                .map(String::as_str),
            Some("1")
        );
        assert_eq!(
            out.additional_clusters[0].enabled_condition.as_deref(),
            Some("hasWideband")
        );
        assert_eq!(out.additional_clusters[0].components.len(), 1);
        // Read back, the grid keeps the saved order.
        assert_eq!(ids(&Layout::from_file(&out)), ["b", "a", "card_1", "x"]);
    }

    #[test]
    fn typing_is_one_step() {
        let mut l = Layout::from_file(&file());
        for title in ["C", "Co", "Coo"] {
            let mut g = l.cards[0].gauge.clone();
            g.title = title.into();
            l.type_into(0, g);
        }
        assert_eq!(l.cards[0].gauge.title, "Coo");
        assert!(l.undo());
        assert_eq!(l.cards[0].gauge.title, "");
        assert!(!l.can_undo());
    }
}
