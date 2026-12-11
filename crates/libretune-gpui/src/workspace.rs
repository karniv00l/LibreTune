//! The main window: title bar, sidebar (the INI's menus), tabs, status bar.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tree::{tree, TreeItem, TreeState};
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme as _, Disableable as _, Icon, Sizable as _, TitleBar,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use libretune_backend::channels::ChannelInfo;
use libretune_backend::ini_meta::GaugeInfo;
use libretune_backend::types::ConnectionStatus;

use crate::app_menus::{CloseTab, NextTab, OpenSettings, PreviousTab, ToggleSidebar};
use crate::assets::icon;
use crate::bridge::{BackendHandle, UiEvent, UiEvents};
use crate::look::Lt;
use crate::menu_tree::{self, Kind, Node};
use crate::readouts::{
    channel_label, channel_readout, format_auto, gauge_readout, Level, RateMeter, Readout,
};
use crate::settings_view;
use crate::tabs::{Content, Tabs};
use crate::theme::text;

/// Realtime stream interval asked of the backend, in milliseconds.
const STREAM_INTERVAL_MS: u64 = 50;
const SIDEBAR_WIDTH: f32 = 264.0;

pub struct Workspace {
    backend: BackendHandle,
    focus: FocusHandle,
    status: Option<ConnectionStatus>,
    /// The INI front page's gauges, in order.
    gauges: Vec<GaugeInfo>,
    /// The status bar's channels (also the readouts when the INI has no front page).
    channels: Vec<String>,
    channel_info: Vec<ChannelInfo>,
    values: HashMap<String, f64>,
    rate: RateMeter,
    error: Option<String>,
    nodes: Vec<Node>,
    tree: Entity<TreeState>,
    tabs: Tabs,
    sidebar: bool,
    #[cfg(not(target_os = "macos"))]
    menu_bar: Entity<gpui_kit::component::menu::AppMenuBar>,
}

/// What the backend gives us once the ECU is up.
struct Loaded {
    status: ConnectionStatus,
    gauges: Vec<GaugeInfo>,
    channels: Vec<String>,
    channel_info: Vec<ChannelInfo>,
    menus: Vec<libretune_core::ini::Menu>,
    curves: HashSet<String>,
}

impl Workspace {
    pub fn new(
        backend: BackendHandle,
        events: UiEvents,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Follow the system's night/day when the look says so.
        cx.observe_window_appearance(window, |_, window, cx| {
            let look = Lt::get(cx).look.clone();
            crate::look::apply(look, window.appearance(), cx);
        })
        .detach();
        Self::listen(events, cx);
        Self::start_demo(backend.clone(), cx);
        Self {
            backend,
            focus,
            status: None,
            gauges: Vec::new(),
            channels: Vec::new(),
            channel_info: Vec::new(),
            values: HashMap::new(),
            rate: RateMeter::default(),
            error: None,
            nodes: Vec::new(),
            tree: cx.new(|cx| TreeState::new(cx)),
            tabs: Tabs::default(),
            sidebar: true,
            #[cfg(not(target_os = "macos"))]
            menu_bar: gpui_kit::component::menu::AppMenuBar::new(cx),
        }
    }

