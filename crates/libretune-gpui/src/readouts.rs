//! What the M0 window shows for a live channel, and how fast data arrives.
//! Pure functions, so they are tested without a window.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use libretune_backend::channels::ChannelInfo;
use libretune_backend::ini_meta::GaugeInfo;

/// How a value sits against its gauge's limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Normal,
    Warn,
    Danger,
}

/// One live value, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Readout {
    pub label: String,
    pub value: String,
    pub units: String,
    pub level: Level,
}

/// A readout for an INI gauge: its title, units, decimal places and
/// warning / danger limits.
pub fn gauge_readout(gauge: &GaugeInfo, values: &HashMap<String, f64>) -> Readout {
    let value = values.get(&gauge.channel).copied();
    Readout {
        label: if gauge.title.trim().is_empty() {
            gauge.channel.clone()
        } else {
            gauge.title.clone()
        },
        value: value
            .map(|v| format_digits(v, gauge.digits))
            .unwrap_or_else(|| "—".into()),
        units: gauge.units.clone(),
        level: value.map(|v| level(gauge, v)).unwrap_or(Level::Normal),
    }
}

/// A readout for a bare channel (no INI gauge): its INI label and units.
/// A short, readable name for a channel: the title of a gauge that shows it,
/// else the INI's label for it, else its name. (Status-bar channels are raw
/// names like `RPMValue`.)
pub fn channel_label(name: &str, gauges: &[GaugeInfo], infos: &[ChannelInfo]) -> String {
    gauges
        .iter()
        .find(|g| g.channel == name)
        .map(|g| g.title.clone())
        .or_else(|| {
            infos
                .iter()
                .find(|i| i.name == name)
                .and_then(|i| i.label.clone())
        })
        .filter(|l| !l.trim().is_empty())
        .unwrap_or_else(|| name.to_string())
}

pub fn channel_readout(
    name: &str,
    infos: &[ChannelInfo],
    values: &HashMap<String, f64>,
) -> Readout {
    let info = infos.iter().find(|i| i.name == name);
    Readout {
        label: info
            .and_then(|i| i.label.clone())
            .filter(|l| !l.trim().is_empty())
            .unwrap_or_else(|| name.to_string()),
        value: values
            .get(name)
            .map(|v| format_auto(*v))
            .unwrap_or_else(|| "—".into()),
        units: info.map(|i| i.units.clone()).unwrap_or_default(),
        level: Level::Normal,
    }
}

/// Danger beats warning. A limit is ignored when the INI leaves it
/// unresolved (NaN), when it sits at the gauge's own end ("no limit" in most
/// INIs), or when it can't be meant: a high limit at or below the gauge's low
/// end, or a low limit at or above its high end. That last case happens when a
/// limit is an expression over a tune value that is still zero, e.g. RPM's
/// `{rpmHardLimit}` with no tune loaded.
pub fn level(g: &GaugeInfo, v: f64) -> Level {
    let low = |limit: f64| limit.is_finite() && limit != g.lo && limit < g.hi && v <= limit;
    let high = |limit: f64| limit.is_finite() && limit != g.hi && limit > g.lo && v >= limit;
    if low(g.low_danger) || high(g.high_danger) {
        Level::Danger
    } else if low(g.low_warning) || high(g.high_warning) {
        Level::Warn
    } else {
        Level::Normal
    }
}

/// `v` with exactly `digits` decimals, as the INI asks.
pub fn format_digits(v: f64, digits: u8) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    tidy_negative_zero(format!("{v:.*}", digits as usize))
}

/// A value with as many decimals as its size deserves: 2 below 10, 1 below
/// 100, none above.
pub fn format_auto(v: f64) -> String {
    let a = v.abs();
    format_digits(
        v,
        if a < 10.0 {
            2
        } else if a < 100.0 {
            1
        } else {
            0
        },
    )
}

fn tidy_negative_zero(s: String) -> String {
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s[1..].to_string()
    } else {
        s
    }
}

/// Updates per second over the last second.
#[derive(Debug, Default)]
pub struct RateMeter {
    seen: VecDeque<Instant>,
}

impl RateMeter {
    pub fn tick(&mut self, now: Instant) {
        self.seen.push_back(now);
        self.trim(now);
    }

    pub fn per_second(&mut self, now: Instant) -> usize {
        self.trim(now);
        self.seen.len()
    }

    fn trim(&mut self, now: Instant) {
        while let Some(first) = self.seen.front() {
            if now.duration_since(*first) > Duration::from_secs(1) {
                self.seen.pop_front();
            } else {
                break;
            }
        }
    }
}

/// The status bar's logging item: "Not logging", or "Logging 03:07"
/// (hours when there are any: "Logging 1:02:03").
pub fn logging_label(recording: bool, duration_ms: u64) -> String {
    if !recording {
        return "Not logging".to_string();
    }
    let secs = duration_ms / 1000;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("Logging {h}:{m:02}:{s:02}")
    } else {
        format!("Logging {m:02}:{s:02}")
    }
}

