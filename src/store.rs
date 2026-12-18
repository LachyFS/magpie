//! The app's view of persistence: the locked folder in `magpie::storage`.
use gpui::{App, ImageSource, RenderImage, Resource, Window};
use magpie::import::Kind;
use magpie::model::{ImageItem, Library};
use std::sync::Arc;

#[derive(Clone)]
pub struct Store(magpie::storage::Storage);

impl Store {
    pub fn open() -> anyhow::Result<(Self, Library)> {
        let storage = magpie::storage::Storage::open(None)?;
        let library = storage.load()?;
        Ok((Self(storage), library))
    }

    pub fn save(&self, library: &Library) -> anyhow::Result<()> {
        self.0.save(library)
    }

    /// Decodes and keeps a copy of `bytes`. Safe to call off the main thread.
    pub fn import_bytes(&self, bytes: &[u8], name: &str, kind: Kind) -> anyhow::Result<ImageItem> {
        self.0.import_bytes(bytes, name, kind)
    }

    pub fn import_path(&self, path: &std::path::Path) -> anyhow::Result<ImageItem> {
        self.0.import_path(path)
    }

    pub fn source(&self, asset: &str) -> ImageSource {
        ImageSource::from(self.0.asset(asset))
    }

    /// A website capture's original, sharper than its preview, to draw when
    /// zoomed in.
    pub fn original(&self, item: &ImageItem) -> Option<Resource> {
        Some(Resource::Path(self.0.asset(&item.original).into()))
    }

    /// Decoded preview pixels, for painting individual pixels at extreme zoom.
    pub fn render_image(
        &self,
        asset: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Arc<RenderImage>> {
        let resource = gpui::Resource::Path(self.0.asset(asset).into());
        window
            .use_asset::<gpui::ImageAssetLoader>(&resource, cx)?
            .ok()
    }
}
