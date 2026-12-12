//! The table editor's dialogs: Re-bin (new X and Y bins, the values moved
//! onto them or kept cell for cell).
//!
//! A dialog's builder runs on every frame, so what is typed lives in a form
//! entity the dialog shows; the table view opens the dialog and does what
//! the form says when it is applied.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, Context, Entity, Focusable as _, SharedString, Window};
use libretune_backend::table_internals::{TableData, ValueFormat};
use libretune_core::display_units::UnitPrefs;
use libretune_core::table_grid::{self, BinsError};

use crate::look::Lt;
use crate::table_view::{axis_title, Shown};
use crate::theme::text;
use crate::ui::{button, number_field};

/// One axis of the Re-bin form.
struct Axis {
    title: String,
    format: ValueFormat,
    shown: Shown,
    inputs: Vec<Entity<InputState>>,
    /// Each bin as it was, with the text it was shown as: a bin left as
    /// shown keeps its exact value (shown units round).
    was: Vec<(String, f64)>,
}

pub struct RebinForm {
    x: Axis,
    /// None for a table with one row of values.
    y: Option<Axis>,
    /// Move the values onto the new bins (else each cell keeps its value).
    pub interpolate: bool,
    problem: Option<String>,
}

/// What Re-bin applies: the bins in the INI's units, and whether to move
/// the values.
pub struct Rebin {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub interpolate: bool,
}

impl RebinForm {
    pub fn new(
        data: &TableData,
        prefs: &UnitPrefs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut axis = |name: &str, format: &ValueFormat, bins: &[f64]| {
            let shown = Shown::new(format, prefs);
            let was: Vec<(String, f64)> = bins
                .iter()
                .map(|v| (table_grid::format_value(shown.value(*v), shown.digits), *v))
                .collect();
            let inputs = was
                .iter()
                .map(|(text, _)| {
                    let text = text.clone();
                    cx.new(|cx| {
                        InputState::new(window, cx)
                            .default_value(text)
                            .validate(|text, _| table_grid::is_entry_prefix(text))
                    })
                })
                .collect();
            Axis {
                title: axis_title(name, &shown.units),
                format: format.clone(),
                shown,
                inputs,
                was,
            }
        };
        let x = axis(&data.x_axis_name, &data.x_format, &data.x_bins);
        let y =
            (data.y_bins.len() > 1).then(|| axis(&data.y_axis_name, &data.y_format, &data.y_bins));
        Self {
            x,
            y,
            interpolate: true,
            problem: None,
        }
    }

    /// Spread an axis's bins evenly between its first and last.
    fn even(&mut self, y: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(axis) = (if y { self.y.as_ref() } else { Some(&self.x) }) else {
            return;
        };
        let read = |i: usize| table_grid::parse_entry(&axis.inputs[i].read(cx).value()).ok();
        let n = axis.inputs.len();
        let (Some(first), Some(last)) = (read(0), n.checked_sub(1).and_then(read)) else {
            self.problem = Some("Type the first and last bins first".into());
            cx.notify();
            return;
        };
        let bins = table_grid::even_bins(first, last, n, axis.shown.digits);
        for (input, v) in axis.inputs.iter().zip(bins) {
            let text = table_grid::format_value(v, axis.shown.digits);
            input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
        self.problem = None;
        cx.notify();
    }

    /// The bins typed, checked and in the INI's units; or why not (shown in
    /// the form).
    pub fn checked(&mut self, cx: &mut Context<Self>) -> Option<Rebin> {
        let check = |axis: &Axis, cx: &Context<Self>| -> Result<Vec<f64>, String> {
            let typed: Vec<String> = axis
                .inputs
                .iter()
                .map(|i| i.read(cx).value().to_string())
                .collect();
            let refs: Vec<&str> = typed.iter().map(String::as_str).collect();
            let s = &axis.shown;
            let label = |v: f64| table_grid::bin_label(s.value(v), s.digits);
            // Checked as shown: the range converted to the units typed in.
            let (a, b) = (s.value(axis.format.min), s.value(axis.format.max));
            table_grid::check_bins(&refs, a.min(b), a.max(b))
                .map(|_| {
                    // Each bin from its own field: as it was when untouched.
                    let mut raw: Vec<f64> = typed
                        .iter()
                        .zip(&axis.was)
                        .map(|(text, (shown_as, exact))| {
                            if text.trim() == shown_as {
                                *exact
                            } else {
                                s.unvalue(table_grid::parse_entry(text).unwrap_or_default())
                            }
                        })
                        .collect();
                    raw.sort_by(f64::total_cmp);
                    raw
                })
                .map_err(|e| match e {
                    BinsError::NotANumber(i) => {
                        format!("{}: bin {} is not a number", axis.title, i + 1)
                    }
                    BinsError::OutOfRange { index, .. } => format!(
                        "{}: bin {} is outside {} to {}",
                        axis.title,
                        index + 1,
                        label(axis.format.min),
                        label(axis.format.max)
                    ),
                    BinsError::Repeated(v) => format!(
                        "{}: {} is there twice",
                        axis.title,
                        table_grid::bin_label(v, s.digits)
                    ),
                })
        };
        let result = check(&self.x, cx).and_then(|x| {
            let y = match &self.y {
                Some(axis) => check(axis, cx)?,
                None => Vec::new(),
            };
            Ok(Rebin {
                x,
                y,
                interpolate: self.interpolate,
            })
        });
        match result {
            Ok(rebin) => {
                self.problem = None;
                Some(rebin)
            }
            Err(problem) => {
                self.problem = Some(problem);
                cx.notify();
                None
            }
        }
    }
}

impl Render for RebinForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let colors = lt.colors;
        let axis_block = |axis: &Axis, y: bool, window: &Window, cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .child(axis.title.clone()),
                        )
                        .child(
                            button(
                                if y { "rebin-even-y" } else { "rebin-even-x" },
                                "Even spacing",
                            )
                            .on_click(
                                cx.listener(move |this, _, window, cx| this.even(y, window, cx)),
                            ),
                        ),
                )
                .child(div().flex().flex_row().flex_wrap().gap(px(6.)).children(
                    axis.inputs.iter().map(|input| {
                        let focused = input.read(cx).focus_handle(cx).is_focused(window);
                        div().w(px(84.)).child(number_field(
                            input,
                            SharedString::default(),
                            focused,
                            &lt,
                        ))
                    }),
                ))
        };
        let x = axis_block(&self.x, false, window, cx);
        let y = self
            .y
            .as_ref()
            .map(|axis| axis_block(axis, true, window, cx));
        let interpolate = self.interpolate;
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(x)
            .children(y)
            .child(
                Checkbox::new("rebin-interpolate")
                    .checked(interpolate)
                    .label("Move the values onto the new bins (else each cell keeps its value)")
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.interpolate = *checked;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_size(lt.text(text::SMALL))
                    .text_color(colors.muted)
                    .child("The bins are put in order when applied. Re-binning can't be undone."),
            )
            .children(self.problem.clone().map(|p| {
                div()
                    .text_size(lt.text(text::SMALL))
                    .text_color(colors.danger)
                    .child(p)
            }))
    }
}
