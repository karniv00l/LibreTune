//! Buttons on pages (`.btn.page`), built on gpui-kit's `Button`.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName};
use gpui_kit::*;

/// A page button (`.btn.page`, 32 px): what pages use. Keep gpui-kit's
/// `.small()` (24 px, `.btn.sm`) for chrome strips only (the tab strip).
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).outline().label(label)
}

/// The page's main action (`.btn.primary.page`, 32 px): filled with the
/// accent. One per place at most.
pub fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).primary().label(label)
}

/// An icon-only page button (`.btn.ghost.icon.page`, 32 px square), with a
/// tooltip.
/// An icon button with an icon by asset path (`assets::icon`).
pub fn icon_path_button(
    id: impl Into<ElementId>,
    path: &'static str,
    tooltip: &'static str,
) -> Button {
    Button::new(id)
        .ghost()
        .icon(Icon::empty().path(path))
        .tooltip(tooltip)
}

pub fn icon_button(id: impl Into<ElementId>, icon: IconName, tooltip: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .icon(Icon::new(icon))
        .tooltip(tooltip)
}
