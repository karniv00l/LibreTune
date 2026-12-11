//! The design system's components, one function per `lt.css` class (named
//! in each doc). Views build from these rather than styling their own, so
//! a page looks like the rest of the app; a new kind of control is added
//! here and to `docs/gpui/lt.css` together.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex, Icon, IconName};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::assets::icon;
use crate::look::Lt;
use crate::theme::text;

/// A title-bar button (`.bt button`): 28 px, icon and optional label.
/// Disabled ones are dimmed and ignore the pointer. Add `.on_click` to use it.
pub fn bar_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    label: Option<&'static str>,
    tooltip: &'static str,
    enabled: bool,
    lt: &Lt,
) -> Stateful<Div> {
    let colors = lt.colors;
    h_flex()
        .id(id)
        .flex_shrink_0()
        .h(px(28.))
        .px(px(if label.is_some() { 10. } else { 7. }))
        .gap(px(6.))
        .rounded(px(6.))
        .text_size(lt.text(text::CONTROL))
        .text_color(colors.text)
        .child(
            Icon::empty()
                .path(icon)
                .size(px(15.))
                .text_color(colors.muted),
        )
        .children(label)
        .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
        .when(enabled, |b| {
            b.cursor_pointer().hover(|s| s.bg(colors.raised))
        })
        .when(!enabled, |b| b.opacity(0.45))
}

/// The thin vertical rule between title-bar button groups.
pub fn bar_separator(lt: &Lt) -> impl IntoElement {
    div()
        .w(px(1.))
        .h(px(18.))
        .mx(px(4.))
        .flex_shrink_0()
        .bg(lt.colors.border)
}

/// A page's heading (`h1` 20 px) and one-line subtitle (12.5 px, muted).
pub fn page_heading(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    lt: &Lt,
) -> impl IntoElement {
    v_flex()
        .gap(px(4.))
        .child(
            div()
                .text_size(lt.text(text::DISPLAY))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(relative(1.2))
                .child(title.into()),
        )
        .child(
            div()
                .text_size(lt.text(text::CONTROL))
                .text_color(lt.colors.muted)
                .child(subtitle.into()),
        )
}

/// A quiet information box (`.note`). With a hairline edge (as the design's
/// `.slider` has): by day `raised` is lighter than the page background, so
/// the fill alone vanishes there.
pub fn note(body: impl Into<SharedString>, lt: &Lt) -> impl IntoElement {
    div()
        .px(px(14.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(lt.colors.raised)
        .border_1()
        .border_color(lt.colors.border)
        .text_size(lt.text(text::CONTROL))
        .text_color(lt.colors.muted)
        .line_height(relative(1.5))
        .child(body.into())
}

/// A segmented choice (`.seg`): the current option sits raised on the track.
pub fn segmented<T: Copy + PartialEq + 'static>(
    id: &'static str,
    choices: Vec<(&'static str, T)>,
    current: T,
    lt: &Lt,
    on_pick: impl Fn(T, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let colors = lt.colors;
    let size = lt.text(text::CONTROL);
    h_flex()
        .flex_shrink_0()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(7.))
        .bg(colors.raised)
        // Seen on the page background too (see `note`).
        .border_1()
        .border_color(colors.border)
        .children(
            choices
                .into_iter()
                .enumerate()
                .map(move |(i, (label, value))| {
                    let on = value == current;
                    let pick = on_pick.clone();
                    h_flex()
                        .id((id, i))
                        .h(px(26.))
                        .px(px(10.))
                        .rounded(px(5.))
                        .text_size(size)
                        .cursor_pointer()
                        .when(on, |s| {
                            s.bg(colors.panel)
                                .text_color(colors.text)
                                .border_1()
                                .border_color(colors.border_strong)
                        })
                        .when(!on, |s| {
                            s.text_color(colors.muted)
                                .hover(|h| h.text_color(colors.text))
                        })
                        .child(label)
                        .on_click(move |_, _, cx| pick(value, cx))
                }),
        )
}

/// A status dot (`7 px`).
pub fn dot(color: Hsla) -> impl IntoElement {
    div().size(px(7.)).flex_shrink_0().rounded_full().bg(color)
}

/// A page button (`.btn.page`, 32 px): what pages use. Keep gpui-kit's
/// `.small()` (24 px, `.btn.sm`) for chrome strips only (the tab strip).
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).outline().label(label)
}

/// An icon-only page button (`.btn.ghost.icon.page`, 32 px square), with a
/// tooltip.
pub fn icon_button(id: impl Into<ElementId>, icon: IconName, tooltip: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .icon(Icon::new(icon))
        .tooltip(tooltip)
}

/// A filter box (`.search`): a 36 px field with a search icon. Hand it the
/// input's state; subscribe to its changes where it is made.
pub fn search_field(state: &Entity<InputState>, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    h_flex()
        .w_full()
        .h(px(36.))
        .pl(px(12.))
        .pr(px(4.))
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(colors.border_strong)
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

/// A heading over a group of rows (`.group-h`, 15 px semibold), with an
/// optional count beside it in a fainter colour.
pub fn group_heading(
    title: impl Into<SharedString>,
    count: Option<usize>,
    lt: &Lt,
) -> impl IntoElement {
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
                .child(c.to_string())
        }))
}

/// A bordered panel holding rows (`.sec`). Give rows after the first a
/// divider with [`divided`].
pub fn section_box(lt: &Lt) -> Div {
    v_flex()
        .w_full()
        .rounded(px(10.))
        .border_1()
        .border_color(lt.colors.border)
        .bg(lt.colors.panel)
        .overflow_hidden()
}

/// A row inside a [`section_box`] (`.sec > .row`): rows after the first get
/// a divider.
pub fn divided(index: usize, row: impl IntoElement, lt: &Lt) -> Div {
    div()
        .when(index > 0, |d| d.border_t_1().border_color(lt.colors.border))
        .child(row)
}

/// A tag's colour (`.tag`, `.tag.accent`, `.tag.warn`).
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Tone {
    Neutral,
    Accent,
    Warn,
}

/// A tag beside a title (`.tag.lg`): "Changed", "Works in M2".
pub fn tag(text: impl Into<SharedString>, tone: Tone, lt: &Lt) -> impl IntoElement {
    let c = lt.colors;
    let (bg, fg) = match tone {
        Tone::Neutral => (c.raised, c.muted),
        Tone::Accent => (c.accent_tint, c.accent),
        Tone::Warn => (c.warn_tint, c.warn),
    };
    div()
        .flex_shrink_0()
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .bg(bg)
        .text_color(fg)
        .text_size(lt.text(text::SMALL))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// Keys as keycaps (`.kbd-key.lg`, 26 px), one group per keystroke of a
/// sequence. Takes `keys::caps`.
pub fn keycaps(strokes: &[Vec<String>], lt: &Lt) -> impl IntoElement {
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
                .rounded(px(5.))
                .border_1()
                .border_b_2()
                .border_color(colors.border_strong)
                .bg(colors.raised)
                .text_size(lt.text(text::CONTROL))
                .text_color(colors.text)
                .child(cap.clone())
        }))
    }))
}
