//! The Settings view, after the canvas's `Appearance.dc.html`: not a tab but
//! a view of its own that takes over the main window under the title bar,
//! with a section list and a search box on the left and the section's page
//! on the right. ⌘, opens it; Esc, ⌘W, ⌘, or the back button close it.
//!
//! What sections and settings exist, and searching them, is
//! [`crate::settings_model`]; this file draws them.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex, Disableable as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::assets::icon;
use crate::keys;
use crate::layout::Side;
use crate::look::{self, Density, Look, Lt, Mode, TextSize, Variant};
use crate::notify::{self, Kind as Toast};
use crate::settings_model::{self, Section, Setting, Topic};
use crate::status_channels;
use crate::theme::{text, Colors};
use crate::ui::{note, page_heading, segmented};
use crate::units::{self, Units};
use crate::workspace::Workspace;
use libretune_core::display_units::{Fuel, Mixture, Preset, Pressure, Speed, Temperature};
use libretune_core::hotkeys::{self, Group};

/// Accent choices: (name, seed). `None` is the theme's own.
pub const ACCENTS: [(&str, Option<&str>); 7] = [
    ("Theme", None),
    ("Blue", Some("#4c8dff")),
    ("Teal", Some("#22b5a5")),
    ("Green", Some("#4fb35f")),
    ("Amber", Some("#e0a031")),
    ("Coral", Some("#e5604f")),
    ("Violet", Some("#9a7cf0")),
];

pub struct SettingsView {
    focus: FocusHandle,
    section: Section,
    search: Entity<InputState>,
    /// The filter over channels that can be added to the status bar.
    channel_search: Entity<InputState>,
    /// The filter over keyboard shortcuts.
    key_filter: Entity<InputState>,
    /// The shortcut whose new keys are being pressed.
    recording: Option<&'static str>,
    /// Keys just pressed for a shortcut that other shortcuts already use:
    /// (shortcut, keys, the ones that have them).
    clash: Option<(&'static str, String, Vec<&'static str>)>,
    /// Takes key presses while recording, before any shortcut sees them.
    _keys: Subscription,
    /// For the window-layout settings (the sidebar's side).
    workspace: WeakEntity<Workspace>,
}

