//! The Settings tab. M1: Appearance. Later milestones add their sections.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex, Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::look::{self, Density, Lt, Mode, TextSize, Variant};
use crate::theme::text;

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

pub fn render(cx: &mut App) -> impl IntoElement {
    let lt = Lt::get(cx).clone();
    let look = lt.look.clone();
    let colors = lt.colors;
    v_flex()
        .w_full()
        .max_w(px(720.))
        .p_6()
        .gap_5()
        .child(
            div()
                .text_size(lt.text(text::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Appearance"),
        )
        .child(row(
            &lt,
            "Theme",
            "Graphite is neutral grey; Ink is a deeper blue-black.",
            segmented(
                "variant",
                [("Graphite", Variant::Graphite), ("Ink", Variant::Ink)],
                look.variant,
                |look, v| look.variant = v,
            ),
        ))
        .child(row(
            &lt,
            "Night or day",
            "Follow System switches with macOS, Windows or your desktop.",
            segmented(
                "mode",
                [
                    ("Follow System", Mode::System),
                    ("Night", Mode::Night),
                    ("Day", Mode::Day),
                ],
                look.mode,
                |look, m| look.mode = m,
            ),
        ))
        .child(row(
            &lt,
            "Density",
            "Compact fits more rows on screen.",
            segmented(
                "density",
                [
                    ("Comfortable", Density::Comfortable),
                    ("Compact", Density::Compact),
                ],
                look.density,
                |look, d| look.density = d,
            ),
        ))
        .child(row(
            &lt,
            "Text size",
            "Also ⌘+ and ⌘− (Ctrl on Windows and Linux).",
            segmented(
                "text-size",
                TextSize::ALL.map(|t| (t.label(), t)),
                look.text_size,
                |look, t| look.text_size = t,
            ),
        ))
        .child(row(
            &lt,
            "Accent",
            "Selection, focus and the active tab.",
            h_flex()
                .gap_2()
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
                            move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(name).build(window, cx)
                            }
                        })
                        .on_click(move |_, _, cx| {
                            look::change(cx, |look| look.accent = seed.map(str::to_string))
                        })
                })),
        ))
}

fn row(
    lt: &Lt,
    title: &'static str,
    hint: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    let colors = lt.colors;
    h_flex()
        .w_full()
        .gap_6()
        .py_3()
        .border_b_1()
        .border_color(colors.border)
        .child(
            v_flex()
                .flex_1()
                .gap_0p5()
                .child(
                    div()
                        .text_size(lt.text(text::BODY))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(lt.text(text::CAPTION))
                        .text_color(colors.muted)
                        .child(hint),
                ),
        )
        .child(control)
}

/// A row of buttons, one per choice; the current one is selected.
fn segmented<T: Copy + PartialEq + 'static, const N: usize>(
    id: &'static str,
    choices: [(&'static str, T); N],
    current: T,
    set: fn(&mut look::Look, T),
) -> impl IntoElement {
    h_flex().gap_1().children(
        choices
            .into_iter()
            .enumerate()
            .map(move |(i, (label, value))| {
                Button::new((id, i))
                    .label(label)
                    .small()
                    .when(value == current, |b| b.primary())
                    .when(value != current, |b| b.ghost())
                    .selected(value == current)
                    .on_click(move |_, _, cx| look::change(cx, |look| set(look, value)))
            }),
    )
}
