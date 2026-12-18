#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod assets;
mod canvas_image;
mod input;
mod store;
mod theme;

use gpui::{prelude::*, *};
use std::path::PathBuf;
use store::Store;

fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Magpie".into()),
            // On macOS the canvas runs edge to edge beneath the traffic lights.
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(point(px(app::TRAFFIC_LIGHT_X), px(app::TRAFFIC_LIGHT_Y))),
        }),
        window_min_size: Some(size(px(720.0), px(480.0))),
        app_id: Some("app.magpie.Magpie".into()),
        ..Default::default()
    }
}

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    match arguments.first().and_then(|arg| arg.to_str()) {
        Some("--version" | "-V") => {
            println!("Magpie {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("--help" | "-h") => {
            println!(
                "Magpie {}\n\nUsage: magpie [IMAGE ...]\n\n  --version, -V    Print the version\n  --help, -h       Show this help\n\nSet MAGPIE_DATA_DIR to use a separate local library.",
                env!("CARGO_PKG_VERSION")
            );
            return Ok(());
        }
        _ => {}
    }
    let paths: Vec<PathBuf> = arguments.into_iter().map(PathBuf::from).collect();
    let (store, library) = Store::open()?;
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            if let Err(error) = assets::load_fonts(cx) {
                log::warn!("Couldn't load bundled fonts: {error:#}");
            }
            input::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let opening = cx.open_window(window_options(cx), move |window, cx| {
                let view = cx.new(|cx| app::Magpie::new(store, library, window, cx));
                if !paths.is_empty() {
                    view.update(cx, |view, cx| view.import_paths(paths, [420.0, 180.0], cx));
                }
                view
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    log::error!("Couldn't open the Magpie window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}
