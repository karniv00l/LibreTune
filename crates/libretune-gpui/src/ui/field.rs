//! Inputs: the search field and segmented choices.

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;

use super::motion::{lerp, mix, settle, PANEL};
use crate::assets::icon;
use crate::theme::Colors;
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

/// A segmented choice (`.seg`): the current option sits raised on the
/// track. Picking another slides the raised piece over to it, resizing on
/// the way, while the two labels trade colour.
pub fn segmented<T: Copy + PartialEq + 'static>(
    id: &'static str,
    choices: Vec<(&'static str, T)>,
    current: T,
    lt: &Lt,
    on_pick: impl Fn(T, &mut App) + 'static,
) -> Segmented<T> {
    Segmented {
        id,
        choices,
        current,
        colors: lt.colors,
        size: lt.text(text::CONTROL),
        on_pick: Rc::new(on_pick),
    }
}

#[derive(IntoElement)]
pub struct Segmented<T: Copy + PartialEq + 'static> {
    id: &'static str,
    choices: Vec<(&'static str, T)>,
    current: T,
    colors: Colors,
    size: Pixels,
    on_pick: OnPick<T>,
}

type OnPick<T> = Rc<dyn Fn(T, &mut App)>;

/// Where a segmented control's pieces are, and which move is running.
struct Slide {
    /// Each segment's left edge and width, from the last frame, relative to
    /// the first segment.
    spans: Vec<(f32, f32)>,
    /// The segment the raised piece is on (or heading to).
    at: usize,
    /// The segment it is leaving, while it moves.
    from: Option<usize>,
    /// Counts moves, so each one runs its own animation.
    run: u64,
}

/// The track's inner padding; the raised piece is placed from it.
const PAD: f32 = 2.;
const SEGMENT_H: f32 = 26.;

impl<T: Copy + PartialEq + 'static> RenderOnce for Segmented<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Segmented {
            id,
            choices,
            current,
            colors,
            size,
            on_pick,
        } = self;
        let picked = choices.iter().position(|(_, v)| *v == current);
        let slide =
            window.use_keyed_state(SharedString::from(format!("{id}-slide")), cx, |_, _| {
                Slide {
                    spans: Vec::new(),
                    at: picked.unwrap_or(0),
                    from: None,
                    run: 0,
                }
            });
        if let Some(p) = picked {
            slide.update(cx, |s, _| {
                if s.at != p {
                    s.from = Some(s.at);
                    s.at = p;
                    s.run += 1;
                }
            });
        }
        let (spans, at, from, run) = {
            let s = slide.read(cx);
            (s.spans.clone(), s.at, s.from, s.run)
        };
        // Until the segments have been measured once, the picked one draws
        // its own raised look; after that the sliding piece does.
        let measured = picked.is_some() && spans.len() == choices.len();

        let piece = measured.then(|| {
            let to = spans[at];
            let start = from.map_or(to, |f| spans[f]);
            let place = move |el: Div, t: f32| {
                el.left(px(PAD + lerp(start.0, to.0, t)))
                    .w(px(lerp(start.1, to.1, t)))
            };
            let el = div()
                .absolute()
                .top(px(PAD))
                .h(px(SEGMENT_H))
                .rounded(px(5.))
                .bg(colors.panel)
                .border_1()
                .border_color(colors.border_strong);
            if from.is_some() {
                el.with_animation(
                    ElementId::NamedInteger(format!("{id}-piece").into(), run),
                    settle(PANEL),
                    place,
                )
                .into_any_element()
            } else {
                place(el, 1.).into_any_element()
            }
        });

        let segments = choices
            .into_iter()
            .enumerate()
            .map(move |(i, (label, value))| {
                let on = picked == Some(i);
                let pick = on_pick.clone();
                let segment = h_flex()
                    .id((id, i))
                    .h(px(SEGMENT_H))
                    .px(px(10.))
                    .rounded(px(5.))
                    .text_size(size)
                    .cursor_pointer()
                    // A border either way, so a segment's width doesn't change
                    // when it is picked.
                    .border_1()
                    .border_color(transparent_black())
                    .when(on && !measured, |s| {
                        s.bg(colors.panel).border_color(colors.border_strong)
                    })
                    .text_color(if on { colors.text } else { colors.muted })
                    .when(!on, |s| s.hover(|h| h.text_color(colors.text)))
                    .on_click(move |_, _, cx| pick(value, cx));
                // The labels the piece leaves and reaches trade colour with it.
                let fading = measured && from.is_some() && (on || from == Some(i));
                if fading {
                    let (a, b) = if on {
                        (colors.muted, colors.text)
                    } else {
                        (colors.text, colors.muted)
                    };
                    segment
                        .child(div().child(label).with_animation(
                            ElementId::NamedInteger(format!("{id}-label-{i}").into(), run),
                            settle(PANEL),
                            move |el, t| el.text_color(mix(a, b, t)),
                        ))
                        .into_any_element()
                } else {
                    segment.child(label).into_any_element()
                }
            });

        let measure = slide.downgrade();
        div()
            .relative()
            .flex_shrink_0()
            .p(px(PAD))
            .rounded(px(7.))
            .bg(colors.raised)
            // Seen on the page background too (see `note`).
            .border_1()
            .border_color(colors.border)
            .children(piece)
            .child(
                h_flex()
                    .gap(px(2.))
                    .on_children_prepainted(move |bounds, _, cx| {
                        let Some(first) = bounds.first() else {
                            return;
                        };
                        let x0 = f32::from(first.origin.x);
                        let spans: Vec<(f32, f32)> = bounds
                            .iter()
                            .map(|b| (f32::from(b.origin.x) - x0, f32::from(b.size.width)))
                            .collect();
                        let _ = measure.update(cx, |s, _| {
                            if s.spans != spans {
                                s.spans = spans;
                            }
                        });
                    })
                    .children(segments),
            )
    }
}
