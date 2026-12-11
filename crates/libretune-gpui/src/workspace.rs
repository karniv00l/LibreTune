//! The main window. M0: the connected ECU and its front-page channels live.

use std::collections::HashMap;
use std::time::Instant;

use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use libretune_backend::channels::ChannelInfo;
use libretune_backend::ini_meta::GaugeInfo;
use libretune_backend::types::ConnectionStatus;

use crate::bridge::{BackendHandle, UiEvent, UiEvents};
use crate::readouts::{channel_readout, gauge_readout, Level, RateMeter, Readout};
use crate::theme::{text, Lt, Palette};

/// Realtime stream interval asked of the backend, in milliseconds.
const STREAM_INTERVAL_MS: u64 = 50;

pub struct Workspace {
    backend: BackendHandle,
    status: Option<ConnectionStatus>,
    /// The INI's front-page gauges, in order.
    gauges: Vec<GaugeInfo>,
    /// Shown when the INI has no front page.
    channels: Vec<String>,
    channel_info: Vec<ChannelInfo>,
    values: HashMap<String, f64>,
    rate: RateMeter,
    error: Option<String>,
}

impl Workspace {
    pub fn new(backend: BackendHandle, events: UiEvents, cx: &mut Context<Self>) -> Self {
        Self::listen(events, cx);
        Self::start_demo(backend.clone(), cx);
        Self {
            backend,
            status: None,
            gauges: Vec::new(),
            channels: Vec::new(),
            channel_info: Vec::new(),
            values: HashMap::new(),
            rate: RateMeter::default(),
            error: None,
        }
    }

    /// Apply backend events to this view until the backend goes away.
    fn listen(mut events: UiEvents, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this.update(cx, |this, cx| this.on_event(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_event(&mut self, event: UiEvent, cx: &mut Context<Self>) {
        match event {
            UiEvent::Realtime(values) => {
                self.values = values;
                self.rate.tick(Instant::now());
            }
            UiEvent::Backend(event) => {
                if let libretune_backend::Event::RealtimeError(message) = event {
                    self.error = Some(message);
                }
            }
        }
        cx.notify();
    }

    /// M0 has no project picker yet: start the simulated ECU.
    fn start_demo(backend: BackendHandle, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = backend
                .run(|b| async move {
                    b.set_demo_mode(true).await?;
                    b.start_realtime_stream(Some(STREAM_INTERVAL_MS)).await?;
                    let status = b.get_connection_status().await?;
                    let front = b.get_frontpage().await?.map(|f| f.gauges).unwrap_or_default();
                    let all = b.get_gauge_configs().await?;
                    let gauges = front_page_gauges(&front, all);
                    let channels = b.get_status_bar_defaults().await?;
                    let info = b.get_available_channels().await?;
                    Ok::<_, libretune_backend::BackendError>((status, gauges, channels, info))
                })
                .await
                .and_then(|r| r.map_err(String::from));
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((status, gauges, channels, info)) => {
                        this.status = Some(status);
                        this.gauges = gauges;
                        this.channels = channels;
                        this.channel_info = info;
                    }
                    Err(e) => this.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn header(&self, p: &Palette, cx: &App) -> impl IntoElement {
        let ecu = self
            .status
            .as_ref()
            .and_then(|s| s.signature.clone().or_else(|| s.ini_name.clone()))
            .unwrap_or_else(|| "Starting…".into());
        let demo = self.status.as_ref().is_some_and(|s| s.demo_mode);
        h_flex()
            .h(px(44.))
            .px_4()
            .gap_3()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border)
            .text_size(px(text::BODY))
            .child(div().text_size(px(text::TITLE)).font_weight(FontWeight::SEMIBOLD).child("LibreTune"))
            .child(div().text_color(cx.theme().muted_foreground).child(ecu))
            .when(demo, |row| {
                row.child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded(px(5.))
                        .text_size(px(text::CAPTION))
                        .bg(Palette::color(&format!("{}29", p.accent)))
                        .text_color(Palette::color(p.accent))
                        .child("Demo"),
                )
            })
    }

    fn readout_grid(&self, p: &Palette, cx: &App) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        h_flex()
            .flex_wrap()
            .gap_4()
            .p_6()
            .children(self.readouts().into_iter().map(|r| {
                let value_color = match r.level {
                    Level::Normal => cx.theme().foreground,
                    Level::Warn => Palette::color(p.warn),
                    Level::Danger => Palette::color(p.danger),
                };
                v_flex()
                    .w(px(220.))
                    .p_4()
                    .gap_1()
                    .rounded(px(8.))
                    .bg(Palette::color(p.panel))
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(div().text_size(px(text::LABEL)).text_color(cx.theme().muted_foreground).child(r.label))
                    .child(
                        h_flex()
                            .items_end()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(40.))
                                    .line_height(px(44.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(value_color)
                                    .child(r.value),
                            )
                            .child(
                                div()
                                    .pb(px(6.))
                                    .text_size(px(text::BODY))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(r.units),
                            ),
                    )
            }))
    }

    fn status_bar(&mut self, p: &Palette, cx: &App) -> impl IntoElement {
        let rate = self.rate.per_second(Instant::now());
        let live = rate > 0;
        let (dot, text) = match (&self.error, live) {
            (Some(e), _) => (p.danger, e.clone()),
            (None, true) => (p.ok, "Live".to_string()),
            (None, false) => (p.faint, "Waiting for data".to_string()),
        };
        h_flex()
            .h(px(28.))
            .px_3()
            .gap_2()
            .bg(cx.theme().status_bar)
            .border_t_1()
            .border_color(cx.theme().border)
            .text_size(px(text::CAPTION))
            .text_color(cx.theme().muted_foreground)
            .child(div().size(px(7.)).rounded_full().bg(Palette::color(dot)))
            .child(text)
            .child(div().flex_1())
            .child(
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(format!("{rate} updates/s")),
            )
    }
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *Lt::get(cx);
        // Keep the rate display honest when updates stop arriving.
        cx.on_next_frame(_window, |_, _, cx| cx.notify());
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.header(&p, cx))
            .child(div().flex_1().child(self.readout_grid(&p, cx)))
            .child(self.status_bar(&p, cx))
    }
}

