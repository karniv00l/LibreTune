//! A table in a tab: the grid of its values over its X and Y bins, in
//! heat colours, with a selection you make with the mouse or the keys.
//!
//! The view only draws and routes input; what the grid shows (heat steps,
//! labels, which way Y runs) and how the selection moves are
//! `libretune_core::table_grid`'s.

use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, Context, FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ScrollHandle, SharedString, Window,
};
use libretune_backend::table_internals::{TableData, ValueFormat};
use libretune_core::display_units::{Conversion, UnitPrefs};
use libretune_core::table_grid::{self, Cell, Selection};

use crate::bridge::BackendHandle;
use crate::look::Lt;
use crate::theme::text;
use crate::ui::{
    button, grid_cell, grid_corner, grid_frame, grid_head, grid_row, note, page_heading, CellLook,
    CELL_MAX_W, CELL_MIN_W, HEAD_W,
};
use crate::units::Units;
use gpui_kit::component::tooltip::Tooltip;

/// How many heat colours the design has (`.h0`–`.h7`).
const HEAT_STEPS: usize = 8;

pub struct TableView {
    backend: BackendHandle,
    /// The table's INI name (or map name) as the sidebar gave it.
    target: String,
    data: Option<TableData>,
    error: Option<String>,
    /// Where the first Y bin is drawn (Settings: "Table Y axis zero at
    /// bottom").
    zero_at_bottom: bool,
    selection: Selection,
    /// A drag is extending the selection.
    dragging: bool,
    /// The values' scroll position, which the headers follow.
    scroll: ScrollHandle,
    /// How wide the page was last drawn, to share out over the columns.
    page_w: f32,
    focus: FocusHandle,
}

