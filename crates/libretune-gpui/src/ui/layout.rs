//! Page structure: headings, sections of rows, setting rows.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::look::Lt;
use crate::theme::text;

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

/// A setting: its name and hint on the left, the control on the right, and
/// optionally something under both (theme previews, the palette). In a
/// narrow window the control wraps under the name instead of being clipped.
pub fn setting_row(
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
