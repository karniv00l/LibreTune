//! What a table editor shows and how its selection moves, apart from any
//! UI: heat steps, number labels, which way the Y axis runs, and the
//! selected rectangle.
//!
//! Cells are `(col, row)` in the table's own order: row 0 holds the first
//! Y bin. Where that row is drawn (top or bottom) is the UI's choice,
//! [`data_row`] translates.

/// A cell, `(col, row)` in the table's order.
pub type Cell = (usize, usize);

/// The lowest and highest value in `z` (`(0, 0)` for an empty table).
pub fn value_range(z: &[Vec<f64>]) -> (f64, f64) {
    let mut values = z.iter().flatten().copied().filter(|v| v.is_finite());
    let Some(first) = values.next() else {
        return (0.0, 0.0);
    };
    values.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

/// Which of `steps` heat colours `value` takes between `lo` and `hi`.
/// A flat table is all in the middle.
pub fn heat_step(value: f64, lo: f64, hi: f64, steps: usize) -> usize {
    if steps == 0 {
        return 0;
    }
    // NaN bounds compare false too: also the middle.
    let flat = hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater);
    if flat || !value.is_finite() {
        return steps / 2;
    }
    let t = ((value - lo) / (hi - lo)).clamp(0.0, 1.0);
    ((t * steps as f64) as usize).min(steps - 1)
}

/// A value as the INI shows it: `digits` decimals.
pub fn format_value(value: f64, digits: u8) -> String {
    format!("{value:.*}", digits as usize)
}

/// An axis bin's label: up to `digits` decimals, without trailing zeros
/// ("1500", "97.5", not "1500.0").
pub fn bin_label(value: f64, digits: u8) -> String {
    let text = format_value(value, digits);
    if text.contains('.') {
        let trimmed = text.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" {
            "0".into()
        } else {
            trimmed.into()
        }
    } else {
        text
    }
}

/// The table row drawn at `display_row` (0 = top) of `rows`: with the Y
/// axis' zero at the bottom, the first bin is drawn last.
pub fn data_row(display_row: usize, rows: usize, zero_at_bottom: bool) -> usize {
    if zero_at_bottom {
        rows.saturating_sub(1).saturating_sub(display_row)
    } else {
        display_row
    }
}

/// The selected rectangle: from where it started (`anchor`) to where it
/// is now (`focus`), both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Cell,
    pub focus: Cell,
}

impl Selection {
    pub fn cell(cell: Cell) -> Self {
        Self {
            anchor: cell,
            focus: cell,
        }
    }

    /// Every cell of a `cols` × `rows` table.
    pub fn all(cols: usize, rows: usize) -> Self {
        Self {
            anchor: (0, 0),
            focus: (cols.saturating_sub(1), rows.saturating_sub(1)),
        }
    }

    /// Column `col`, all its rows.
    pub fn column(col: usize, rows: usize) -> Self {
        Self {
            anchor: (col, 0),
            focus: (col, rows.saturating_sub(1)),
        }
    }

    /// Row `row`, all its columns.
    pub fn row(row: usize, cols: usize) -> Self {
        Self {
            anchor: (0, row),
            focus: (cols.saturating_sub(1), row),
        }
    }

    /// The rectangle's corners: `(first col, first row)`, `(last col, last row)`.
    pub fn bounds(&self) -> (Cell, Cell) {
        let (ax, ay) = self.anchor;
        let (fx, fy) = self.focus;
        ((ax.min(fx), ay.min(fy)), (ax.max(fx), ay.max(fy)))
    }

    pub fn contains(&self, (col, row): Cell) -> bool {
        let ((x0, y0), (x1, y1)) = self.bounds();
        (x0..=x1).contains(&col) && (y0..=y1).contains(&row)
    }

    pub fn count(&self) -> usize {
        let ((x0, y0), (x1, y1)) = self.bounds();
        (x1 - x0 + 1) * (y1 - y0 + 1)
    }

