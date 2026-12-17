//! The app's view of persistence. Desktop builds use the locked folder in
//! `magpie::storage`; the browser build keeps the same files in IndexedDB.
use gpui::{App, ImageSource, RenderImage, Resource, Window};
use magpie::import::Kind;
use magpie::model::{ImageItem, Library};
use std::sync::Arc;

#[cfg(not(target_family = "wasm"))]
#[derive(Clone)]
pub struct Store(magpie::storage::Storage);

#[cfg(target_family = "wasm")]
#[derive(Clone)]
pub struct Store(crate::web::WebStore);

impl Store {
    #[cfg(not(target_family = "wasm"))]
    pub fn open() -> anyhow::Result<(Self, Library)> {
        let storage = magpie::storage::Storage::open(None)?;
        let library = storage.load()?;
        Ok((Self(storage), library))
    }

    #[cfg(target_family = "wasm")]
    pub fn new(store: crate::web::WebStore) -> Self {
        Self(store)
    }

    pub fn save(&self, library: &Library) -> anyhow::Result<()> {
        self.0.save(library)
    }

    /// Decodes and keeps a copy of `bytes`. Safe to call off the main thread.
    pub fn import_bytes(&self, bytes: &[u8], name: &str, kind: Kind) -> anyhow::Result<ImageItem> {
        self.0.import_bytes(bytes, name, kind)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn import_path(&self, path: &std::path::Path) -> anyhow::Result<ImageItem> {
        self.0.import_path(path)
    }

    pub fn source(&self, asset: &str) -> ImageSource {
        #[cfg(not(target_family = "wasm"))]
        {
            ImageSource::from(self.0.asset(asset))
        }
        #[cfg(target_family = "wasm")]
        {
            match self.0.preview(asset) {
                Some(image) => ImageSource::Image(image),
                None => ImageSource::Image(Arc::new(gpui::Image::from_bytes(
                    gpui::ImageFormat::Png,
                    Vec::new(),
                ))),
            }
        }
    }

    /// A website capture's original, sharper than its preview, to draw when
    /// zoomed in. The browser keeps only previews in memory, so it has none.
    pub fn original(&self, item: &ImageItem) -> Option<Resource> {
        #[cfg(not(target_family = "wasm"))]
        {
            item.detail_above?;
            Some(Resource::Path(self.0.asset(&item.original).into()))
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = item;
            None
        }
    }

    /// Decoded preview pixels, for painting individual pixels at extreme zoom.
    pub fn render_image(
        &self,
        asset: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Arc<RenderImage>> {
        #[cfg(not(target_family = "wasm"))]
        {
            let resource = gpui::Resource::Path(self.0.asset(asset).into());
            window
                .use_asset::<gpui::ImageAssetLoader>(&resource, cx)?
                .ok()
        }
        #[cfg(target_family = "wasm")]
        {
            self.0.preview(asset)?.use_render_image(window, cx)
        }
    }
}
