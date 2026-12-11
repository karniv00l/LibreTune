//! Small pieces of the canvas design used across views, sized from `lt.css`.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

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
