//! LibreTune's native desktop UI (work in progress; see docs/gpui/PLAN.md).

mod bridge;
mod readouts;
mod theme;
mod workspace;

use std::sync::Arc;

use gpui_kit::*;
use libretune_backend::Backend;

use crate::bridge::{BackendHandle, GpuiHost, Paths};
use crate::theme::Appearance;
use crate::workspace::Workspace;

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("libretune-backend")
        .build()
        .expect("start the backend's tokio runtime");
    let (host, events) = GpuiHost::new(Paths::for_this_app());
    let backend = BackendHandle::new(Arc::new(Backend::new(host)), runtime.handle().clone());

    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        // Follows the system until M1 adds the setting. LIBRETUNE_APPEARANCE
        // (night / day) overrides it, for checking both palettes.
        let appearance = match std::env::var("LIBRETUNE_APPEARANCE").as_deref() {
            Ok("day") => Appearance::Day,
            Ok("night") => Appearance::Night,
            _ => match cx.window_appearance() {
                WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Day,
                WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Night,
            },
        };
        theme::install(appearance, cx);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1100.), px(720.)), cx)),
            titlebar: Some(TitlebarOptions {
                title: Some("LibreTune".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|cx| Workspace::new(backend, events, cx))
        })
        .detach();
        cx.activate(true);
    });
    drop(runtime);
}
