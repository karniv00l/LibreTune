//! Inputs: the search field and segmented choices.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;

use crate::assets::icon;
use gpui_kit::*;

use crate::look::Lt;
use crate::theme::text;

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