impl TableView {
    pub fn new(backend: BackendHandle, target: String, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            backend,
            target,
            data: None,
            error: None,
            zero_at_bottom: false,
            selection: Selection::cell((0, 0)),
            dragging: false,
            scroll: ScrollHandle::new(),
            page_w: 0.0,
            focus: cx.focus_handle(),
        };
        view.load(cx);
        view
    }

    /// Read the table (and the Y-axis setting) from the backend.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        let target = self.target.clone();
        let read = self.backend.run(|b| async move {
            let zero_at_bottom = b
                .get_settings()
                .await
                .map(|s| s.table_y_axis_bottom)
                .unwrap_or(false);
            b.get_table_data(target)
                .await
                .map(|data| (data, zero_at_bottom))
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = read.await.and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((data, zero_at_bottom)) => {
                        let (cols, rows) = size(&data);
                        this.selection = this.selection.clamped(cols, rows);
                        this.zero_at_bottom = zero_at_bottom;
                        this.data = Some(data);
                        this.error = None;
                        // Debug: LIBRETUNE_DEBUG_TABLE_SCROLL=x,y starts
                        // scrolled, to see the headers follow.
                        #[cfg(debug_assertions)]
                        if let Some((x, y)) = std::env::var("LIBRETUNE_DEBUG_TABLE_SCROLL")
                            .ok()
                            .and_then(|v| {
                                let (x, y) = v.split_once(',')?;
                                Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))
                            })
                        {
                            this.scroll.set_offset(gpui_kit::point(px(-x), px(-y)));
                        }
                    }
                    Err(e) => this.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cols_rows(&self) -> (usize, usize) {
        self.data.as_ref().map(size).unwrap_or((0, 0))
    }

    fn press_cell(
        &mut self,
        cell: Cell,
        e: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.selection = if e.modifiers.shift {
            self.selection.extend_to(cell)
        } else {
            Selection::cell(cell)
        };
        self.dragging = true;
        cx.notify();
    }

    fn drag_over(&mut self, cell: Cell, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.dragging || e.pressed_button != Some(MouseButton::Left) {
            self.dragging = false;
            return;
        }
        let selection = self.selection.extend_to(cell);
        if selection != self.selection {
            self.selection = selection;
            cx.notify();
        }
    }

    /// A header picks its whole row or column; Shift stretches the
    /// selection to it.
    fn press_header(
        &mut self,
        pick: Selection,
        e: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.selection = if e.modifiers.shift {
            Selection {
                anchor: self.selection.anchor,
                focus: pick.focus,
            }
        } else {
            pick
        };
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (cols, rows) = self.cols_rows();
        if cols == 0 {
            return;
        }
        let keys = &e.keystroke;
        let extend = keys.modifiers.shift;
        // "Up" is towards the top of the screen, whichever way Y runs.
        let up = if self.zero_at_bottom { 1 } else { -1 };
        let next = match keys.key.as_str() {
            "left" => self.selection.moved(-1, 0, cols, rows, extend),
            "right" => self.selection.moved(1, 0, cols, rows, extend),
            "up" => self.selection.moved(0, up, cols, rows, extend),
            "down" => self.selection.moved(0, -up, cols, rows, extend),
            "a" if keys.modifiers.secondary(cx) => Selection::all(cols, rows),
            "escape" => Selection::cell(self.selection.focus),
            _ => return,
        };
        cx.stop_propagation();
        if next != self.selection {
            self.selection = next;
            cx.notify();
        }
    }

    /// The grid: the X bins on top and the Y bins on the left stay put
    /// while the values scroll under them. Cells share the width when there
    /// is room, down to [`CELL_MIN_W`]; past that the grid scrolls.
    fn grid(
        &self,
        data: &TableData,
        prefs: &UnitPrefs,
        lt: &Lt,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (cols, rows) = size(data);
        let x = Shown::new(&data.x_format, prefs);
        let y = Shown::new(&data.y_format, prefs);
        let z = Shown::new(&data.z_format, prefs);
        let (lo, hi) = table_grid::value_range(&data.z_values);
        let colors = lt.colors;
        let row_h = lt.metrics.row;
        // Shared out over the page, between the narrowest a value fits in
        // and the widest that still reads as a grid.
        let cell_w = if cols == 0 {
            CELL_MIN_W
        } else {
            ((self.page_w - HEAD_W - 2.) / cols as f32).clamp(CELL_MIN_W, CELL_MAX_W)
        };
        let offset = self.scroll.offset();

        // The corner has room for short names only: the whole of both
        // on hover.
        let axes = SharedString::from(format!(
            "{} across · {} down",
            axis_title(&data.x_axis_name, &x.units),
            axis_title(&data.y_axis_name, &y.units),
        ));
        let corner = grid_corner(&data.x_axis_name, &data.y_axis_name, lt)
            .id("table-axes")
            .tooltip(move |window, cx| Tooltip::new(axes.clone()).build(window, cx))
            .w(px(HEAD_W))
            .h(px(row_h))
            .flex_shrink_0();
        let x_heads = (0..cols).map(|col| {
            let label = table_grid::bin_label(x.value(data.x_bins[col]), x.digits);
            grid_head(label, false, lt)
                .id(("x-head", col))
                .w(px(cell_w))
                .flex_shrink_0()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e, window, cx| {
                        this.press_header(Selection::column(col, rows), e, window, cx)
                    }),
                )
        });
        // The X bins follow the values sideways, clipped beside the corner.
        let top = div().flex().flex_row().flex_shrink_0().child(corner).child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(row_h))
                .overflow_hidden()
                .child(grid_row(lt).relative().left(offset.x).children(x_heads)),
        );

        let shown_rows: Vec<usize> = (0..rows)
            .map(|shown| table_grid::data_row(shown, rows, self.zero_at_bottom))
            .collect();
        let y_heads = shown_rows.iter().map(|&row| {
            let label = data
                .y_bins
                .get(row)
                .map(|v| table_grid::bin_label(y.value(*v), y.digits))
                .unwrap_or_default();
            grid_head(label, false, lt)
                .id(("y-head", row))
                .h(px(row_h))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e, window, cx| {
                        this.press_header(Selection::row(row, cols), e, window, cx)
                    }),
                )
        });
        // The Y bins follow the values up and down.
        let left = div().w(px(HEAD_W)).flex_shrink_0().overflow_hidden().child(
            div()
                .relative()
                .top(offset.y)
                .flex()
                .flex_col()
                .children(y_heads),
        );

        let body_rows = shown_rows.iter().map(|&row| {
            let cells = (0..cols).map(|col| {
                let value = data.z_values[row][col];
                let look = CellLook {
                    heat: Some(table_grid::heat_step(value, lo, hi, HEAT_STEPS)),
                    selected: self.selection.contains((col, row)),
                    bad: value < data.z_format.min || value > data.z_format.max,
                    ..Default::default()
                };
                grid_cell(table_grid::format_value(z.value(value), z.digits), look, lt)
                    .id(("cell", row * cols + col))
                    .w(px(cell_w))
                    .flex_shrink_0()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e, window, cx| {
                            this.press_cell((col, row), e, window, cx)
                        }),
                    )
                    .on_mouse_move(
                        cx.listener(move |this, e, _, cx| this.drag_over((col, row), e, cx)),
                    )
            });
            grid_row(lt).children(cells)
        });
        let body = div()
            .id("table-values")
            .flex_1()
            .min_w_0()
            .overflow_scroll()
            .track_scroll(&self.scroll)
            // The headers follow the offset: draw again as it moves.
            .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
            .child(
                div()
                    .w(px(cell_w * cols as f32))
                    .flex()
                    .flex_col()
                    .children(body_rows),
            );

        // As big as the table, no bigger than the page: then it scrolls.
        grid_frame(lt)
            .w(px(HEAD_W + cell_w * cols as f32 + 2.))
            .max_w_full()
            .min_h_0()
            .flex_shrink(1.)
            .bg(colors.panel)
            .child(top)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(left)
                    .child(body),
            )
    }

    /// Under the grid: the selection and the values' units and range.
    fn status(&self, data: &TableData, prefs: &UnitPrefs, lt: &Lt) -> impl IntoElement {
        let (cols, rows) = size(data);
        let z = Shown::new(&data.z_format, prefs);
        let count = self.selection.count();
        let ((x0, y0), _) = self.selection.bounds();
        let selected = if count == 1 {
            let value = data.z_values[y0][x0];
            format!(
                "[{x0}, {y0}] {}",
                table_grid::format_value(z.value(value), z.digits)
            )
        } else {
            format!("Selected: {count} cells")
        };
        let mut parts = vec![format!("{cols} × {rows}"), selected];
        if !z.units.is_empty() {
            parts.push(z.units.to_string());
        }
        parts.push(format!(
            "range {} – {}",
            table_grid::bin_label(z.value(data.z_format.min), z.digits),
            table_grid::bin_label(z.value(data.z_format.max), z.digits)
        ));
        div()
            .font_family(text::NUM_FONT)
            .text_size(lt.text(text::SMALL))
            .text_color(lt.colors.muted)
            .child(parts.join("  ·  "))
    }
}