impl SettingsView {
    pub fn new(
        section: Section,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
        cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        // Debug builds: LIBRETUNE_DEBUG_SETTINGS_SEARCH="status bar" opens
        // with that search, for screenshots of settings low on a page.
        #[cfg(debug_assertions)]
        if let Ok(query) = std::env::var("LIBRETUNE_DEBUG_SETTINGS_SEARCH") {
            search.update(cx, |s, cx| s.set_value(query, window, cx));
        }
        let channel_search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a channel"));
        cx.subscribe(&channel_search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let key_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Find a shortcut"));
        cx.subscribe(&key_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let me = cx.entity().downgrade();
        let keys_sub = cx.intercept_keystrokes(move |event, _, cx| {
            let taken = me
                .update(cx, |view, cx| view.key_pressed(&event.keystroke, cx))
                .unwrap_or(false);
            if taken {
                cx.stop_propagation();
            }
        });
        // The sidebar's side can also change from the View menu.
        if let Some(workspace) = workspace.upgrade() {
            cx.observe(&workspace, |_, _, cx| cx.notify()).detach();
        }
        Self {
            focus,
            section,
            search,
            channel_search,
            key_filter,
            recording: None,
            clash: None,
            _keys: keys_sub,
            workspace,
        }
    }

    pub fn show(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        cx.notify();
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    fn nav(&self, searching: bool, lt: &Lt, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = lt.colors;
        v_flex()
            .w(px(210.))
            .h_full()
            .flex_shrink_0()
            .px(px(10.))
            .py(px(12.))
            .gap(px(2.))
            .bg(colors.panel)
            .border_r_1()
            .border_color(colors.border)
            .child({
                let workspace = self.workspace.clone();
                h_flex()
                    .id("settings-back")
                    .h(px(30.))
                    .mb(px(8.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(colors.raised))
                    .text_size(lt.text(text::ROW))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        Icon::empty()
                            .path(icon::BACK)
                            .size(px(15.))
                            .text_color(colors.muted),
                    )
                    .child("Settings")
                    .tooltip(|window, cx| Tooltip::new("Back to the tune (Esc)").build(window, cx))
                    .on_click(move |_, _, cx| close(&workspace, cx))
            })
            .child(
                h_flex()
                    .h(px(30.))
                    .mb(px(10.))
                    .pl(px(10.))
                    .gap(px(4.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(colors.border)
                    .bg(colors.bg)
                    .text_size(lt.text(text::CONTROL))
                    .child(
                        Icon::empty()
                            .path(icon::SEARCH)
                            .size(px(14.))
                            .text_color(colors.faint),
                    )
                    .child(
                        Input::new(&self.search)
                            .appearance(false)
                            .cleanable(true)
                            .h(px(28.)),
                    ),
            )
            .children(Section::ALL.iter().enumerate().map(|(i, section)| {
                let section = *section;
                let active = !searching && section == self.section;
                let built = section.arrives().is_none();
                let search = self.search.clone();
                h_flex()
                    .id(("section", i))
                    .h(px(30.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .text_size(lt.text(text::ROW))
                    .cursor_pointer()
                    .text_color(if built || active {
                        colors.text
                    } else {
                        colors.muted
                    })
                    .when(active, |s| {
                        s.bg(colors.accent_tint).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |s| s.hover(|s| s.bg(colors.raised)))
                    .gap(px(10.))
                    .child(
                        Icon::empty()
                            .path(section_icon(section))
                            .size(px(15.))
                            .text_color(if active { colors.accent } else { colors.muted }),
                    )
                    .child(section.label())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        // Picking a section ends a search.
                        search.update(cx, |s, cx| s.set_value("", window, cx));
                        this.show(section, cx);
                    }))
            }))
    }

    fn page(&self, query: &str, lt: &Lt, cx: &mut Context<Self>) -> AnyElement {
        if !query.is_empty() {
            return self.results(query, lt, cx);
        }
        let section = self.section;
        let rows: Vec<AnyElement> = settings_model::topics(section)
            .map(|t| self.topic_row(t, lt, cx))
            .collect();
        v_flex()
            .gap(px(12.))
            .child(page_heading(section.label(), section.summary(), lt))
            .when_some(section.arrives(), |page, milestone| {
                page.child(note(format!("These settings arrive {milestone}."), lt))
            })
            .child(v_flex().children(rows))
            .into_any_element()
    }

    /// Search results across every section, grouped by section.
    fn results(&self, query: &str, lt: &Lt, cx: &mut Context<Self>) -> AnyElement {
        let found = settings_model::search(query);
        let summary = match found.len() {
            0 => format!("Nothing matches “{query}”."),
            1 => format!("1 setting matches “{query}”."),
            n => format!("{n} settings match “{query}”."),
        };
        let mut groups = Vec::new();
        for section in Section::ALL {
            let rows: Vec<AnyElement> = found
                .iter()
                .filter(|t| t.section == section)
                .map(|t| self.topic_row(t, lt, cx))
                .collect();
            if rows.is_empty() {
                continue;
            }
            groups.push(
                v_flex()
                    .pt(px(14.))
                    .child(
                        div()
                            .text_size(lt.text(text::LABEL))
                            .text_color(lt.colors.muted)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(section.label()),
                    )
                    .children(rows),
            );
        }
        v_flex()
            .child(page_heading("Search", summary, lt))
            .children(groups)
            .into_any_element()
    }

    fn topic_row(&self, topic: &Topic, lt: &Lt, cx: &mut Context<Self>) -> AnyElement {
        let Some(setting) = topic.setting else {
            let arrives = topic.section.arrives().unwrap_or("later");
            return row(
                lt,
                topic.title,
                topic.hint,
                div()
                    .text_size(lt.text(text::SMALL))
                    .text_color(lt.colors.faint)
                    .child(format!("Arrives {arrives}")),
                None,
            )
            .into_any_element();
        };
        let look = lt.look.clone();
        let prefs = Units::get(cx);
        let (control, extra): (AnyElement, Option<AnyElement>) = match setting {
            Setting::StatusBar => {
                let workspace = self.workspace.clone();
                (
                    Button::new("status-defaults")
                        .outline()
                        .small()
                        .label("Use the INI's defaults")
                        .tooltip("Show what the ECU definition suggests")
                        .on_click(move |_, _, cx| {
                            let _ = workspace.update(cx, |w, cx| w.set_status_channels(vec![], cx));
                        })
                        .into_any_element(),
                    Some(self.status_channels_editor(lt, cx).into_any_element()),
                )
            }
            Setting::Shortcuts => {
                let changed = !hotkeys::changes(&keys::custom(cx)).is_empty();
                (
                    h_flex()
                        .gap(px(8.))
                        .child(
                            Button::new("keys-export")
                                .outline()
                                .small()
                                .label("Export…")
                                .tooltip("Save your changed shortcuts as JSON")
                                .disabled(!changed)
                                .on_click(|_, window, cx| {
                                    export_shortcuts(window.window_handle(), cx)
                                }),
                        )
                        .child(
                            Button::new("keys-reset-all")
                                .outline()
                                .small()
                                .label("Reset all")
                                .disabled(!changed)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.recording = None;
                                    this.clash = None;
                                    keys::reset_all(cx);
                                    cx.notify();
                                })),
                        )
                        .into_any_element(),
                    Some(self.shortcuts_editor(lt, cx).into_any_element()),
                )
            }
            Setting::UnitPreset => (
                segmented(
                    "unit-preset",
                    vec![
                        ("Metric", Some(Preset::Metric)),
                        ("Imperial", Some(Preset::Imperial)),
                        // Shown when the units below are a mix; picking it
                        // changes nothing.
                        ("Custom", None),
                    ],
                    prefs.preset(),
                    lt,
                    |p, cx| {
                        if let Some(p) = p {
                            units::change(cx, |u| *u = u.with_preset(p));
                        }
                    },
                )
                .into_any_element(),
                None,
            ),
            Setting::Temperature => (
                segmented(
                    "temperature",
                    vec![
                        ("°C", Temperature::Celsius),
                        ("°F", Temperature::Fahrenheit),
                        ("K", Temperature::Kelvin),
                    ],
                    prefs.temperature,
                    lt,
                    |t, cx| units::change(cx, |u| u.temperature = t),
                )
                .into_any_element(),
                None,
            ),
            Setting::Pressure => (
                segmented(
                    "pressure",
                    vec![
                        ("kPa", Pressure::Kpa),
                        ("PSI", Pressure::Psi),
                        ("bar", Pressure::Bar),
                        ("inHg", Pressure::InHg),
                    ],
                    prefs.pressure,
                    lt,
                    |p, cx| units::change(cx, |u| u.pressure = p),
                )
                .into_any_element(),
                None,
            ),
            Setting::Mixture => (
                segmented(
                    "mixture",
                    vec![("AFR", Mixture::Afr), ("λ Lambda", Mixture::Lambda)],
                    prefs.mixture,
                    lt,
                    |m, cx| units::change(cx, |u| u.mixture = m),
                )
                .into_any_element(),
                None,
            ),
            Setting::Speed => (
                segmented(
                    "speed",
                    vec![("km/h", Speed::Kmh), ("mph", Speed::Mph)],
                    prefs.speed,
                    lt,
                    |s, cx| units::change(cx, |u| u.speed = s),
                )
                .into_any_element(),
                None,
            ),
            Setting::Fuel => (
                segmented(
                    "fuel",
                    Fuel::ALL.iter().map(|f| (f.label(), *f)).collect(),
                    prefs.fuel,
                    lt,
                    |f, cx| units::change(cx, |u| u.fuel = f),
                )
                .into_any_element(),
                Some(
                    div()
                        .text_size(lt.text(text::SMALL))
                        .text_color(lt.colors.muted)
                        .child(format!(
                            "λ 1.00 is AFR {:.1} with this fuel.",
                            prefs.fuel.stoich()
                        ))
                        .into_any_element(),
                ),
            ),
            Setting::Mode => (
                segmented(
                    "mode",
                    vec![
                        ("Night", Mode::Night),
                        ("Day", Mode::Day),
                        ("Match system", Mode::System),
                    ],
                    look.mode,
                    lt,
                    |m, cx| look::change(cx, |l| l.mode = m),
                )
                .into_any_element(),
                Some(theme_cards(lt).into_any_element()),
            ),
            Setting::Theme => (
                segmented(
                    "variant",
                    vec![("Graphite", Variant::Graphite), ("Ink", Variant::Ink)],
                    look.variant,
                    lt,
                    |v, cx| look::change(cx, |l| l.variant = v),
                )
                .into_any_element(),
                None,
            ),
            Setting::Accent => (accent_picker(lt).into_any_element(), None),
            Setting::Palette => (
                div().into_any_element(),
                Some(palette(lt).into_any_element()),
            ),
            Setting::Density => (
                segmented(
                    "density",
                    vec![
                        ("Comfortable", Density::Comfortable),
                        ("Compact", Density::Compact),
                    ],
                    look.density,
                    lt,
                    |d, cx| look::change(cx, |l| l.density = d),
                )
                .into_any_element(),
                None,
            ),
            Setting::TextSize => (
                segmented(
                    "text-size",
                    TextSize::ALL.iter().map(|t| (t.label(), *t)).collect(),
                    look.text_size,
                    lt,
                    |t, cx| look::change(cx, |l| l.text_size = t),
                )
                .into_any_element(),
                None,
            ),
            Setting::Sidebar => {
                let side = self
                    .workspace
                    .upgrade()
                    .map_or(Side::Left, |w| w.read(cx).sidebar_side());
                let workspace = self.workspace.clone();
                let me = cx.entity().downgrade();
                (
                    segmented(
                        "sidebar-side",
                        vec![("Left", Side::Left), ("Right", Side::Right)],
                        side,
                        lt,
                        move |side, cx| {
                            let _ = workspace.update(cx, |w, cx| w.set_sidebar_side(side, cx));
                            let _ = me.update(cx, |_, cx| cx.notify());
                        },
                    )
                    .into_any_element(),
                    None,
                )
            }
        };
        row(lt, topic.title, topic.hint, control, extra).into_any_element()
    }
}

impl SettingsView {
    /// While recording, a key press becomes the shortcut's keys: Esc
    /// cancels, Backspace leaves it without keys. Returns whether the press
    /// was taken (so nothing else acts on it).
    fn key_pressed(&mut self, stroke: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.recording else {
            return false;
        };
        if stroke.is_modifier_key() {
            return true;
        }
        let bare = !stroke.modifiers.modified();
        self.recording = None;
        cx.notify();
        match stroke.key.as_str() {
            "escape" if bare => {}
            "backspace" | "delete" if bare => keys::set(id, Some(String::new()), cx),
            _ => {
                let pressed = keys::recorded(stroke, cx.platform_info().os);
                let others = hotkeys::taken_by(id, &pressed, &keys::custom(cx));
                if others.is_empty() {
                    keys::set(id, Some(pressed), cx);
                } else {
                    self.clash = Some((id, pressed, others.iter().map(|s| s.id).collect()));
                }
            }
        }
        true
    }

    /// Every shortcut by group: its keys (click to record new ones), a mark
    /// and a reset button when changed.
    fn shortcuts_editor(&self, lt: &Lt, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = lt.colors;
        let os = cx.platform_info().os;
        let custom = keys::custom(cx);
        let query = self.key_filter.read(cx).value().to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        fn label_of(id: &str) -> &str {
            hotkeys::find(id).map_or(id, |s| s.label)
        }

        let clash = self.clash.clone().map(|(id, pressed, others)| {
            let names = others
                .iter()
                .map(|o| format!("“{}”", label_of(o)))
                .collect::<Vec<_>>()
                .join(", ");
            h_flex()
                .flex_wrap()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(colors.warn_tint)
                .child(div().flex_1().min_w(px(240.)).child(format!(
                    "{} is already used by {names}. Use it for “{}” instead?",
                    keys::display(&pressed, os),
                    label_of(id)
                )))
                .child(
                    Button::new("clash-take")
                        .small()
                        .label("Use it here")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            keys::take(id, pressed.clone(), cx);
                            this.clash = None;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("clash-cancel")
                        .ghost()
                        .small()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clash = None;
                            cx.notify();
                        })),
                )
        });
        // Clashes can only come from a settings file edited by hand.
        let clashes = hotkeys::conflicts(&custom);
        let clashes_note = (!clashes.is_empty()).then(|| {
            div()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(colors.warn_tint)
                .child(
                    clashes
                        .iter()
                        .map(|c| {
                            let names: Vec<_> = c.ids.iter().map(|id| label_of(id)).collect();
                            format!(
                                "{} is used by both {}: only one of them works.",
                                keys::display(&c.keys, os),
                                names.join(" and ")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                )
        });

        let groups: Vec<_> = Group::ALL
            .into_iter()
            .filter_map(|group| {
                let rows: Vec<AnyElement> = keys::in_group(group)
                    .filter(|s| {
                        let shown = hotkeys::keys(s, &custom)
                            .iter()
                            .map(|k| keys::display(k, os).to_lowercase())
                            .collect::<Vec<_>>()
                            .join(" ");
                        let text = format!("{} {} {shown}", s.label.to_lowercase(), s.id);
                        words.iter().all(|w| text.contains(w))
                    })
                    .enumerate()
                    .map(|(n, s)| {
                        div()
                            .when(n > 0, |d| d.border_t_1().border_color(colors.border))
                            .child(self.shortcut_row(s, &custom, os, lt, cx))
                            .into_any_element()
                    })
                    .collect();
                (!rows.is_empty()).then(|| {
                    v_flex()
                        .gap(px(8.))
                        .pt(px(10.))
                        .child(heading(group.label(), None, lt))
                        .child(card(lt).children(rows))
                })
            })
            .collect();
        let nothing_found = groups.is_empty();
        v_flex()
            .w_full()
            .gap(px(10.))
            .children(clash)
            .children(clashes_note)
            .child(search_field(&self.key_filter, lt))
            .children(groups)
            .when(nothing_found, |page| {
                page.child(
                    div()
                        .py(px(16.))
                        .text_color(colors.muted)
                        .child("No shortcut matches the search."),
                )
            })
    }

    fn shortcut_row(
        &self,
        shortcut: &'static hotkeys::Shortcut,
        custom: &HashMap<String, String>,
        os: OperatingSystem,
        lt: &Lt,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = lt.colors;
        let id = shortcut.id;
        let recording = self.recording == Some(id);
        let changed = hotkeys::is_changed(shortcut, custom);
        let keys_now = hotkeys::keys(shortcut, custom);
        let faint = |t: &str| div().text_color(colors.faint).child(t.to_string());
        let shown: AnyElement = if recording {
            div()
                .text_color(colors.accent)
                .child("Press the new keys…")
                .into_any_element()
        } else if keys_now.is_empty() {
            faint("Not set").into_any_element()
        } else {
            let mut alternatives = h_flex().gap(px(6.));
            for (n, k) in keys_now.iter().enumerate() {
                if n > 0 {
                    alternatives = alternatives.child(faint("or"));
                }
                alternatives = alternatives.child(keycaps(&keys::caps(k, os), lt));
            }
            alternatives.into_any_element()
        };
        h_flex()
            .id(("shortcut", id_hash(id)))
            .min_h(px(46.))
            .px(px(14.))
            .gap(px(12.))
            .text_size(lt.text(text::BODY))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(10.))
                    .child(div().truncate().child(shortcut.label))
                    .when(changed, |r| r.child(tag("Changed", colors.accent, lt)))
                    .children(
                        shortcut
                            .arrives
                            .map(|m| tag(format!("Works {m}"), colors.faint, lt)),
                    ),
            )
            .child(
                h_flex()
                    .id(("keys", id_hash(id)))
                    .flex_shrink_0()
                    .min_h(px(32.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if recording {
                        colors.accent
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .when(recording, |k| k.bg(colors.accent_tint))
                    .hover(|k| k.bg(colors.raised))
                    .cursor_pointer()
                    .child(shown)
                    .tooltip(move |window, cx| {
                        let tip = if recording {
                            "Esc cancels, Backspace clears"
                        } else {
                            "Click to change"
                        };
                        Tooltip::new(tip).build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.clash = None;
                        this.recording = if this.recording == Some(id) {
                            None
                        } else {
                            Some(id)
                        };
                        cx.notify();
                    })),
            )
            .child(
                Button::new(("key-reset", id_hash(id)))
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Undo2))
                    .tooltip("Back to the default")
                    .disabled(!changed)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.recording = None;
                        keys::set(id, None, cx);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// The chosen channels (move up, down, remove) beside the ones that can
    /// be added (search, add).
    fn status_channels_editor(&self, lt: &Lt, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = lt.colors;
        let query = self.channel_search.read(cx).value().to_string();
        // (name, readable title) for the chosen channels and the addable
        // ones (at most LISTED of them), and how many could be added.
        let (chosen, chosen_titles, addable, addable_count) = self
            .workspace
            .upgrade()
            .map(|w| {
                let w = w.read(cx);
                let chosen = w.status_channels().to_vec();
                let titles: Vec<String> = chosen.iter().map(|n| w.channel_title(n)).collect();
                let all = status_channels::available(w.channel_info(), &chosen, &query);
                let count = all.len();
                let addable: Vec<(String, String)> = all
                    .into_iter()
                    .take(status_channels::LISTED)
                    .map(|i| (i.name.clone(), w.channel_title(&i.name)))
                    .collect();
                (chosen, titles, addable, count)
            })
            .unwrap_or_default();
        let full = chosen.len() >= status_channels::MAX;
        // The title, with the raw name beside it when they differ.
        let title_and_name = |name: &str, title: &str| {
            if title == name {
                (name.to_string(), None)
            } else {
                (title.to_string(), Some(name.to_string()))
            }
        };
        let set = {
            let workspace = self.workspace.clone();
            move |list: Vec<String>, cx: &mut App| {
                let _ = workspace.update(cx, |w, cx| w.set_status_channels(list, cx));
            }
        };
        let column = |title: &'static str, count: usize| {
            v_flex().flex_1().min_w(px(260.)).gap(px(8.)).child(heading(
                title,
                Some(count.to_string()),
                lt,
            ))
        };
        // The shown list also spans the search box's height, so both lists
        // end level.
        let list_box = |id: &'static str, height: f32| {
            card(lt).id(id).h(px(height)).overflow_y_scroll().p(px(4.))
        };
        let name_cell = |title: String, name: Option<String>| {
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(8.))
                .child(div().truncate().child(title))
                .children(name.map(|n| {
                    div()
                        .flex_shrink_0()
                        .text_size(lt.text(text::SMALL))
                        .text_color(colors.faint)
                        .child(n)
                }))
        };
        let row_box = |id: ElementId| {
            h_flex()
                .id(id)
                .flex_shrink_0()
                .h(px(36.))
                .px(px(10.))
                .gap(px(4.))
                .rounded(px(6.))
                .text_size(lt.text(text::BODY))
                .hover(|s| s.bg(colors.raised))
        };