    /// Every selected cell, row by row.
    pub fn cells(&self) -> Vec<Cell> {
        let ((x0, y0), (x1, y1)) = self.bounds();
        (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
            .collect()
    }

    /// Stretch to `cell`, keeping where it started (Shift+click, drag).
    pub fn extend_to(self, cell: Cell) -> Self {
        Self {
            anchor: self.anchor,
            focus: cell,
        }
    }

    /// An arrow key: move the focus by `(dcol, drow)` in table rows,
    /// stopping at the edges of a `cols` × `rows` table. Without `extend`
    /// the selection becomes that one cell.
    pub fn moved(self, dcol: isize, drow: isize, cols: usize, rows: usize, extend: bool) -> Self {
        let step = |at: usize, by: isize, len: usize| {
            (at as isize + by).clamp(0, len.saturating_sub(1) as isize) as usize
        };
        let focus = (
            step(self.focus.0, dcol, cols),
            step(self.focus.1, drow, rows),
        );
        if extend {
            self.extend_to(focus)
        } else {
            Self::cell(focus)
        }
    }

    /// Kept inside a `cols` × `rows` table (after it shrank).
    pub fn clamped(self, cols: usize, rows: usize) -> Self {
        let fit = |(x, y): Cell| (x.min(cols.saturating_sub(1)), y.min(rows.saturating_sub(1)));
        Self {
            anchor: fit(self.anchor),
            focus: fit(self.focus),
        }
    }
}

/// Why a typed cell value was not taken.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryError {
    /// Not a number at all.
    NotANumber,
    /// A number the table cannot hold: outside its limits, in the units
    /// they were checked in.
    OutOfRange { lo: f64, hi: f64 },
}

/// A typed cell value: a plain number, with a comma accepted as the
/// decimal point ("12,5"). Blank or anything else is [`EntryError::NotANumber`].
pub fn parse_entry(text: &str) -> Result<f64, EntryError> {
    let text = text.trim().replace(',', ".");
    match text.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(EntryError::NotANumber),
    }
}

/// `value` if it lies within `lo..=hi`, allowing for the rounding of a
/// value converted from other units.
pub fn check_range(value: f64, lo: f64, hi: f64) -> Result<f64, EntryError> {
    let slack = (hi - lo).abs() * 1e-9;
    if value < lo - slack || value > hi + slack {
        Err(EntryError::OutOfRange { lo, hi })
    } else {
        Ok(value.clamp(lo.min(hi), hi.max(lo)))
    }
}

/// Set every selected cell of `z` (row-major, `z[row][col]`) to `value`.
/// Cells outside `z` are skipped.
pub fn set_cells(z: &mut [Vec<f64>], selection: &Selection, value: f64) {
    for (col, row) in selection.cells() {
        if let Some(cell) = z.get_mut(row).and_then(|r| r.get_mut(col)) {
            *cell = value;
        }
    }
}

/// Whether `text` can be on its way to a cell value: a minus, digits and
/// one decimal mark (point or comma). The editor refuses anything else.
pub fn is_entry_prefix(text: &str) -> bool {
    let body = text.strip_prefix('-').unwrap_or(text);
    let mut marks = 0;
    body.chars().all(|c| {
        if c == '.' || c == ',' {
            marks += 1;
            marks == 1
        } else {
            c.is_ascii_digit()
        }
    })
}

/// One step of Increase/Decrease: a unit of the last digit shown.
pub fn step(digits: u8) -> f64 {
    10f64.powi(-i32::from(digits))
}