    /// Apply backend events to this view until the backend goes away.
    fn listen(mut events: UiEvents, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |this, cx| this.on_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_event(&mut self, event: UiEvent, cx: &mut Context<Self>) {
        match event {
            UiEvent::Realtime(values) => {
                self.values = values;
                self.rate.tick(Instant::now());
            }
            UiEvent::Backend(libretune_backend::Event::RealtimeError(message)) => {
                self.error = Some(message)
            }
            UiEvent::Backend(_) => {}
        }
        cx.notify();
    }

    /// M5 adds the project picker; until then, start the simulated ECU.
    fn start_demo(backend: BackendHandle, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = backend
                .run(|b| async move {
                    b.set_demo_mode(true).await?;
                    b.start_realtime_stream(Some(STREAM_INTERVAL_MS)).await?;
                    let front = b
                        .get_frontpage()
                        .await?
                        .map(|f| f.gauges)
                        .unwrap_or_default();
                    let all = b.get_gauge_configs().await?;
                    Ok::<_, libretune_backend::BackendError>(Loaded {
                        status: b.get_connection_status().await?,
                        gauges: front_page_gauges(&front, all),
                        channels: b.get_status_bar_defaults().await?,
                        channel_info: b.get_available_channels().await?,
                        menus: b.get_menu_tree(None).await?,
                        curves: b.get_curves().await?.into_iter().map(|c| c.name).collect(),
                    })
                })
                .await
                .and_then(|r| r.map_err(String::from));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(loaded) => this.loaded(loaded, cx),
                    Err(e) => this.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn loaded(&mut self, loaded: Loaded, cx: &mut Context<Self>) {
        self.status = Some(loaded.status);
        self.gauges = loaded.gauges;
        self.channels = loaded.channels;
        self.channel_info = loaded.channel_info;
        self.nodes = menu_tree::build(&loaded.menus, &loaded.curves);
        let items: Vec<TreeItem> = self.nodes.iter().map(tree_item).collect();
        self.tree.update(cx, |tree, cx| tree.set_items(items, cx));
        self.tabs.close_ini_tabs();
        #[cfg(debug_assertions)]
        self.debug_open(cx);
    }

    /// Debug builds: `LIBRETUNE_DEBUG_OPEN="Settings,VE Table"` opens those
    /// tabs at start (sidebar labels, or `Settings`), for screenshots.
    #[cfg(debug_assertions)]
    fn debug_open(&mut self, cx: &mut Context<Self>) {
        let Ok(list) = std::env::var("LIBRETUNE_DEBUG_OPEN") else {
            return;
        };
        let mut expand = Vec::new();
        for label in list.split(',').map(str::trim) {
            if label == "Settings" {
                self.tabs.open(Content::Settings, "Settings");
            } else if let Some(path) = menu_tree::path_to_label(&self.nodes, label) {
                expand.extend(path[..path.len() - 1].iter().cloned());
                self.open_node(path.last().expect("a path ends at the node"), cx);
            }
        }
        let items: Vec<TreeItem> = self
            .nodes
            .iter()
            .map(|n| tree_item_expanded(n, &expand))
            .collect();
        self.tree.update(cx, |tree, cx| tree.set_items(items, cx));
    }

    fn open_node(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(node) = menu_tree::find(&self.nodes, id) else {
            return;
        };
        if node.kind == Kind::Group || !node.enabled {
            return;
        }
        let content = if node.target == "std_realtime" {
            Content::Dashboard
        } else {
            Content::Ini {
                kind: node.kind,
                target: node.target.clone(),
            }
        };
        self.tabs.open(content, node.label.clone());
        cx.notify();
    }

    fn open_settings(&mut self, _: &OpenSettings, _: &mut Window, cx: &mut Context<Self>) {
        self.tabs.open(Content::Settings, "Settings");
        cx.notify();
    }

    fn close_tab(&mut self, _: &CloseTab, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.close_active() {
            cx.notify();
        }
    }

    fn next_tab(&mut self, _: &NextTab, _: &mut Window, cx: &mut Context<Self>) {
        self.tabs.cycle(true);
        cx.notify();
    }

    fn previous_tab(&mut self, _: &PreviousTab, _: &mut Window, cx: &mut Context<Self>) {
        self.tabs.cycle(false);
        cx.notify();
    }

    fn toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar = !self.sidebar;
        cx.notify();
    }

    fn readouts(&self) -> Vec<Readout> {
        if self.gauges.is_empty() {
            self.channels
                .iter()
                .map(|c| channel_readout(c, &self.channel_info, &self.values))
                .collect()
        } else {
            self.gauges
                .iter()
                .map(|g| gauge_readout(g, &self.values))
                .collect()
        }
    }

    // ---- title bar -------------------------------------------------------

    fn title_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let ecu = self
            .status
            .as_ref()
            .and_then(|s| s.signature.clone().or_else(|| s.ini_name.clone()))
            .unwrap_or_else(|| "Starting…".into());
        let demo = self.status.as_ref().is_some_and(|s| s.demo_mode);
        let live = self.rate.per_second(Instant::now()) > 0;
        let bar = TitleBar::new()
            .bg(lt.colors.chrome)
            .border_color(lt.colors.border)
            .text_size(lt.text(text::BODY));
        #[cfg(not(target_os = "macos"))]
        let bar = bar.child(self.menu_bar.clone());
        bar.child(
            h_flex()
                .flex_1()
                .h_full()
                .gap_2()
                .pr_2()
                .child(
                    Button::new("toggle-sidebar")
                        .icon(Icon::empty().path(icon::SIDEBAR))
                        .ghost()
                        .small()
                        .tooltip("Toggle sidebar")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_sidebar(&ToggleSidebar, window, cx)
                        })),
                )
                .child(div().font_weight(FontWeight::SEMIBOLD).child("LibreTune"))
                .child(div().text_color(lt.colors.muted).child(ecu))
                .child(div().flex_1())
                .child(connection_pill(demo, live, &lt))
                .child(
                    Button::new("save")
                        .icon(Icon::empty().path(icon::SAVE))
                        .ghost()
                        .small()
                        .tooltip("Save tune (M5)")
                        .disabled(true),
                )
                .child(
                    Button::new("burn")
                        .icon(Icon::empty().path(icon::BURN))
                        .ghost()
                        .small()
                        .tooltip("Burn to ECU (M5)")
                        .disabled(true),
                )
                .child(
                    Button::new("settings")
                        .icon(Icon::empty().path(icon::SETTINGS))
                        .ghost()
                        .small()
                        .tooltip("Settings")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_settings(&OpenSettings, window, cx)
                        })),
                ),
        )
    }

    // ---- sidebar ---------------------------------------------------------

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let this = cx.entity().downgrade();
        let nodes = self.nodes.clone();
        let row_height = lt.metrics.tree;
        let label_size = lt.text(text::BODY);
        let colors = lt.colors;
        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .bg(colors.chrome)
            .border_r_1()
            .border_color(colors.border)
            .child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .text_size(lt.text(text::CAPTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.faint)
                    .child("ECU"),
            )
            .child(div().flex_1().min_h_0().px_1().child(tree(
                &self.tree,
                move |ix, entry, _selected, _window, _cx| {
                    let item = entry.item();
                    let id = item.id.to_string();
                    let node = menu_tree::find(&nodes, &id);
                    let kind = node.map(|n| n.kind).unwrap_or(Kind::Group);
                    let enabled = node.is_none_or(|n| n.enabled);
                    let this = this.clone();
                    ListItem::new(ix)
                        .h(px(row_height))
                        .py_0()
                        .child(
                            h_flex()
                                .gap_2()
                                .pl(px(entry.depth() as f32 * 14.0))
                                .text_size(label_size)
                                .text_color(if enabled { colors.text } else { colors.faint })
                                .child(
                                    Icon::empty()
                                        .path(kind_icon(kind))
                                        .size(px(15.))
                                        .text_color(if kind == Kind::Group {
                                            colors.faint
                                        } else {
                                            colors.muted
                                        }),
                                )
                                .child(div().truncate().child(item.label.clone())),
                        )
                        .on_click(move |_, _, cx| {
                            let id = id.clone();
                            let _ = this.update(cx, |w, cx| w.open_node(&id, cx));
                        })
                },
            )))
    }

    // ---- tabs and content ------------------------------------------------

    fn tab_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let active = self.tabs.active_index();
        h_flex()
            .h(px(lt.metrics.tab))
            .flex_shrink_0()
            .bg(colors.chrome)
            .border_b_1()
            .border_color(colors.border)
            .children(self.tabs.all().iter().enumerate().map(|(i, tab)| {
                let is_active = i == active;
                let closable = tab.closable();
                h_flex()
                    .id(("tab", i))
                    .h_full()
                    .gap_2()
                    .pl_3()
                    .pr(px(if closable { 6. } else { 12. }))
                    .border_r_1()
                    .border_color(colors.border)
                    .text_size(lt.text(text::BODY))
                    .when(is_active, |t| t.bg(colors.panel).text_color(colors.text))
                    .when(!is_active, |t| {
                        t.text_color(colors.muted).hover(|s| s.bg(colors.raised))
                    })
                    .child(
                        Icon::empty()
                            .path(content_icon(&tab.content))
                            .size(px(14.))
                            .text_color(colors.faint),
                    )
                    .child(tab.title.clone())
                    .when(closable, |t| {
                        t.child(
                            Button::new(("close-tab", i))
                                .icon(Icon::empty().path(icon::CLOSE))
                                .ghost()
                                .xsmall()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.tabs.close(i);
                                    cx.notify();
                                })),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tabs.activate(i);
                        cx.notify();
                    }))
            }))
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.tabs.active().content.clone() {
            Content::Dashboard => self.dashboard(cx).into_any_element(),
            Content::Settings => settings_view::render(cx).into_any_element(),
            Content::Ini { kind, target } => {
                placeholder(&self.tabs.active().title, kind, &target, Lt::get(cx))
                    .into_any_element()
            }
        }
    }

    fn dashboard(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let mono = cx.theme().mono_font_family.clone();
        h_flex().flex_wrap().content_start().gap_4().p_6().children(
            self.readouts().into_iter().map(|r| {
                let value_color = match r.level {
                    Level::Normal => colors.text,
                    Level::Warn => colors.warn,
                    Level::Danger => colors.danger,
                };
                v_flex()
                    .w(px(220.))
                    .p_4()
                    .gap_1()
                    .rounded(px(8.))
                    .bg(colors.panel)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .text_size(lt.text(text::LABEL))
                            .text_color(colors.muted)
                            .child(r.label),
                    )
                    .child(
                        h_flex()
                            .items_end()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(40.))
                                    .line_height(px(44.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(value_color)
                                    .child(r.value),
                            )
                            .child(
                                div()
                                    .pb(px(6.))
                                    .text_size(lt.text(text::BODY))
                                    .text_color(colors.muted)
                                    .child(r.units),
                            ),
                    )
            }),
        )
    }

    // ---- status bar ------------------------------------------------------

    fn status_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let rate = self.rate.per_second(Instant::now());
        let demo = self.status.as_ref().is_some_and(|s| s.demo_mode);
        let (dot, state) = match (&self.error, rate > 0) {
            (Some(e), _) => (colors.danger, e.clone()),
            (None, true) if demo => (colors.ok, "Demo ECU".to_string()),
            (None, true) => (colors.ok, "Connected".to_string()),
            (None, false) => (colors.faint, "Not connected".to_string()),
        };
        let mono = cx.theme().mono_font_family.clone();
        h_flex()
            .h(px(28.))
            .flex_shrink_0()
            .px_3()
            .gap_4()
            .bg(colors.chrome)
            .border_t_1()
            .border_color(colors.border)
            .text_size(lt.text(text::CAPTION))
            .text_color(colors.muted)
            .child(
                h_flex()
                    .gap_2()
                    .child(div().size(px(7.)).rounded_full().bg(dot))
                    .child(state),
            )
            .children(self.channels.iter().map(|name| {
                let label = channel_label(name, &self.gauges, &self.channel_info);
                let value = self
                    .values
                    .get(name)
                    .map(|v| format_auto(*v))
                    .unwrap_or_else(|| "—".into());
                h_flex()
                    .gap_1()
                    .child(div().text_color(colors.faint).child(label))
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_color(colors.text)
                            .child(value),
                    )
            }))
            .child(div().flex_1())
            .child(div().font_family(mono).child(format!("{rate} updates/s")))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keep the rate display honest when updates stop arriving.
        cx.on_next_frame(window, |_, _, cx| cx.notify());
        let colors = Lt::get(cx).colors;
        let title_bar = self.title_bar(cx);
        let sidebar = self.sidebar.then(|| self.sidebar(cx));
        let tab_bar = self.tab_bar(cx);
        let content = self.content(cx);
        let status_bar = self.status_bar(cx);
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .key_context("Workspace")
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::close_tab))
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .on_action(cx.listener(Self::toggle_sidebar))
            .bg(colors.bg)
            .text_color(colors.text)
            .child(title_bar)
            .child(
                h_flex().flex_1().min_h_0().children(sidebar).child(
                    v_flex().flex_1().min_w_0().h_full().child(tab_bar).child(
                        div()
                            .id("content")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(content),
                    ),
                ),
            )
            .child(status_bar)
    }
}