        let last = chosen.len().saturating_sub(1);
        let chosen_rows = chosen.iter().enumerate().map(|(i, name)| {
            let (title, shown_name) = title_and_name(name, &chosen_titles[i]);
            // Every row has all three buttons, so they line up; the ones
            // that can't act are disabled.
            let tool = |id: &'static str,
                        icon: IconName,
                        tip: &'static str,
                        list: Vec<String>,
                        enabled: bool| {
                let set = set.clone();
                Button::new((id, i))
                    .ghost()
                    .small()
                    .icon(Icon::new(icon))
                    .tooltip(tip)
                    .disabled(!enabled)
                    .on_click(move |_, _, cx| set(list.clone(), cx))
            };
            let mut without = chosen.clone();
            without.remove(i);
            row_box(("chosen", i).into())
                .child(name_cell(title, shown_name))
                .child(tool(
                    "up",
                    IconName::ChevronUp,
                    "Move up",
                    status_channels::moved(&chosen, i, -1),
                    i > 0,
                ))
                .child(tool(
                    "down",
                    IconName::ChevronDown,
                    "Move down",
                    status_channels::moved(&chosen, i, 1),
                    i < last,
                ))
                .child(tool("remove", IconName::Close, "Remove", without, true))
        });
        let listed = addable.len();
        let addable_rows = addable.into_iter().enumerate().map(|(i, (name, title))| {
            let mut with = chosen.clone();
            with.push(name.clone());
            let set = set.clone();
            let (title, shown_name) = title_and_name(&name, &title);
            let add_row = {
                let (set, with) = (set.clone(), with.clone());
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| set(with.clone(), cx)
            };
            row_box(("addable", i).into())
                .when(!full, |r| r.cursor_pointer().on_click(add_row))
                .child(name_cell(title, shown_name))
                .child(
                    Button::new(("add", i))
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::Plus))
                        .tooltip("Add to the status bar")
                        .disabled(full)
                        .on_click(move |_, _, cx| set(with.clone(), cx)),
                )
        });
        h_flex()
            .w_full()
            .flex_wrap()
            .items_start()
            .gap(px(16.))
            .child(
                column("Shown", chosen.len()).child(
                    list_box("chosen-channels", 364.)
                        .children(chosen_rows)
                        .when(chosen.is_empty(), |l| {
                            l.child(
                                div()
                                    .p(px(10.))
                                    .text_color(colors.muted)
                                    .child("None yet: add some from the list beside."),
                            )
                        }),
                ),
            )
            .child(
                column("Available", addable_count)
                    .child(search_field(&self.channel_search, lt))
                    .child(
                        list_box("addable-channels", 320.)
                            .children(addable_rows)
                            .when(listed == 0, |l| {
                                l.child(
                                    div()
                                        .p(px(10.))
                                        .text_color(colors.muted)
                                        .child("No channel matches the search."),
                                )
                            }),
                    )
                    .children(
                        if full {
                            Some(format!(
                                "The status bar is full: it shows at most {} channels.",
                                status_channels::MAX
                            ))
                        } else if listed < addable_count {
                            Some(format!(
                                "Showing the first {listed}: search to find the rest."
                            ))
                        } else {
                            None
                        }
                        .map(|t| {
                            div()
                                .text_size(lt.text(text::CAPTION))
                                .text_color(colors.muted)
                                .child(t)
                        }),
                    ),
            )
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let query = self.query(cx);
        let nav = self.nav(!query.is_empty(), &lt, cx);
        let page = self.page(&query, &lt, cx);
        let workspace = self.workspace.clone();
        h_flex()
            .size_full()
            .track_focus(&self.focus)
            .key_context("Settings")
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    close(&workspace, cx);
                }
            })
            .bg(colors.bg)
            .child(nav)
            .child(
                div()
                    .id("settings-page")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    // The page column, centred in the space beside the list.
                    .child(
                        div().w_full().flex().justify_center().child(
                            div()
                                .w_full()
                                .max_w(px(820.))
                                .px(px(32.))
                                .py(px(22.))
                                .child(page),
                        ),
                    ),
            )
    }
}

