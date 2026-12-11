//! The Settings tab. M1: Appearance (after the canvas's `Appearance.dc.html`).
//! Later milestones add their sections.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app_menus::{SidebarOnLeft, SidebarOnRight};
use crate::layout::Side;
use crate::look::{self, Density, Lt, Mode, TextSize, Variant};
use crate::theme::text;
use crate::ui::{page_heading, segmented};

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

/// `sidebar` is where the sidebar is now (it's the window layout's, not the
/// look's, so the workspace passes it in).
pub fn render(sidebar: Side, cx: &mut App) -> impl IntoElement {
    let lt = Lt::get(cx).clone();
    let look = lt.look.clone();
    let colors = lt.colors;
    v_flex()
        .w_full()
        .max_w(px(760.))
        .gap(px(12.))
        .child(page_heading(
            "Appearance",
            "Changes apply immediately.",
            &lt,
        ))
        .child(
            v_flex()
                .child(row(
                    &lt,
                    "Mode",
                    "Match system switches with macOS, Windows or your desktop.",
                    segmented(
                        "mode",
                        vec![
                            ("Night", Mode::Night),
                            ("Day", Mode::Day),
                            ("Match system", Mode::System),
                        ],
                        look.mode,
                        &lt,
                        |m, cx| look::change(cx, |l| l.mode = m),
                    ),
                ))
                .child(row(
                    &lt,
                    "Theme",
                    "A starting point. Each has a night and a day palette.",
                    segmented(
                        "variant",
                        vec![("Graphite", Variant::Graphite), ("Ink", Variant::Ink)],
                        look.variant,
                        &lt,
                        |v, cx| look::change(cx, |l| l.variant = v),
                    ),
                ))
                .child(row(
                    &lt,
                    "Accent",
                    "Selection, focus and the active tab.",
                    h_flex()
                        .gap(px(8.))
                        .children(ACCENTS.iter().enumerate().map(|(i, (name, seed))| {
                            let selected = look.accent.as_deref() == *seed;
                            let fill = seed
                                .map(crate::theme::Palette::color)
                                .unwrap_or(colors.accent);
                            div()
                                .id(("accent", i))
                                .size(px(26.))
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
                                .on_click(move |_, _, cx| {
                                    look::change(cx, |l| l.accent = seed.map(str::to_string))
                                })
                        })),
                ))
                .child(row(
                    &lt,
                    "Density",
                    "Compact fits about 20 % more table rows on screen.",
                    segmented(
                        "density",
                        vec![
                            ("Comfortable", Density::Comfortable),
                            ("Compact", Density::Compact),
                        ],
                        look.density,
                        &lt,
                        |d, cx| look::change(cx, |l| l.density = d),
                    ),
                ))
                .child(row(
                    &lt,
                    "Text size",
                    "Scales all text. Also ⌘+ and ⌘− (Ctrl on Windows and Linux).",
                    segmented(
                        "text-size",
                        TextSize::ALL.iter().map(|t| (t.label(), *t)).collect(),
                        look.text_size,
                        &lt,
                        |t, cx| look::change(cx, |l| l.text_size = t),
                    ),
                ))
                .child(row(
                    &lt,
                    "Sidebar",
                    "Which side of the window the menus tree is on. Also in View.",
                    segmented(
                        "sidebar-side",
                        vec![("Left", Side::Left), ("Right", Side::Right)],
                        sidebar,
                        &lt,
                        |side, cx| match side {
                            Side::Left => cx.dispatch_action(&SidebarOnLeft),
                            Side::Right => cx.dispatch_action(&SidebarOnRight),
                        },
                    ),
                )),
        )
}

/// A setting: its name and hint on the left, the control on the right.
fn row(
    lt: &Lt,
    title: &'static str,
    hint: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    let colors = lt.colors;
    // In a narrow pane the control wraps under its name instead of being
    // clipped.
    h_flex()
        .w_full()
        .flex_wrap()
        .justify_between()
        .gap_x(px(16.))
        .gap_y(px(10.))
        .py(px(14.))
        .border_b_1()
        .border_color(colors.border)
        .child(
            v_flex()
                .flex_1()
                .min_w(px(200.))
                .gap(px(2.))
                .child(div().text_size(lt.text(text::ROW)).child(title))
                .child(
                    div()
                        .max_w(px(300.))
                        .text_size(lt.text(text::SMALL))
                        .text_color(colors.muted)
                        .line_height(relative(1.4))
                        .child(hint),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}
