//! A table drawn as a surface (`.surface`): the shapes
//! `libretune_core::table_surface` worked out, painted farthest first in
//! the heat colours, made stronger than the grid's (which sit under text)
//! and shaded by how each faces the light.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{canvas, point, px, Bounds, Hsla, PathBuilder, Pixels, Point, Window};
use libretune_core::table_surface::{Flat, Surface};

use crate::look::Lt;
use crate::theme::Colors;

/// What the surface shows besides its shape.
#[derive(Clone)]
pub struct SurfaceLook {
    /// The value range the colours run over.
    pub lo: f64,
    pub hi: f64,
    /// The selected values, as points.
    pub selected: Vec<Flat>,
}

/// How much of the view's shorter side a zoom-1 table spans.
const FILL: f32 = 0.92;

/// The surface. It repaints whole, so it is meant for a cached view; the
/// live point goes over it in [`surface_live`].
pub fn table_surface(surface: Rc<Surface>, look: SurfaceLook, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint(&surface, &look, colors, bounds, window),
    )
    .size_full()
}

/// Where the engine is, over a [`table_surface`] of the same size: a line
/// down to the floor and a ringed dot.
pub fn surface_live(top: Flat, floor: Flat, lt: &Lt) -> impl IntoElement {
    let colors = lt.colors;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = place(bounds);
            let mut path = PathBuilder::stroke(px(1.5));
            path.move_to(at(floor));
            path.line_to(at(top));
            if let Ok(path) = path.build() {
                window.paint_path(path, colors.live_ring);
            }
            let c = at(top);
            for (r, color) in [(px(6.), colors.live_ring), (px(3.5), colors.danger)] {
                window.paint_quad(
                    gpui_kit::fill(
                        Bounds::new(point(c.x - r, c.y - r), gpui_kit::size(r * 2., r * 2.)),
                        color,
                    )
                    .corner_radii(r),
                );
            }
        },
    )
    .size_full()
}

/// View units onto `bounds`: centred, a zoom-1 table spanning [`FILL`] of
/// the shorter side.
fn place(bounds: Bounds<Pixels>) -> impl Fn(Flat) -> Point<Pixels> {
    let centre = bounds.center();
    let half = f32::from(bounds.size.width.min(bounds.size.height)) / 2.0 * FILL;
    move |(x, y): Flat| {
        point(
            centre.x + px(x as f32 * half),
            centre.y + px(y as f32 * half),
        )
    }
}

fn paint(
    surface: &Surface,
    look: &SurfaceLook,
    colors: Colors,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let at = place(bounds);
    let line = |from: Flat, to: Flat, width: f32, color: Hsla, window: &mut Window| {
        let mut path = PathBuilder::stroke(px(width));
        path.move_to(at(from));
        path.line_to(at(to));
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    let shape = |corners: &[Flat], mut path: PathBuilder| {
        let (first, rest) = corners.split_first()?;
        path.move_to(at(*first));
        for corner in rest {
            path.line_to(at(*corner));
        }
        path.close();
        path.build().ok()
    };

    // The box behind: the floor and its far upright edges.
    let frame = colors.border_strong;
    if let Some(path) = shape(&surface.floor, PathBuilder::stroke(px(1.))) {
        window.paint_path(path, frame);
    }
    for &(floor, top) in &surface.back_edges {
        line(floor, top, 1.0, frame, window);
    }

    // The surface, farthest first. Each shape is filled a little inside
    // its corners: the seams between them read as the cells' lines, and
    // a nearer shape still covers a farther one (lines drawn on top
    // would show through a hill). One path per shape.
    for quad in &surface.quads {
        let fill = surface_colour(&colors.heat, look.lo, look.hi, quad.value, quad.light);
        if let Some(path) = inset(&quad.corners, &at, SEAM) {
            window.paint_path(path, fill);
        }
    }

    // The selected values.
    for &p in &look.selected {
        let c = at(p);
        let r = px(3.5);
        window.paint_quad(gpui_kit::fill(
            Bounds::new(point(c.x - r, c.y - r), gpui_kit::size(r * 2., r * 2.)),
            colors.accent,
        ));
    }
}

/// How far each shape is drawn inside its corners, in pixels.
const SEAM: f32 = 0.7;

/// A shape filled `by` pixels inside its corners (towards its middle).
fn inset(
    corners: &[Flat; 4],
    at: &impl Fn(Flat) -> Point<Pixels>,
    by: f32,
) -> Option<gpui_kit::Path> {
    let points = corners.map(at);
    let n = points.len() as f32;
    let mid = point(
        points.iter().map(|p| f32::from(p.x)).sum::<f32>() / n,
        points.iter().map(|p| f32::from(p.y)).sum::<f32>() / n,
    );
    let mut path = PathBuilder::fill();
    for (i, p) in points.iter().enumerate() {
        let (dx, dy) = (mid.x - f32::from(p.x), mid.y - f32::from(p.y));
        let len = (dx * dx + dy * dy).sqrt();
        let k = if len > by * 2.0 { by / len } else { 0.0 };
        let q = point(p.x + px(dx * k), p.y + px(dy * k));
        if i == 0 {
            path.move_to(q);
        } else {
            path.line_to(q);
        }
    }
    path.close();
    path.build().ok()
}

/// The heat ramp's hue at `value`, at a strength a surface needs, darker
/// the more a shape turns from the light.
fn surface_colour(heat: &[Hsla], lo: f64, hi: f64, value: f64, light: f64) -> Hsla {
    let t = if hi > lo {
        ((value - lo) / (hi - lo)).clamp(0.0, 1.0) as f32
    } else {
        0.5
    };
    let steps = heat.len().max(1) - 1;
    let at = t * steps as f32;
    let i = (at.floor() as usize).min(steps);
    let j = (i + 1).min(steps);
    let f = at - i as f32;
    let (a, b) = (heat[i], heat[j]);
    Hsla {
        h: a.h + (b.h - a.h) * f,
        s: 0.62,
        l: 0.24 + 0.34 * light as f32,
        a: 1.0,
    }
}