impl Workspace {
    /// The backend, for views added in later milestones.
    #[allow(dead_code)]
    pub fn backend(&self) -> &BackendHandle {
        &self.backend
    }
}

fn tree_item(node: &Node) -> TreeItem {
    TreeItem::new(node.id.clone(), node.label.clone())
        .disabled(!node.enabled)
        .children(node.children.iter().map(tree_item))
}

#[cfg(debug_assertions)]
fn tree_item_expanded(node: &Node, expand: &[String]) -> TreeItem {
    TreeItem::new(node.id.clone(), node.label.clone())
        .disabled(!node.enabled)
        .expanded(expand.contains(&node.id))
        .children(node.children.iter().map(|n| tree_item_expanded(n, expand)))
}

fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Group => icon::FOLDER,
        Kind::Dialog => icon::DIALOG,
        Kind::Table => icon::TABLE,
        Kind::Curve => icon::CURVE,
        Kind::Builtin => icon::GAUGE,
        Kind::Help => icon::HELP,
    }
}

fn content_icon(content: &Content) -> &'static str {
    match content {
        Content::Dashboard => icon::DASHBOARD,
        Content::Settings => icon::SETTINGS,
        Content::Ini { kind, .. } => kind_icon(*kind),
    }
}

/// Which milestone brings the editor for `kind`.
fn arrives_in(kind: Kind) -> &'static str {
    match kind {
        Kind::Table | Kind::Curve => "The table and curve editor arrives in M2.",
        Kind::Dialog => "INI dialogs arrive in M3.",
        Kind::Builtin => "Built-in views arrive with their milestone (M4–M8).",
        Kind::Help => "Help topics arrive in M8.",
        Kind::Group => "",
    }
}

