//! Window chrome: the title bar's buttons and separators (canvas sizes,
//! 28 px; pages use [`super::button()`]).

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, Icon};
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

/// A row of a right-click menu (`.menu-item`), at the app's text size: the
/// kit's own rows follow the window's rem, which is small here.
pub fn menu_row(
    label: impl Into<SharedString>,
    lt: &Lt,
) -> gpui_kit::component::menu::PopupMenuItem {
    menu_row_keyed(label, None, lt)
}

/// A menu row with its shortcut, muted, on the right (`.menu-item .kbd`).
pub fn menu_row_keyed(
    label: impl Into<SharedString>,
    key: Option<String>,
    lt: &Lt,
) -> gpui_kit::component::menu::PopupMenuItem {
    let label: SharedString = label.into();
    let size = lt.text(text::BODY);
    let key_size = lt.text(text::SMALL);
    let faint = lt.colors.faint;
    gpui_kit::component::menu::PopupMenuItem::element(move |_, _| {
        h_flex()
            .h(px(30.))
            .px(px(4.))
            .gap(px(24.))
            .w_full()
            .justify_between()
            .text_size(size)
            .child(label.clone())
            .when_some(key.clone(), |row, key| {
                row.child(div().text_size(key_size).text_color(faint).child(key))
            })
    })
}

/// A menu's heading (`.menu-head`): what the menu is about, muted, not a
/// command.
pub fn menu_heading(
    label: impl Into<SharedString>,
    lt: &Lt,
) -> gpui_kit::component::menu::PopupMenuItem {
    let label: SharedString = label.into();
    let size = lt.text(text::SMALL);
    let muted = lt.colors.muted;
    gpui_kit::component::menu::PopupMenuItem::element(move |_, _| {
        h_flex()
            .h(px(26.))
            .px(px(4.))
            .text_size(size)
            .text_color(muted)
            .font_family(text::NUM_FONT)
            .child(label.clone())
    })
    .disabled(true)
}