fn section_icon(section: Section) -> &'static str {
    match section {
        Section::General => icon::GENERAL,
        Section::Appearance => icon::APPEARANCE,
        Section::Connection => icon::CONNECTION,
        Section::Units => icon::UNITS,
        Section::DataLogging => icon::LOG,
        Section::AutoTune => icon::AUTOTUNE,
        Section::Assistant => icon::ASSISTANT,
        Section::Keyboard => icon::KEYBOARD,
        Section::Definitions => icon::DEFINITIONS,
    }
}

fn close(workspace: &WeakEntity<Workspace>, cx: &mut App) {
    let _ = workspace.update(cx, |w, cx| w.close_settings(cx));
}

/// A setting: its name and hint on the left, the control on the right, and
/// optionally something under both (theme previews, the palette). In a
/// narrow window the control wraps under the name instead of being clipped.
fn row(
    lt: &Lt,
    title: &'static str,
    hint: &'static str,
    control: impl IntoElement,
    extra: Option<AnyElement>,
) -> impl IntoElement {
    let colors = lt.colors;
    v_flex()
        .w_full()
        .py(px(12.))
        .gap(px(12.))
        .border_b_1()
        .border_color(colors.border)
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .justify_between()
                .gap_x(px(24.))
                .gap_y(px(10.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(200.))
                        .gap(px(2.))
                        .child(div().text_size(lt.text(text::ROW)).child(title))
                        .when(!hint.is_empty(), |c| {
                            c.child(
                                div()
                                    .max_w(px(300.))
                                    .text_size(lt.text(text::SMALL))
                                    .text_color(colors.muted)
                                    .line_height(relative(1.4))
                                    .child(hint),
                            )
                        }),
                )
                .child(div().flex_shrink_0().child(control)),
        )
        .children(extra)
}

