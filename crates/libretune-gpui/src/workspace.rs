//! The main window: title bar, sidebar (the INI's menus), tabs, status bar.
//! Laid out after the canvas's main screen (`Main.dc.html`).

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::{tree, TreeItem, TreeState};
use gpui_kit::component::{h_flex, v_flex, Icon, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use libretune_backend::channels::ChannelInfo;
use libretune_backend::ini_meta::GaugeInfo;
use libretune_backend::types::ConnectionStatus;

use crate::app_menus::{CloseTab, NextTab, OpenSettings, PreviousTab, ToggleSidebar};
use crate::assets::icon;
use crate::bridge::{BackendHandle, UiEvent, UiEvents};
use crate::layout::{clamp_sidebar, title_fit, Layout, SIDEBAR_DEFAULT};
use crate::look::{AppData, Lt};
use crate::menu_tree::{self, Kind, Node};
use crate::readouts::{
    channel_label, channel_readout, format_auto, gauge_readout, Level, RateMeter, Readout,
};
use crate::settings_view;
use crate::tabs::{Content, Tabs};
use crate::theme::text;
use crate::ui::{bar_button, bar_separator, dot, note, page_heading};

/// Realtime stream interval asked of the backend, in milliseconds.
const STREAM_INTERVAL_MS: u64 = 50;
const TITLE_BAR_HEIGHT: f32 = 52.0;
const TREE_INDENT: f32 = 20.0;

const SIDEBAR_TOOLTIP: &str = if cfg!(target_os = "macos") {
    "Show or hide the sidebar (⌘\\ or ⌃⌘S)"
} else {
    "Show or hide the sidebar (Ctrl+\\)"
};

/// Where macOS draws the traffic lights in the 52 px title bar.
pub fn traffic_lights() -> Point<Pixels> {
    point(px(16.), px((TITLE_BAR_HEIGHT - 16.) / 2.))
}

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
    filter: Entity<InputState>,
    /// Folders open (the default) or closed, for the expand/collapse-all button.
    expand_all: bool,
    tabs: Tabs,
    /// The tab strip's sideways scroll, and the (active tab, tab count) it
    /// last scrolled into view for.
    tab_scroll: ScrollHandle,
    tab_scrolled_to: Option<(usize, usize)>,
    layout: Layout,
    /// The sidebar's edge is being dragged.
    resizing: bool,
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
        layout: Layout,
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
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter"));
        cx.subscribe_in(&filter, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.refresh_tree(cx);
            }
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
            filter,
            expand_all: true,
            tabs: Tabs::default(),
            tab_scroll: ScrollHandle::new(),
            tab_scrolled_to: None,
            layout,
            resizing: false,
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
        self.tabs.close_ini_tabs();
        self.refresh_tree(cx);
        #[cfg(debug_assertions)]
        self.debug_open(cx);
    }

    /// Rebuild the sidebar from the INI tree, the filter and expand-all.
    /// While filtering, every folder is open so the matches show.
    fn refresh_tree(&mut self, cx: &mut Context<Self>) {
        let query = self.filter.read(cx).value().to_string();
        let shown = menu_tree::filter(&self.nodes, &query);
        let expanded = self.expand_all || !query.trim().is_empty();
        let items: Vec<TreeItem> = shown.iter().map(|n| tree_item(n, expanded)).collect();
        self.tree.update(cx, |tree, cx| tree.set_items(items, cx));
        cx.notify();
    }

    fn toggle_expand_all(&mut self, cx: &mut Context<Self>) {
        self.expand_all = !self.expand_all;
        self.refresh_tree(cx);
    }

    /// Debug builds: `LIBRETUNE_DEBUG_OPEN="Settings,Trigger"` opens those
    /// tabs at start (sidebar labels, or `Settings`), for screenshots.
    #[cfg(debug_assertions)]
    fn debug_open(&mut self, cx: &mut Context<Self>) {
        let Ok(list) = std::env::var("LIBRETUNE_DEBUG_OPEN") else {
            return;
        };
        for label in list.split(',').map(str::trim) {
            if label == "Settings" {
                self.tabs.open(Content::Settings, "Settings");
            } else if let Some(path) = menu_tree::path_to_label(&self.nodes, label) {
                self.open_node(path.last().expect("a path ends at the node"), cx);
            }
        }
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

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.tabs.open(Content::Settings, "Settings");
        cx.notify();
    }

    pub fn close_tab(&mut self, cx: &mut Context<Self>) {
        if self.tabs.close_active() {
            cx.notify();
        }
    }

    pub fn cycle_tab(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.tabs.cycle(forward);
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.layout.sidebar_visible = !self.layout.sidebar_visible;
        self.save_layout(cx);
        cx.notify();
    }

    fn set_sidebar_width(&mut self, width: f32, cx: &mut Context<Self>) {
        let width = clamp_sidebar(width);
        if width != self.layout.sidebar_width {
            self.layout.sidebar_width = width;
            cx.notify();
        }
    }

    fn save_layout(&self, cx: &App) {
        if let Some(AppData(dir)) = cx.try_global::<AppData>() {
            if let Err(e) = self.layout.save(dir) {
                eprintln!("could not save the window layout: {e}");
            }
        }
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

    fn title_bar(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let fit = title_fit(
            f32::from(window.viewport_size().width),
            lt.look.text_size.scale(),
        );
        let demo = self.status.as_ref().is_some_and(|s| s.demo_mode);
        let live = self.rate.per_second(Instant::now()) > 0;
        let name = if demo { "Demo ECU" } else { "No project" };
        let signature = self
            .status
            .as_ref()
            .and_then(|s| s.signature.clone().or_else(|| s.ini_name.clone()))
            .unwrap_or_else(|| "Starting…".into());
        let label = |on: bool, text: &'static str| on.then_some(text);
        let bar = TitleBar::new()
            .h(px(TITLE_BAR_HEIGHT))
            .bg(colors.chrome)
            .border_color(colors.border);
        #[cfg(not(target_os = "macos"))]
        let bar = bar.child(self.menu_bar.clone());
        bar.child(
            h_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .gap(px(4.))
                .pr(px(10.))
                .child(
                    bar_button(
                        "toggle-sidebar",
                        icon::SIDEBAR,
                        None,
                        SIDEBAR_TOOLTIP,
                        true,
                        &lt,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
                )
                .child(
                    v_flex()
                        .w(px(if fit.signature { 140. } else { 90. }))
                        .flex_shrink_0()
                        .px(px(6.))
                        .line_height(relative(1.2))
                        .child(
                            div()
                                .text_size(lt.text(text::ROW))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(name),
                        )
                        .when(fit.signature, |col| {
                            col.child(
                                div()
                                    .text_size(lt.text(text::TINY))
                                    .text_color(colors.muted)
                                    .truncate()
                                    .child(signature),
                            )
                        }),
                )
                .child(bar_button(
                    "save",
                    icon::SAVE,
                    label(fit.file_labels, "Save"),
                    "Save tune (M5)",
                    false,
                    &lt,
                ))
                .child(burn_button(fit.file_labels, &lt))
                .when(fit.history, |row| {
                    row.child(bar_separator(&lt))
                        .child(bar_button(
                            "undo",
                            icon::UNDO,
                            None,
                            "Undo (M2)",
                            false,
                            &lt,
                        ))
                        .child(bar_button(
                            "redo",
                            icon::REDO,
                            None,
                            "Redo (M2)",
                            false,
                            &lt,
                        ))
                })
                .child(bar_separator(&lt))
                .child(
                    bar_button(
                        "dashboard",
                        icon::DASHBOARD,
                        label(fit.view_labels, "Dashboard"),
                        "Show the dashboard",
                        true,
                        &lt,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tabs.open(Content::Dashboard, "Dashboard");
                        cx.notify();
                    })),
                )
                .child(bar_button(
                    "autotune",
                    icon::AUTOTUNE,
                    label(fit.view_labels, "AutoTune"),
                    "AutoTune (M7)",
                    false,
                    &lt,
                ))
                .child(bar_button(
                    "log",
                    icon::LOG,
                    label(fit.view_labels, "Log"),
                    "Data logging (M6)",
                    false,
                    &lt,
                ))
                .child(div().flex_1().min_w_0())
                .child(connection_pill(demo, live, fit.pill_text, &lt))
                .child(search_button(fit.search_prompt, &lt)),
        )
    }

    // ---- sidebar ---------------------------------------------------------

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let this = cx.entity().downgrade();
        let nodes = self.nodes.clone();
        let active_target = match &self.tabs.active().content {
            Content::Ini { target, .. } => Some(target.clone()),
            _ => None,
        };
        let row_size = lt.text(text::ROW);
        let row_height = lt.metrics.tree;
        let expand_all = self.expand_all;
        let resize_handle = self.resize_handle(&lt, cx);
        v_flex()
            .relative()
            .w(px(self.layout.sidebar_width))
            .h_full()
            .flex_shrink_0()
            .bg(colors.panel)
            .border_r_1()
            .border_color(colors.border)
            .gap(px(8.))
            .px(px(8.))
            .py(px(10.))
            .child(
                h_flex()
                    .gap(px(6.))
                    .flex_shrink_0()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h(px(30.))
                            .pl(px(10.))
                            .gap(px(4.))
                            .border_1()
                            .border_color(colors.border)
                            .rounded(px(7.))
                            .bg(colors.bg)
                            .text_size(lt.text(text::CONTROL))
                            .text_color(colors.faint)
                            .child(
                                Icon::empty()
                                    .path(icon::SEARCH)
                                    .size(px(14.))
                                    .text_color(colors.faint),
                            )
                            .child(
                                Input::new(&self.filter)
                                    .appearance(false)
                                    .cleanable(true)
                                    .h(px(28.)),
                            ),
                    )
                    .child(
                        bar_button(
                            "expand-all",
                            if expand_all {
                                icon::COLLAPSE_ALL
                            } else {
                                icon::EXPAND_ALL
                            },
                            None,
                            if expand_all {
                                "Collapse all"
                            } else {
                                "Expand all"
                            },
                            true,
                            &lt,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_expand_all(cx))),
                    ),
            )
            .child(div().flex_1().min_h_0().child(tree(
                &self.tree,
                move |ix, entry, _selected, _window, _cx| {
                    let item = entry.item();
                    let id = item.id.to_string();
                    let node = menu_tree::find(&nodes, &id);
                    let kind = node.map(|n| n.kind).unwrap_or(Kind::Group);
                    let enabled = node.is_none_or(|n| n.enabled);
                    let active = kind != Kind::Group
                        && node.is_some_and(|n| Some(&n.target) == active_target.as_ref());
                    let top_group = kind == Kind::Group && entry.depth() == 0;
                    let icon_color = if active { colors.accent } else { colors.faint };
                    let this = this.clone();
                    ListItem::new(ix)
                        .h(px(row_height))
                        .p_0()
                        .rounded(px(6.))
                        .when(active, |row| row.bg(colors.accent_tint))
                        .child(
                            h_flex()
                                .w_full()
                                .h_full()
                                .gap(px(8.))
                                .pl(px(8. + entry.depth() as f32 * TREE_INDENT))
                                .pr(px(8.))
                                .text_size(row_size)
                                .text_color(if enabled { colors.text } else { colors.faint })
                                .when(top_group || active, |row| {
                                    row.font_weight(FontWeight::SEMIBOLD)
                                })
                                .child(
                                    Icon::empty()
                                        .path(kind_icon(kind))
                                        .size(px(15.))
                                        .text_color(icon_color),
                                )
                                .child(div().truncate().child(item.label.clone())),
                        )
                        .on_click(move |_, _, cx| {
                            let id = id.clone();
                            let _ = this.update(cx, |w, cx| w.open_node(&id, cx));
                        })
                },
            )))
            .child(resize_handle)
    }

    /// The sidebar's right edge: drag to resize, double-click for the
    /// default width.
    fn resize_handle(&self, lt: &Lt, cx: &mut Context<Self>) -> impl IntoElement {
        let grip = lt.colors.accent.opacity(0.5);
        div()
            .id("sidebar-resize")
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(px(5.))
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(move |s| s.bg(grip))
            .when(self.resizing, move |d| d.bg(grip))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.resizing = true;
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                if event.click_count() >= 2 {
                    this.set_sidebar_width(SIDEBAR_DEFAULT, cx);
                    this.save_layout(cx);
                }
            }))
    }

    fn finish_resize(&mut self, cx: &mut Context<Self>) {
        if self.resizing {
            self.resizing = false;
            self.save_layout(cx);
            cx.notify();
        }
    }

    // ---- tabs and content ------------------------------------------------

    fn tab_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let active = self.tabs.active_index();
        // Bring the active tab into view when it changes (opened, cycled to,
        // or moved); the strip scrolls sideways when the tabs overflow.
        let key = (active, self.tabs.all().len());
        if self.tab_scrolled_to != Some(key) {
            self.tab_scroll.scroll_to_item(active);
            self.tab_scrolled_to = Some(key);
        }
        let count = self.tabs.all().len();
        let tabs = self.tabs.all().iter().enumerate().map(|(i, tab)| {
            let is_active = i == active;
            let closable = tab.closable();
            let dragged = DraggedTab {
                index: i,
                title: tab.title.clone().into(),
                icon: content_icon(&tab.content),
                lt: lt.clone(),
            };
            h_flex()
                .id(("tab", i))
                .relative()
                .flex_shrink_0()
                .h_full()
                .gap(px(8.))
                .px(px(12.))
                .border_r_1()
                .border_color(colors.border)
                .text_size(lt.text(text::CONTROL))
                .whitespace_nowrap()
                .when(is_active, |t| {
                    t.bg(colors.panel).text_color(colors.text).child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(2.))
                            .bg(colors.accent),
                    )
                })
                .when(!is_active, |t| {
                    t.text_color(colors.muted)
                        .hover(|s| s.text_color(colors.text))
                })
                .child(
                    Icon::empty()
                        .path(content_icon(&tab.content))
                        .size(px(14.))
                        .text_color(if is_active {
                            colors.accent
                        } else {
                            colors.faint
                        }),
                )
                .child(tab.title.clone())
                .when(closable, |t| {
                    t.child(
                        div()
                            .id(("close-tab", i))
                            .flex()
                            .rounded(px(4.))
                            .text_color(colors.faint)
                            .hover(|s| s.bg(colors.raised).text_color(colors.text))
                            .child(Icon::empty().path(icon::CLOSE).size(px(13.)))
                            .tooltip(|window, cx| Tooltip::new("Close (⌘W)").build(window, cx))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tabs.close(i);
                                cx.notify();
                            })),
                    )
                })
                // Middle-click closes, as in browsers.
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this, _, _, cx| {
                        if this.tabs.close(i) {
                            cx.notify();
                        }
                    }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tabs.activate(i);
                    cx.notify();
                }))
                .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(colors.accent_tint))
                .on_drop(cx.listener(move |this, dragged: &DraggedTab, _, cx| {
                    this.tabs.move_tab(dragged.index, i);
                    cx.notify();
                }))
        });
        h_flex()
            .h(px(lt.metrics.tab))
            .flex_shrink_0()
            .bg(colors.chrome)
            .border_b_1()
            .border_color(colors.border)
            .child(
                h_flex()
                    .id("tab-strip")
                    .size_full()
                    .overflow_x_scroll()
                    .track_scroll(&self.tab_scroll)
                    .children(tabs)
                    // The empty space after the last tab: dropping here moves a tab last.
                    .child(
                        div()
                            .id("tab-strip-end")
                            .flex_1()
                            .min_w(px(32.))
                            .h_full()
                            .drag_over::<DraggedTab>(move |style, _, _, _| {
                                style.bg(colors.accent_tint)
                            })
                            .on_drop(cx.listener(move |this, dragged: &DraggedTab, _, cx| {
                                this.tabs.move_tab(dragged.index, count);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        let lt = Lt::get(cx).clone();
        let page = match self.tabs.active().content.clone() {
            Content::Dashboard => self.dashboard(&lt).into_any_element(),
            Content::Settings => settings_view::render(cx).into_any_element(),
            Content::Ini { kind, target } => {
                placeholder(&self.tabs.active().title, kind, &target, &lt).into_any_element()
            }
        };
        v_flex()
            .size_full()
            .px(px(20.))
            .py(px(18.))
            .gap(px(12.))
            .bg(lt.colors.bg)
            .child(page)
            .into_any_element()
    }

    fn dashboard(&self, lt: &Lt) -> impl IntoElement {
        let colors = lt.colors;
        h_flex()
            .flex_wrap()
            .content_start()
            .gap(px(12.))
            .children(self.readouts().into_iter().map(|r| {
                let value_color = match r.level {
                    Level::Normal => colors.text,
                    Level::Warn => colors.warn,
                    Level::Danger => colors.danger,
                };
                v_flex()
                    .w(px(220.))
                    .px(px(14.))
                    .py(px(12.))
                    .gap(px(4.))
                    .rounded(px(10.))
                    .bg(colors.panel)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .text_size(lt.text(text::SMALL))
                            .text_color(colors.muted)
                            .child(r.label),
                    )
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_family(text::NUM_FONT)
                                    .text_size(lt.text(text::NUM_XL))
                                    .line_height(relative(1.1))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(value_color)
                                    .child(r.value),
                            )
                            .child(
                                div()
                                    .text_size(lt.text(text::SMALL))
                                    .text_color(colors.muted)
                                    .child(r.units),
                            ),
                    )
            }))
    }

    // ---- status bar ------------------------------------------------------

    fn status_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let rate = self.rate.per_second(Instant::now());
        let demo = self.status.as_ref().is_some_and(|s| s.demo_mode);
        let (color, state) = match (&self.error, rate > 0) {
            (Some(e), _) => (colors.danger, e.clone()),
            (None, true) if demo => (colors.ok, "Demo ECU".to_string()),
            (None, true) => (colors.ok, "Connected".to_string()),
            (None, false) => (colors.faint, "Not connected".to_string()),
        };
        let channels = self
            .channels
            .iter()
            .map(|name| {
                let label = channel_label(name, &self.gauges, &self.channel_info);
                let value = self
                    .values
                    .get(name)
                    .map(|v| format_auto(*v))
                    .unwrap_or_else(|| "—".into());
                format!("{label} {value}")
            })
            .collect::<Vec<_>>()
            .join(" · ");
        h_flex()
            .h(px(28.))
            .flex_shrink_0()
            .px(px(12.))
            .gap(px(14.))
            .bg(colors.chrome)
            .border_t_1()
            .border_color(colors.border)
            .text_size(lt.text(text::SMALL))
            .text_color(colors.muted)
            .whitespace_nowrap()
            .child(h_flex().gap(px(6.)).child(dot(color)).child(state))
            .child(div().flex_1())
            .child(div().font_family(text::NUM_FONT).truncate().child(channels))
            .child(
                div()
                    .font_family(text::NUM_FONT)
                    .child(format!("{rate} Hz")),
            )
            .child(concat!("v", env!("CARGO_PKG_VERSION")))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keep the rate display honest when updates stop arriving.
        cx.on_next_frame(window, |_, _, cx| cx.notify());
        let lt = Lt::get(cx).clone();
        let title_bar = self.title_bar(window, cx);
        let sidebar = self.layout.sidebar_visible.then(|| self.sidebar(cx));
        let tab_bar = self.tab_bar(cx);
        let content = self.content(cx);
        let status_bar = self.status_bar(cx);
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .key_context("Workspace")
            // Dragging the sidebar's edge: the pointer may be anywhere.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if !this.resizing {
                    return;
                }
                if event.pressed_button == Some(MouseButton::Left) {
                    this.set_sidebar_width(f32::from(event.position.x), cx);
                } else {
                    this.finish_resize(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_resize(cx)),
            )
            .when(self.resizing, |root| {
                root.cursor(CursorStyle::ResizeLeftRight)
            })
            .font_family(text::UI_FONT)
            .text_size(lt.body())
            .line_height(relative(1.4))
            .bg(lt.colors.bg)
            .text_color(lt.colors.text)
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

