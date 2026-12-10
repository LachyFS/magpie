#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
#![cfg_attr(target_family = "wasm", no_main)]

mod app;
mod assets;
mod canvas_image;
mod input;
mod store;
mod theme;
#[cfg(target_family = "wasm")]
mod web;

use gpui::{prelude::*, *};
use magpie::model::Library;
use std::path::PathBuf;
use store::Store;

/// Everything the window needs at launch.
struct Launch {
    store: Store,
    library: Library,
    paths: Vec<PathBuf>,
    notice: Option<String>,
    elsewhere: bool,
}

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

fn launch(application: Application, launch: Launch) {
    application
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
            let Launch {
                store,
                library,
                paths,
                notice,
                elsewhere,
            } = launch;
            let opening = cx.open_window(window_options(cx), move |window, cx| {
                let view = cx.new(|cx| app::Magpie::new(store, library, elsewhere, window, cx));
                view.update(cx, |view, cx| {
                    if !paths.is_empty() {
                        view.import_paths(paths, [420.0, 180.0], cx);
                    }
                    if let Some(notice) = notice {
                        view.toast(notice, cx);
                    }
                });
                view
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    log::error!("Couldn't open the Magpie window: {error:#}");
                    #[cfg(target_family = "wasm")]
                    web::report_startup_failure(&format!("Magpie couldn't start: {error:#}"));
                    cx.update(|cx| cx.quit());
                } else {
                    #[cfg(target_family = "wasm")]
                    web::remove_boot_screen();
                }
            })
            .detach();
            cx.activate(true);
        });
}

#[cfg(not(target_family = "wasm"))]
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
    let paths = arguments.into_iter().map(PathBuf::from).collect();
    let (store, library) = Store::open()?;
    launch(
        gpui_platform::application(),
        Launch {
            store,
            library,
            paths,
            notice: None,
            elsewhere: false,
        },
    );
    Ok(())
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub async fn start() {
    gpui_platform::web_init();
    let opened = web::open().await;
    web::install_listeners();
    launch(
        gpui_platform::single_threaded_web(),
        Launch {
            store: Store::new(opened.store),
            library: opened.library,
            paths: Vec::new(),
            notice: opened.notice,
            elsewhere: opened.elsewhere,
        },
    );
}