/// One card per theme and time of day, drawn in that theme's own colours.
/// Picking one sets the theme and night or day.
fn theme_cards(lt: &Lt) -> impl IntoElement {
    let look = lt.look.clone();
    let colors = lt.colors;
    let size = lt.text(text::CONTROL);
    let cards = [
        (Variant::Graphite, true),
        (Variant::Graphite, false),
        (Variant::Ink, true),
        (Variant::Ink, false),
    ];
    h_flex()
        .flex_wrap()
        .gap(px(12.))
        .children(
            cards
                .into_iter()
                .enumerate()
                .map(move |(i, (variant, night))| {
                    let selected = look.variant == variant
                        && match look.mode {
                            Mode::Night => night,
                            Mode::Day => !night,
                            Mode::System => true,
                        };
                    let name = match variant {
                        Variant::Graphite => "Graphite",
                        Variant::Ink => "Ink",
                    };
                    let label = format!("{name} · {}", if night { "night" } else { "day" });
                    v_flex()
                        .id(("theme-card", i))
                        .w(px(180.))
                        .rounded(px(9.))
                        .overflow_hidden()
                        .border_2()
                        .border_color(if selected {
                            colors.accent
                        } else {
                            colors.border
                        })
                        .cursor_pointer()
                        .child(theme_preview(&look.colors_for(variant, night)))
                        .child(div().px(px(10.)).py(px(6.)).text_size(size).child(label))
                        .on_click(move |_, _, cx| {
                            look::change(cx, |l| {
                                l.variant = variant;
                                l.mode = if night { Mode::Night } else { Mode::Day };
                            })
                        })
                }),
        )
}