fn placeholder(title: &str, kind: Kind, target: &str, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    v_flex()
        .size_full()
        .min_h(px(320.))
        .items_center()
        .justify_center()
        .gap_2()
        .p_8()
        .child(
            Icon::empty()
                .path(kind_icon(kind))
                .size(px(36.))
                .text_color(colors.faint),
        )
        .child(
            div()
                .text_size(lt.text(text::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(lt.text(text::BODY))
                .text_color(colors.muted)
                .child(arrives_in(kind)),
        )
        .child(
            div()
                .text_size(lt.text(text::CAPTION))
                .text_color(colors.faint)
                .child(format!("INI: {target}")),
        )
}

fn connection_pill(demo: bool, live: bool, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    let (dot, label) = match (live, demo) {
        (true, true) => (colors.ok, "Demo ECU"),
        (true, false) => (colors.ok, "Connected"),
        (false, _) => (colors.faint, "Offline"),
    };
    h_flex()
        .gap_2()
        .h(px(24.))
        .px_3()
        .rounded_full()
        .border_1()
        .border_color(colors.border)
        .text_size(lt.text(text::CAPTION))
        .text_color(colors.muted)
        .child(div().size(px(7.)).rounded_full().bg(dot))
        .child(label)
}

/// The gauges the INI's front page names, in its order; names with no
/// gauge definition are skipped.
fn front_page_gauges(front: &[String], all: Vec<GaugeInfo>) -> Vec<GaugeInfo> {
    front
        .iter()
        .filter_map(|name| all.iter().find(|g| &g.name == name).cloned())
        .collect()
}

#[cfg(test)]
mod tests {
    // Not `super::*`: that brings in gpui's own `test` macro.
    use super::{arrives_in, front_page_gauges, kind_icon, GaugeInfo, Kind};

    fn gauge(name: &str) -> GaugeInfo {
        GaugeInfo {
            name: name.into(),
            channel: name.to_lowercase(),
            title: name.into(),
            units: String::new(),
            lo: 0.0,
            hi: 1.0,
            low_warning: 0.0,
            high_warning: 1.0,
            low_danger: 0.0,
            high_danger: 1.0,
            digits: 0,
        }
    }

    #[test]
    fn front_page_gauges_keep_the_front_page_order_and_skip_unknown_names() {
        let all = vec![gauge("A"), gauge("B"), gauge("C")];
        let front = vec!["C".to_string(), "missing".into(), "A".into()];
        let names: Vec<_> = front_page_gauges(&front, all)
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(names, ["C", "A"]);
    }

    #[test]
    fn every_openable_kind_has_an_icon_and_a_milestone() {
        for kind in [
            Kind::Dialog,
            Kind::Table,
            Kind::Curve,
            Kind::Builtin,
            Kind::Help,
        ] {
            assert!(kind_icon(kind).ends_with(".svg"));
            assert!(arrives_in(kind).contains('M'), "{kind:?}");
        }
    }
}