/// A tab being dragged to a new place; also draws itself under the pointer.
#[derive(Clone)]
struct DraggedTab {
    index: usize,
    title: SharedString,
    icon: &'static str,
    lt: Lt,
}

impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let colors = self.lt.colors;
        h_flex()
            .h(px(self.lt.metrics.tab))
            .px(px(12.))
            .gap(px(8.))
            .rounded(px(6.))
            .bg(colors.panel)
            .border_1()
            .border_color(colors.border_strong)
            .shadow_md()
            .font_family(text::UI_FONT)
            .text_size(self.lt.text(text::CONTROL))
            .text_color(colors.text)
            .opacity(0.9)
            .child(
                Icon::empty()
                    .path(self.icon)
                    .size(px(14.))
                    .text_color(colors.accent),
            )
            .child(self.title.clone())
    }
}

/// The window's commands, handled at the app level so they work wherever the
/// focus is (or when nothing has it).
pub fn install_actions(workspace: WeakEntity<Workspace>, cx: &mut App) {
    fn on<A: Action>(
        workspace: &WeakEntity<Workspace>,
        cx: &mut App,
        run: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static,
    ) {
        let workspace = workspace.clone();
        cx.on_action(move |_: &A, cx| {
            let _ = workspace.update(cx, |w, cx| run(w, cx));
        });
    }
    on::<OpenSettings>(&workspace, cx, |w, cx| w.open_settings(cx));
    on::<CloseTab>(&workspace, cx, |w, cx| w.close_tab(cx));
    on::<NextTab>(&workspace, cx, |w, cx| w.cycle_tab(true, cx));
    on::<PreviousTab>(&workspace, cx, |w, cx| w.cycle_tab(false, cx));
    on::<ToggleSidebar>(&workspace, cx, |w, cx| w.toggle_sidebar(cx));
}