/// A tiny window in `c`'s colours: sidebar, heading, heatmap, a button.
fn theme_preview(c: &Colors) -> impl IntoElement {
    const PATTERN: [[usize; 8]; 4] = [
        [0, 2, 4, 6, 0, 2, 4, 6],
        [3, 5, 7, 1, 3, 5, 7, 1],
        [6, 0, 2, 4, 6, 0, 2, 4],
        [1, 3, 5, 7, 1, 3, 5, 7],
    ];
    let heat = c.heat;
    let bar = |color: Hsla| div().h(px(4.)).rounded(px(2.)).bg(color);
    h_flex()
        .h(px(84.))
        .bg(c.bg)
        .child(
            v_flex()
                .w(px(40.))
                .h_full()
                .gap(px(5.))
                .px(px(6.))
                .py(px(8.))
                .bg(c.panel)
                .border_r_1()
                .border_color(c.border)
                .children([c.border, c.border, c.accent, c.border, c.border].map(bar)),
        )
        .child(
            v_flex()
                .flex_1()
                .gap(px(6.))
                .p(px(8.))
                .child(
                    div()
                        .h(px(5.))
                        .w(relative(0.6))
                        .rounded(px(2.))
                        .bg(c.text.opacity(0.8)),
                )
                .child(v_flex().gap(px(2.)).children(PATTERN.map(|line| {
                    h_flex().gap(px(2.)).children(
                        line.map(|i| div().flex_1().h(px(8.)).rounded(px(2.)).bg(heat[i])),
                    )
                })))
                .child(div().h(px(12.)).w(px(34.)).rounded(px(3.)).bg(c.accent)),
        )
}

