//! Native library storage: one `boards.json` plus owned image files, locked
//! against concurrent writers and saved atomically.
use crate::import;
use crate::model::{ImageItem, Library};
use anyhow::{Context, Result};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone)]
pub struct Storage {
    pub root: PathBuf,
    _lock: Arc<fs::File>,
}

impl Storage {
    pub fn open(root: Option<PathBuf>) -> Result<Self> {
        let root = root
            .or_else(|| std::env::var_os("MAGPIE_DATA_DIR").map(PathBuf::from))
            .or_else(|| {
                directories::ProjectDirs::from("app", "Magpie", "Magpie")
                    .map(|p| p.data_dir().to_owned())
            })
            .context("Couldn't find a folder for your boards")?;
        fs::create_dir_all(root.join("images"))?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("library.lock"))?;
        lock.try_lock()
            .context("This library is already open in another Magpie window")?;
        Ok(Self {
            root,
            _lock: Arc::new(lock),
        })
    }

    pub fn load(&self) -> Result<Library> {
        let path = self.root.join("boards.json");
        if !path.exists() {
            return Ok(Library::default());
        }
        Library::from_json(&fs::read(path)?)
    }

    pub fn save(&self, library: &Library) -> Result<()> {
        let bytes = library.to_json()?;
        let mut file = tempfile::NamedTempFile::new_in(&self.root)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        file.persist(self.root.join("boards.json"))?;
        Ok(())
    }

    pub fn asset(&self, name: &str) -> PathBuf {
        self.root.join("images").join(name)
    }

    pub fn import_path(&self, path: &Path) -> Result<ImageItem> {
        anyhow::ensure!(
            fs::metadata(path)?.len() <= import::MAX_IMAGE_BYTES as u64,
            "Images must be smaller than 100 MB"
        );
        let bytes = fs::read(path)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.import_bytes(&bytes, &name, import::Kind::Image)
    }

    pub fn import_bytes(&self, bytes: &[u8], name: &str, kind: import::Kind) -> Result<ImageItem> {
        let prepared = import::prepare(bytes, name, kind)?;
        fs::write(self.asset(&prepared.item.original), bytes)?;
        fs::write(self.asset(&prepared.item.asset), &prepared.preview_png)?;
        Ok(prepared.item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn concurrent_instances_cannot_overwrite_the_same_library() {
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::open(Some(dir.path().into())).unwrap();
        let background_worker = store.clone();
        assert!(Storage::open(Some(dir.path().into())).is_err());
        drop(store);
        assert!(Storage::open(Some(dir.path().into())).is_err());
        drop(background_worker);
        assert!(Storage::open(Some(dir.path().into())).is_ok());
    }
    #[test]
    fn imports_are_owned_and_boards_roundtrip_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::open(Some(dir.path().join("library"))).unwrap();
        let source = dir.path().join("source.png");
        image::RgbaImage::new(800, 400).save(&source).unwrap();
        let item = store.import_path(&source).unwrap();
        fs::remove_file(source).unwrap();
        assert!(store.asset(&item.asset).exists());
        assert!(store.asset(&item.original).exists());
        assert_eq!((item.width, item.height), (360.0, 180.0));
        let mut library = Library::default();
        library.board_mut().images.push(item);
        store.save(&library).unwrap();
        assert_eq!(store.load().unwrap(), library);
        library.add_board();
        store.save(&library).unwrap();
        assert_eq!(store.load().unwrap(), library);
    }
    #[test]
    fn corrupt_library_is_not_silently_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::open(Some(dir.path().into())).unwrap();
        fs::write(dir.path().join("boards.json"), b"broken").unwrap();
        assert!(store.load().is_err());
        assert_eq!(fs::read(dir.path().join("boards.json")).unwrap(), b"broken");
    }
    #[test]
    fn invalid_images_and_escaping_paths_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::open(Some(dir.path().into())).unwrap();
        assert!(
            store
                .import_bytes(b"not an image", "no.txt", import::Kind::Image)
                .is_err()
        );
        let mut library = Library::default();
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::new(2, 2)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let mut item = store
            .import_bytes(bytes.get_ref(), "test.png", import::Kind::Image)
            .unwrap();
        item.asset = "../outside.png".into();
        library.board_mut().images.push(item);
        assert!(store.save(&library).is_err());
    }
}