impl Focusable for TableView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TableView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lt = Lt::get(cx).clone();
        let prefs = Units::get(cx);
        let page = div()
            .key_context("TableEditor")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            // The page's width (its heading spans it), for the cell widths.
            .on_children_prepainted({
                let this = cx.entity().downgrade();
                move |bounds, _, cx| {
                    let Some(heading) = bounds.first() else {
                        return;
                    };
                    let w = f32::from(heading.size.width);
                    let _ = this.update(cx, |this, cx| {
                        if (this.page_w - w).abs() > 0.5 {
                            this.page_w = w;
                            cx.notify();
                        }
                    });
                }
            });
        if let Some(error) = self.error.clone() {
            return page
                .child(page_heading(self.target.clone(), "Table", &lt))
                .child(note(format!("Couldn't read this table: {error}"), &lt))
                .child(
                    div().child(button("table-retry", "Try again").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.error = None;
                            this.load(cx);
                            cx.notify();
                        },
                    ))),
                )
                .into_any_element();
        }
        let Some(data) = self.data.clone() else {
            return page
                .child(page_heading(self.target.clone(), "Table", &lt))
                .into_any_element();
        };
        page.child(page_heading(
            data.title.clone(),
            format!("Table · {}", data.name),
            &lt,
        ))
        .child(self.grid(&data, &prefs, &lt, cx))
        .child(self.status(&data, &prefs, &lt))
        .into_any_element()
    }
}

/// A table's columns and rows.
fn size(data: &TableData) -> (usize, usize) {
    let rows = data.z_values.len();
    let cols = data
        .z_values
        .first()
        .map_or(0, Vec::len)
        .min(data.x_bins.len());
    (cols, rows)
}

/// Numbers of one kind (X bins, Y bins or values) as the user wants them:
/// converted to their units, with the decimals that keep the precision.
struct Shown {
    conversion: Option<Conversion>,
    digits: u8,
    units: SharedString,
}

impl Shown {
    fn new(format: &ValueFormat, prefs: &UnitPrefs) -> Self {
        let conversion = prefs.conversion(&format.units);
        match conversion {
            Some(c) => Self {
                digits: c.digits(format.digits),
                units: c.units.into(),
                conversion,
            },
            None => Self {
                conversion: None,
                digits: format.digits,
                units: format.units.clone().into(),
            },
        }
    }

    fn value(&self, value: f64) -> f64 {
        self.conversion.map_or(value, |c| c.apply(value))
    }
}

/// An axis' name with its units, unless the name already says them:
/// "Fueling Load (kPa)", but just "RPM".
fn axis_title(name: &str, units: &str) -> String {
    if units.is_empty() || name.to_lowercase().contains(&units.to_lowercase()) {
        name.to_string()
    } else {
        format!("{name} ({units})")
    }
}
