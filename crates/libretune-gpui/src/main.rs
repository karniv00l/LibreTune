//! LibreTune's native desktop UI (work in progress; see docs/gpui/PLAN.md).

mod app_menus;
mod assets;
mod bridge;
mod layout;
mod leaving;
mod look;
mod menu_tree;
mod panes;
mod readouts;
mod settings_model;
mod settings_view;
mod tabs;
mod theme;
mod ui;
mod workspace;

use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::*;
use libretune_backend::Backend;

use crate::app_menus::*;
use crate::bridge::{BackendHandle, GpuiHost, Paths};
use crate::look::{AppData, Density, Look, Mode, TextSize};
use crate::workspace::Workspace;

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("libretune-backend")
        .build()
        .expect("start the backend's tokio runtime");
    let paths = Paths::for_this_app();
    let app_data = paths.app_data.clone();
    let (host, events) = GpuiHost::new(paths);
    let backend = BackendHandle::new(Arc::new(Backend::new(host)), runtime.handle().clone());

    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            assets::load_fonts(cx);
            let layout = layout::Layout::load(&app_data);
            let mut look = Look::load(&app_data);
            // LIBRETUNE_APPEARANCE=night|day overrides the saved mode for this run.
            match std::env::var("LIBRETUNE_APPEARANCE").as_deref() {
                Ok("night") => look.mode = Mode::Night,
                Ok("day") => look.mode = Mode::Day,
                _ => {}
            }
            cx.set_global(AppData(app_data));
            look::apply(look, cx.window_appearance(), cx);

            app_actions(cx);
            cx.bind_keys(key_bindings());
            cx.set_menus(menus());
            #[cfg(not(target_os = "macos"))]
            gpui_kit::component::GlobalState::global_mut(cx)
                .set_app_menus(menus().into_iter().map(|m| m.owned()).collect());
            // One main window: closing it quits, as the Tauri app does.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, window_size(), cx)),
                window_min_size: Some(size(px(720.), px(480.))),
                // The design's title bar is 52 px; centre the traffic lights in it.
                titlebar: Some(TitlebarOptions {
                    traffic_light_position: Some(workspace::traffic_lights()),
                    ..TitleBar::title_bar_options()
                }),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                let workspace = cx.new(|cx| Workspace::new(backend, events, layout, window, cx));
                workspace::install_actions(workspace.downgrade(), cx);
                workspace
            })
            .detach();
            cx.activate(true);
        });
    drop(runtime);
}

/// The first window's size. Debug builds take `LIBRETUNE_DEBUG_SIZE=900x700`,
/// for checking narrow layouts.
fn window_size() -> Size<Pixels> {
    #[cfg(debug_assertions)]
    if let Some((w, h)) = std::env::var("LIBRETUNE_DEBUG_SIZE").ok().and_then(|v| {
        v.split_once('x')
            .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
    }) {
        return size(px(w), px(h));
    }
    size(px(1280.), px(800.))
}

/// App-wide actions: the ones that don't need the window.
fn app_actions(cx: &mut App) {
    // Quit asks about an unburned tune first: see workspace::install_actions.
    cx.on_action(|_: &TextLarger, cx| look::change(cx, |l| l.text_size = l.text_size.step(1)));
    cx.on_action(|_: &TextSmaller, cx| look::change(cx, |l| l.text_size = l.text_size.step(-1)));
    cx.on_action(|_: &TextReset, cx| look::change(cx, |l| l.text_size = TextSize::Default));
    cx.on_action(|_: &ToggleCompact, cx| {
        look::change(cx, |l| {
            l.density = match l.density {
                Density::Comfortable => Density::Compact,
                Density::Compact => Density::Comfortable,
            }
        })
    });
    cx.on_action(|_: &AppearanceSystem, cx| look::change(cx, |l| l.mode = Mode::System));
    cx.on_action(|_: &AppearanceNight, cx| look::change(cx, |l| l.mode = Mode::Night));
    cx.on_action(|_: &AppearanceDay, cx| look::change(cx, |l| l.mode = Mode::Day));
}