fn accent_picker(lt: &Lt) -> impl IntoElement {
    let look = lt.look.clone();
    let colors = lt.colors;
    // The theme's own accent, for the "Theme" swatch.
    let own = Look {
        accent: None,
        ..look.clone()
    }
    .colors_for(look.variant, colors.dark)
    .accent;
    h_flex()
        .gap(px(8.))
        .children(ACCENTS.iter().enumerate().map(move |(i, (name, seed))| {
            let selected = look.accent.as_deref() == *seed;
            let fill = seed.map(crate::theme::Palette::color).unwrap_or(own);
            div()
                .id(("accent", i))
                .size(px(24.))
                .rounded_full()
                .border_2()
                .border_color(if selected { colors.text } else { colors.border })
                .p(px(3.))
                .cursor_pointer()
                .child(div().size_full().rounded_full().bg(fill))
                .tooltip({
                    let name = *name;
                    move |window, cx| Tooltip::new(name).build(window, cx)
                })
                .on_click(move |_, _, cx| look::change(cx, |l| l.accent = seed.map(str::to_string)))
        }))
        .child(
            h_flex()
                .ml(px(4.))
                .h(px(28.))
                .px(px(10.))
                .gap(px(8.))
                .rounded(px(6.))
                .border_1()
                .border_color(colors.border)
                .bg(colors.bg)
                .font_family(text::NUM_FONT)
                .text_size(lt.text(text::CONTROL))
                .child(div().size(px(12.)).rounded(px(3.)).bg(colors.accent))
                .child(hex(colors.accent)),
        )
}