fn tree_item(node: &Node, expanded: bool) -> TreeItem {
    TreeItem::new(node.id.clone(), node.label.clone())
        .disabled(!node.enabled)
        .expanded(expanded && node.kind == Kind::Group)
        .children(node.children.iter().map(|n| tree_item(n, expanded)))
}

fn burn_button(with_label: bool, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    h_flex()
        .id("burn")
        .flex_shrink_0()
        .h(px(28.))
        .px(px(if with_label { 10. } else { 7. }))
        .gap(px(6.))
        .rounded(px(6.))
        .bg(colors.accent)
        .text_color(colors.on_accent)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(lt.text(text::CONTROL))
        .opacity(0.45)
        .child(Icon::empty().path(icon::BURN).size(px(15.)))
        .when(with_label, |b| b.child("Burn"))
        .tooltip(|window, cx| Tooltip::new("Burn to ECU (M5)").build(window, cx))
}

fn connection_pill(demo: bool, live: bool, with_text: bool, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    let (color, label) = match (live, demo) {
        (true, true) => (colors.ok, "Demo ECU · simulated"),
        (true, false) => (colors.ok, "Connected"),
        (false, _) => (colors.faint, "Offline"),
    };
    h_flex()
        .id("connection")
        .flex_shrink_0()
        .gap(px(8.))
        .h(px(26.))
        .px(px(10.))
        .mr(px(10.))
        .rounded_full()
        .border_1()
        .border_color(colors.border)
        .text_size(lt.text(text::SMALL))
        .whitespace_nowrap()
        .child(dot(color))
        .when(with_text, |pill| pill.child(label))
        .when(!with_text, |pill| {
            pill.tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        })
}

