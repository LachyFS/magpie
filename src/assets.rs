//! Assets compiled into the binary, so the desktop and browser builds look identical.
use gpui::{App, AssetSource, Image, ImageFormat, SharedString};
use std::{borrow::Cow, sync::Arc};

macro_rules! embedded {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../assets/", $name)))),*]
    };
}

const FILES: &[(&str, &[u8])] = embedded![
    "icons/arrow-up-right.svg",
    "icons/check.svg",
    "icons/chevron-down.svg",
    "icons/download.svg",
    "icons/fit.svg",
    "icons/globe.svg",
    "icons/hand.svg",
    "icons/image-plus.svg",
    "icons/keyboard.svg",
    "icons/loader.svg",
    "icons/minus.svg",
    "icons/more.svg",
    "icons/pencil.svg",
    "icons/plus.svg",
    "icons/pointer.svg",
    "icons/sidebar.svg",
    "icons/trash.svg",
    "icons/upload.svg",
];

const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(FILES
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::new_static(name))
            .collect())
    }
}

/// Registers Inter for every platform. Browsers have no system font list, and
/// bundling the face keeps metrics identical on macOS, Windows, and Linux.
pub fn load_fonts(cx: &App) -> anyhow::Result<()> {
    cx.text_system()
        .add_fonts(FONTS.iter().map(|font| Cow::Borrowed(*font)).collect())
}

pub fn app_icon() -> Arc<Image> {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../assets/magpie-256.png").to_vec(),
    ))
}