/// The theme's night and day palettes with the current accent.
fn palette(lt: &Lt) -> impl IntoElement {
    const NAMES: [&str; 8] = [
        "Background",
        "Panel",
        "Raised",
        "Border",
        "Muted text",
        "Text",
        "Accent",
        "Accent tint",
    ];
    let look = lt.look.clone();
    let colors = lt.colors;
    let caption = lt.text(text::CAPTION);
    let strip = |label: &'static str, night: bool| {
        let c = look.colors_for(look.variant, night);
        let swatches = [
            c.bg,
            c.panel,
            c.raised,
            c.border,
            c.muted,
            c.text,
            c.accent,
            c.accent_tint,
        ];
        h_flex()
            .gap(px(10.))
            .child(
                div()
                    .w(px(44.))
                    .text_size(caption)
                    .text_color(colors.muted)
                    .child(label),
            )
            .child(
                h_flex()
                    .flex_1()
                    .rounded(px(6.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(colors.border)
                    .children(swatches.into_iter().enumerate().map(move |(i, color)| {
                        div().id((label, i)).flex_1().h(px(30.)).bg(color).tooltip(
                            move |window, cx| {
                                Tooltip::new(format!("{} {}", NAMES[i], hex(color)))
                                    .build(window, cx)
                            },
                        )
                    })),
            )
    };
    v_flex()
        .gap(px(6.))
        .child(strip("Night", true))
        .child(strip("Day", false))
        .child(
            h_flex()
                .gap(px(10.))
                .child(div().w(px(44.)))
                .child(h_flex().flex_1().children(NAMES.map(|name| {
                    div()
                        .flex_1()
                        .text_size(lt.text(text::TINY))
                        .text_color(colors.faint)
                        .text_center()
                        .child(name)
                }))),
        )
}

/// `#RRGGBB` for a colour.
fn hex(color: Hsla) -> String {
    let c: Rgba = color.into();
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b))
}

/// A filter box: a full-size field with a search icon.
fn search_field(state: &Entity<InputState>, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    h_flex()
        .w_full()
        .h(px(36.))
        .pl(px(12.))
        .pr(px(4.))
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(colors.border)
        .bg(colors.bg)
        .text_size(lt.text(text::BODY))
        .child(
            Icon::empty()
                .path(icon::SEARCH)
                .size(px(15.))
                .text_color(colors.faint),
        )
        .child(
            Input::new(state)
                .appearance(false)
                .cleanable(true)
                .h(px(34.))
                .flex_1(),
        )
}

/// A heading over a group of rows, with an optional count beside it.
fn heading(title: impl Into<SharedString>, count: Option<String>, lt: &Lt) -> impl IntoElement {
    h_flex()
        .gap(px(8.))
        .items_baseline()
        .child(
            div()
                .text_size(lt.text(text::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(lt.colors.text)
                .child(title.into()),
        )
        .children(count.map(|c| {
            div()
                .text_size(lt.text(text::BODY))
                .text_color(lt.colors.faint)
                .child(c)
        }))
}

/// A bordered card holding rows; rows after the first get a divider.
fn card(lt: &Lt) -> Div {
    v_flex()
        .w_full()
        .rounded(px(10.))
        .border_1()
        .border_color(lt.colors.border)
        .bg(lt.colors.panel)
        .overflow_hidden()
}

/// A small label beside a row's title ("Changed", "Works in M2").
fn tag(text: impl Into<SharedString>, color: Hsla, lt: &Lt) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(5.))
        .border_1()
        .border_color(lt.colors.border)
        .text_size(lt.text(text::SMALL))
        .text_color(color)
        .child(text.into())
}

/// Keys as keycaps; keystrokes of a sequence are spaced apart.
fn keycaps(strokes: &[Vec<String>], lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    h_flex().gap(px(8.)).children(strokes.iter().map(|caps| {
        h_flex().gap(px(4.)).children(caps.iter().map(|cap| {
            div()
                .min_w(px(26.))
                .h(px(26.))
                .px(px(7.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .border_1()
                .border_b_2()
                .border_color(colors.border)
                .bg(colors.raised)
                .text_size(lt.text(text::CONTROL))
                .text_color(colors.text)
                .child(cap.clone())
        }))
    }))
}

/// A number for a shortcut id, for element ids.
fn id_hash(id: &str) -> usize {
    id.bytes()
        .fold(5381usize, |h, b| h.wrapping_mul(33) ^ b as usize)
}

/// Save the changed shortcuts as JSON (`id → keys`), where the user picks.
fn export_shortcuts(window: AnyWindowHandle, cx: &mut App) {
    let changes = hotkeys::changes(&keys::custom(cx));
    let json = serde_json::to_string_pretty(&changes).expect("a map of strings serializes");
    let folder = dirs::document_dir().unwrap_or_else(std::env::temp_dir);
    let picked = cx.prompt_for_new_path(&folder, Some("libretune-shortcuts.json"));
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(path))) = picked.await else {
            return;
        };
        let (kind, message) = match std::fs::write(&path, json) {
            Ok(()) => (
                Toast::Success,
                format!("Exported {} changed shortcuts", changes.len()),
            ),
            Err(e) => (Toast::Error, format!("Couldn't export the shortcuts: {e}")),
        };
        cx.update(|cx| notify::toast(window, kind, message, cx));
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::hex;
    use crate::theme::Palette;

    #[test]
    fn colours_print_as_hex() {
        assert_eq!(hex(Palette::color("#4c8dff")), "#4C8DFF");
        assert_eq!(hex(Palette::color("#000000")), "#000000");
    }
}