/// Whether the logging dot is lit: it blinks once a second while logging.
pub fn logging_dot_lit(recording: bool, duration_ms: u64) -> bool {
    recording && (duration_ms / 1000).is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gauge() -> GaugeInfo {
        GaugeInfo {
            name: "CLTGauge".into(),
            channel: "coolant".into(),
            title: "Coolant temp".into(),
            units: "°C".into(),
            lo: -40.0,
            hi: 140.0,
            low_danger: -40.0,
            low_warning: 10.0,
            high_warning: 100.0,
            high_danger: 110.0,
            digits: 1,
        }
    }

    #[test]
    fn channel_labels_prefer_a_gauge_title_then_the_ini_label() {
        let infos = vec![ChannelInfo {
            name: "TPSValue".into(),
            label: Some("Throttle".into()),
            units: "%".into(),
            scale: 1.0,
            translate: 0.0,
        }];
        assert_eq!(channel_label("coolant", &[gauge()], &infos), "Coolant temp");
        assert_eq!(channel_label("TPSValue", &[gauge()], &infos), "Throttle");
        assert_eq!(channel_label("RPMValue", &[gauge()], &infos), "RPMValue");
    }

    #[test]
    fn a_gauge_readout_uses_the_ini_title_units_and_digits() {
        let values = HashMap::from([("coolant".to_string(), 87.26)]);
        assert_eq!(
            gauge_readout(&gauge(), &values),
            Readout {
                label: "Coolant temp".into(),
                value: "87.3".into(),
                units: "°C".into(),
                level: Level::Normal
            }
        );
        let no_title = GaugeInfo {
            title: " ".into(),
            ..gauge()
        };
        let r = gauge_readout(&no_title, &HashMap::new());
        assert_eq!((r.label.as_str(), r.value.as_str()), ("coolant", "—"));
    }

    #[test]
    fn levels_follow_the_gauge_limits() {
        let g = gauge();
        assert_eq!(level(&g, 50.0), Level::Normal);
        assert_eq!(level(&g, 5.0), Level::Warn);
        assert_eq!(level(&g, 100.0), Level::Warn);
        assert_eq!(level(&g, 115.0), Level::Danger);
        // low_danger sits at the gauge's own low end: no limit.
        assert_eq!(level(&g, -40.0), Level::Warn);
        let unresolved = GaugeInfo {
            high_danger: f64::NAN,
            ..gauge()
        };
        assert_eq!(level(&unresolved, 115.0), Level::Warn);
    }

    #[test]
    fn limits_that_cannot_be_meant_are_ignored() {
        // The demo INI's RPM gauge with an all-zero tune: rpmHardLimit = 0.
        let rpm = GaugeInfo {
            lo: 0.0,
            hi: 2000.0,
            low_danger: 200.0,
            low_warning: 0.0,
            high_warning: -500.0,
            high_danger: 0.0,
            digits: 0,
            ..gauge()
        };
        assert_eq!(level(&rpm, 632.0), Level::Normal);
        assert_eq!(level(&rpm, 150.0), Level::Danger);
        let low_above_top = GaugeInfo {
            low_warning: 500.0,
            ..gauge()
        };
        assert_eq!(level(&low_above_top, 50.0), Level::Normal);
    }

    #[test]
    fn a_channel_readout_uses_the_ini_label_and_units() {
        let infos = vec![ChannelInfo {
            name: "RPMValue".into(),
            label: Some("Engine speed".into()),
            units: "RPM".into(),
            scale: 1.0,
            translate: 0.0,
        }];
        let values = HashMap::from([("RPMValue".to_string(), 912.4)]);
        let r = channel_readout("RPMValue", &infos, &values);
        assert_eq!(
            (r.label.as_str(), r.value.as_str(), r.units.as_str()),
            ("Engine speed", "912", "RPM")
        );
        assert_eq!(channel_readout("x", &infos, &values).label, "x");
    }

    #[test]
    fn values_get_decimals_by_size_or_by_the_ini() {
        assert_eq!(format_auto(0.987), "0.99");
        assert_eq!(format_auto(14.71), "14.7");
        assert_eq!(format_auto(-12.0), "-12.0");
        assert_eq!(format_auto(6500.4), "6500");
        assert_eq!(format_auto(-0.001), "0.00");
        assert_eq!(format_auto(f64::NAN), "—");
        assert_eq!(format_digits(14.7, 3), "14.700");
        assert_eq!(format_digits(-0.04, 1), "0.0");
    }

    #[test]
    fn the_logging_item_counts_minutes_and_hours_and_blinks() {
        assert_eq!(logging_label(false, 99_000), "Not logging");
        assert_eq!(logging_label(true, 0), "Logging 00:00");
        assert_eq!(logging_label(true, 187_400), "Logging 03:07");
        assert_eq!(logging_label(true, 3_723_000), "Logging 1:02:03");
        assert!(logging_dot_lit(true, 400) && !logging_dot_lit(true, 1_400));
        assert!(!logging_dot_lit(false, 400));
    }

    #[test]
    fn rate_counts_the_last_second() {
        let start = Instant::now();
        let mut rate = RateMeter::default();
        for i in 0..20 {
            rate.tick(start + Duration::from_millis(i * 100));
        }
        // At 1.9 s the ticks from 0.9 s on are within the last second.
        assert_eq!(rate.per_second(start + Duration::from_millis(1900)), 11);
        assert_eq!(rate.per_second(start + Duration::from_secs(5)), 0);
    }
}