/// The command search (arrives later in M1); shown as the design draws it.
fn search_button(with_prompt: bool, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    h_flex()
        .id("command-search")
        .flex_shrink_0()
        .gap(px(8.))
        .h(px(28.))
        .px(px(10.))
        .rounded(px(7.))
        .border_1()
        .border_color(colors.border)
        .bg(colors.bg)
        .text_color(colors.faint)
        .text_size(lt.text(text::SMALL))
        .child(Icon::empty().path(icon::SEARCH).size(px(14.)))
        .when(with_prompt, |b| b.child("Search or run a command"))
        .child(
            div()
                .font_family(text::NUM_FONT)
                .text_size(lt.text(text::TINY))
                .child("⌘K"),
        )
        .tooltip(|window, cx| Tooltip::new("Command search arrives later in M1").build(window, cx))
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

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Group => "Menu",
        Kind::Dialog => "Dialog",
        Kind::Table => "Table",
        Kind::Curve => "Curve",
        Kind::Builtin => "Built-in view",
        Kind::Help => "Help topic",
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
    v_flex()
        .gap(px(12.))
        .max_w(px(640.))
        .child(page_heading(
            title.to_string(),
            format!("{} · {target}", kind_name(kind)),
            lt,
        ))
        .child(note(arrives_in(kind), lt))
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
    use super::{arrives_in, front_page_gauges, kind_icon, kind_name, GaugeInfo, Kind};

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
    fn every_openable_kind_has_an_icon_a_name_and_a_milestone() {
        for kind in [
            Kind::Dialog,
            Kind::Table,
            Kind::Curve,
            Kind::Builtin,
            Kind::Help,
        ] {
            assert!(kind_icon(kind).ends_with(".svg"));
            assert!(!kind_name(kind).is_empty());
            assert!(arrives_in(kind).contains('M'), "{kind:?}");
        }
    }
}
