//! Motion: the design's durations and easing (`lt.css` `--t-fast`,
//! `--t-panel`), and helpers for animating between two values. GPUI skips
//! animations (shows the end state) when the system asks to reduce motion.

use std::time::Duration;

use gpui_kit::{ease_out_quint, Animation, Hsla};

/// Hover and press feedback (`--t-fast`).
#[allow(dead_code)]
pub const FAST: Duration = Duration::from_millis(120);
/// Things that move or resize: a sliding highlight, a panel (`--t-panel`).
pub const PANEL: Duration = Duration::from_millis(180);

/// A one-shot animation over `duration` that settles quickly.
pub fn settle(duration: Duration) -> Animation {
    Animation::new(duration).with_easing(ease_out_quint())
}

/// `from` to `to` at `t` (0 to 1).
pub fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// A colour between `from` and `to` at `t`.
pub fn mix(from: Hsla, to: Hsla, t: f32) -> Hsla {
    // Greys have no meaningful hue: take the other colour's.
    let h_from = if from.s < 0.01 { to.h } else { from.h };
    let h_to = if to.s < 0.01 { h_from } else { to.h };
    Hsla {
        h: lerp(h_from, h_to, t),
        s: lerp(from.s, to.s, t),
        l: lerp(from.l, to.l, t),
        a: lerp(from.a, to.a, t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_colours_go_from_start_to_end() {
        assert_eq!(lerp(10., 30., 0.), 10.);
        assert_eq!(lerp(10., 30., 0.5), 20.);
        assert_eq!(lerp(10., 30., 1.), 30.);
        let a = Hsla {
            h: 0.5,
            s: 0.,
            l: 0.2,
            a: 1.,
        };
        let b = Hsla {
            h: 0.6,
            s: 0.5,
            l: 0.8,
            a: 1.,
        };
        assert_eq!(mix(a, b, 1.), b);
        assert_eq!(mix(a, b, 0.).l, 0.2);
    }
}