/// Change every selected cell of `z` by `f`, kept within `lo..=hi`.
pub fn adjust_cells(
    z: &mut [Vec<f64>],
    selection: &Selection,
    lo: f64,
    hi: f64,
    f: impl Fn(f64) -> f64,
) {
    for (col, row) in selection.cells() {
        if let Some(cell) = z.get_mut(row).and_then(|r| r.get_mut(col)) {
            *cell = f(*cell).clamp(lo.min(hi), hi.max(lo));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heat_spreads_the_table_over_the_steps() {
        assert_eq!(heat_step(20.0, 20.0, 100.0, 8), 0);
        assert_eq!(heat_step(100.0, 20.0, 100.0, 8), 7);
        assert_eq!(heat_step(60.0, 20.0, 100.0, 8), 4);
        // Out of range clamps; a flat table sits in the middle.
        assert_eq!(heat_step(500.0, 20.0, 100.0, 8), 7);
        assert_eq!(heat_step(5.0, 5.0, 5.0, 8), 4);
        assert_eq!(heat_step(f64::NAN, 0.0, 1.0, 8), 4);
    }

    #[test]
    fn the_range_skips_values_that_are_not_numbers() {
        let z = vec![vec![3.0, f64::NAN], vec![-1.0, 7.5]];
        assert_eq!(value_range(&z), (-1.0, 7.5));
        assert_eq!(value_range(&[]), (0.0, 0.0));
    }

    #[test]
    fn values_keep_their_decimals_bins_drop_noise() {
        assert_eq!(format_value(55.0, 1), "55.0");
        assert_eq!(format_value(55.04, 0), "55");
        assert_eq!(bin_label(1500.0, 0), "1500");
        assert_eq!(bin_label(97.5, 1), "97.5");
        assert_eq!(bin_label(100.0, 2), "100");
        assert_eq!(bin_label(-0.001, 1), "0");
    }

    #[test]
    fn with_zero_at_the_bottom_the_first_bin_is_drawn_last() {
        assert_eq!(data_row(0, 16, true), 15);
        assert_eq!(data_row(15, 16, true), 0);
        assert_eq!(data_row(3, 16, false), 3);
    }

    #[test]
    fn a_selection_is_the_rectangle_between_its_corners() {
        let s = Selection::cell((3, 1)).extend_to((1, 2));
        assert_eq!(s.bounds(), ((1, 1), (3, 2)));
        assert_eq!(s.count(), 6);
        assert!(s.contains((2, 2)) && !s.contains((0, 1)));
        assert_eq!(s.cells()[..3], [(1, 1), (2, 1), (3, 1)]);
        assert_eq!(Selection::all(4, 3).count(), 12);
        assert_eq!(Selection::column(2, 3).cells(), [(2, 0), (2, 1), (2, 2)]);
        assert_eq!(Selection::row(1, 2).cells(), [(0, 1), (1, 1)]);
    }

    #[test]
    fn arrows_move_or_extend_and_stop_at_the_edges() {
        let s = Selection::cell((0, 0));
        assert_eq!(s.moved(-1, -1, 4, 3, false), Selection::cell((0, 0)));
        let s = s.moved(1, 0, 4, 3, false);
        assert_eq!(s, Selection::cell((1, 0)));
        let s = s.moved(5, 5, 4, 3, true);
        assert_eq!(s.anchor, (1, 0));
        assert_eq!(s.focus, (3, 2));
        assert_eq!(s.clamped(2, 2).focus, (1, 1));
    }

    #[test]
    fn typed_values_parse_with_either_decimal_mark() {
        assert_eq!(parse_entry("12.5"), Ok(12.5));
        assert_eq!(parse_entry(" 12,5 "), Ok(12.5));
        assert_eq!(parse_entry("-3"), Ok(-3.0));
        assert_eq!(parse_entry(""), Err(EntryError::NotANumber));
        assert_eq!(parse_entry("abc"), Err(EntryError::NotANumber));
        assert_eq!(parse_entry("inf"), Err(EntryError::NotANumber));
    }

    #[test]
    fn values_outside_the_limits_are_refused_and_rounding_is_forgiven() {
        assert_eq!(check_range(50.0, 0.0, 100.0), Ok(50.0));
        assert_eq!(check_range(100.0, 0.0, 100.0), Ok(100.0));
        assert_eq!(
            check_range(100.5, 0.0, 100.0),
            Err(EntryError::OutOfRange { lo: 0.0, hi: 100.0 })
        );
        // A value round-tripped through °F lands a hair past the limit.
        assert_eq!(check_range(100.000_000_01, 0.0, 100.0), Ok(100.0));
    }

    #[test]
    fn setting_a_selection_changes_only_its_cells() {
        let mut z = vec![vec![0.0; 3]; 2];
        set_cells(&mut z, &Selection::cell((1, 0)).extend_to((2, 1)), 7.0);
        assert_eq!(z, vec![vec![0.0, 7.0, 7.0], vec![0.0, 7.0, 7.0]]);
    }

    #[test]
    fn the_editor_takes_only_what_can_become_a_number() {
        for ok in ["", "-", "1", "10", "-1.5", "1,5", ".5", "12."] {
            assert!(is_entry_prefix(ok), "{ok:?}");
        }
        for not in ["a", "1-", "1.2.3", "1,2.3", "--1", "1e5", " 1", "+1"] {
            assert!(!is_entry_prefix(not), "{not:?}");
        }
    }

    #[test]
    fn steps_follow_the_shown_digits_and_stay_within_limits() {
        assert_eq!(step(0), 1.0);
        assert!((step(2) - 0.01).abs() < 1e-12);
        let mut z = vec![vec![1.0, 99.5]];
        adjust_cells(&mut z, &Selection::all(2, 1), 0.0, 100.0, |v| v + 1.0);
        assert_eq!(z, vec![vec![2.0, 100.0]]);
        adjust_cells(&mut z, &Selection::cell((0, 0)), 0.0, 100.0, |v| v - 5.0);
        assert_eq!(z[0][0], 0.0);
    }
}