impl Workspace {
    fn readouts(&self) -> Vec<Readout> {
        if self.gauges.is_empty() {
            self.channels.iter().map(|c| channel_readout(c, &self.channel_info, &self.values)).collect()
        } else {
            self.gauges.iter().map(|g| gauge_readout(g, &self.values)).collect()
        }
    }

    /// The backend, for views added in later milestones.
    #[allow(dead_code)]
    pub fn backend(&self) -> &BackendHandle {
        &self.backend
    }
}

/// The gauges the INI's front page names, in its order; names with no
/// gauge definition are skipped.
fn front_page_gauges(front: &[String], all: Vec<GaugeInfo>) -> Vec<GaugeInfo> {
    front.iter().filter_map(|name| all.iter().find(|g| &g.name == name).cloned()).collect()
}

#[cfg(test)]
mod tests {
    // Not `super::*`: that brings in gpui's own `test` macro.
    use super::{front_page_gauges, GaugeInfo};

    fn gauge(name: &str) -> GaugeInfo {
        GaugeInfo {
            name: name.into(),
            channel: name.to_lowercase(),
            title: name.into(),
            units: String::new(),
            lo: 0.0,
            hi: 1.0,
            low_warning: 0.0,
            high_warning: 1.0,
            low_danger: 0.0,
            high_danger: 1.0,
            digits: 0,
        }
    }

    #[test]
    fn front_page_gauges_keep_the_front_page_order_and_skip_unknown_names() {
        let all = vec![gauge("A"), gauge("B"), gauge("C")];
        let front = vec!["C".to_string(), "missing".into(), "A".into()];
        let names: Vec<_> = front_page_gauges(&front, all).into_iter().map(|g| g.name).collect();
        assert_eq!(names, ["C", "A"]);
    }
}
