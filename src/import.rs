//! Platform-neutral image import: validate, decode, orient, and build a preview.
//! Native builds write the result to disk; the browser keeps it in IndexedDB.
use crate::model::ImageItem;
use anyhow::{Context, Result};
use image::{GenericImageView, ImageDecoder, ImageReader};
use std::io::Cursor;
use uuid::Uuid;

pub const MAX_IMAGE_BYTES: usize = 100 * 1024 * 1024;
const MAX_DIMENSION: u32 = 24_000;
const PREVIEW_SIZE: u32 = 2048;
/// Captured pages are long. Their previews may be this tall, so text stays
/// readable when zoomed in, while staying within common GPU texture limits.
const PAGE_PREVIEW_HEIGHT: u32 = 8192;

/// What an image is, which decides its preview and its size on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A photo, picture, or screenshot from a file, a drop, or the clipboard.
    Image,
    /// A full-page website capture.
    Page,
}

/// A decoded image, ready to store under the asset names in `item`.
pub struct Prepared {
    pub item: ImageItem,
    pub preview_png: Vec<u8>,
}

pub fn prepare(bytes: &[u8], name: &str, kind: Kind) -> Result<Prepared> {
    anyhow::ensure!(
        bytes.len() <= MAX_IMAGE_BYTES,
        "Images must be smaller than 100 MB"
    );
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let format = reader
        .format()
        .context("Unsupported image. Try PNG, JPEG, WebP, GIF, BMP, or TIFF.")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let mut image = reader.decode().context("Couldn't decode this image")?;
    // Respect phone/camera orientation before calculating the canvas aspect ratio.
    if let Ok(mut decoder) = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .into_decoder()
        && let Ok(orientation) = decoder.orientation()
    {
        image.apply_orientation(orientation);
    }
    let (width, height) = image.dimensions();
    anyhow::ensure!(width > 0 && height > 0, "Empty image");
    let preview = match kind {
        Kind::Image => image.thumbnail(PREVIEW_SIZE, PREVIEW_SIZE),
        // A page that fits keeps its own pixels; one that doesn't shrinks to fit.
        Kind::Page if width <= PREVIEW_SIZE && height <= PAGE_PREVIEW_HEIGHT => image,
        Kind::Page => image.thumbnail(PREVIEW_SIZE, PAGE_PREVIEW_HEIGHT),
    };
    let mut preview_png = Vec::new();
    preview.write_to(&mut Cursor::new(&mut preview_png), image::ImageFormat::Png)?;
    let id = Uuid::new_v4();
    let scale = match kind {
        Kind::Image => (360.0 / width as f64).min(420.0 / height as f64),
        // A page is read top to bottom: as wide as an image, as long as it is.
        Kind::Page => 360.0 / width as f64,
    }
    .min(1.0);
    Ok(Prepared {
        item: ImageItem {
            id,
            asset: format!("{id}-preview.png"),
            original: format!("{id}.{}", format.extensions_str()[0]),
            name: display_name(name),
            x: 0.0,
            y: 0.0,
            width: width as f64 * scale,
            height: height as f64 * scale,
        },
        preview_png,
    })
}

/// File names come from the OS or the browser; keep them short and printable.
fn display_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(200).collect();
    if name.trim().is_empty() {
        "Image".into()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::new(width, height)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn previews_are_bounded_and_items_fit_the_canvas() {
        let prepared = prepare(&png(4096, 1024), "wide.png", Kind::Image).unwrap();
        let preview = image::load_from_memory(&prepared.preview_png).unwrap();
        assert_eq!(preview.dimensions(), (2048, 512));
        assert_eq!((prepared.item.width, prepared.item.height), (360.0, 90.0));
        assert!(prepared.item.original.ends_with(".png"));
        assert!(prepared.item.asset.ends_with("-preview.png"));
    }

    #[test]
    fn invalid_and_oversized_input_is_rejected() {
        assert!(prepare(b"not an image", "no.txt", Kind::Image).is_err());
        assert!(prepare(&vec![0; MAX_IMAGE_BYTES + 1], "huge.png", Kind::Image).is_err());
    }

    #[test]
    fn names_are_sanitized() {
        let prepared = prepare(&png(2, 2), "a\u{7}b\n.png", Kind::Image).unwrap();
        assert_eq!(prepared.item.name, "ab.png");
        assert_eq!(
            prepare(&png(2, 2), " \n", Kind::Image).unwrap().item.name,
            "Image"
        );
    }

    #[test]
    fn pages_keep_readable_previews_and_their_full_length() {
        let prepared = prepare(&png(1280, 6400), "page", Kind::Page).unwrap();
        let preview = image::load_from_memory(&prepared.preview_png).unwrap();
        assert_eq!(preview.dimensions(), (1280, 6400));
        assert_eq!((prepared.item.width, prepared.item.height), (360.0, 1800.0));

        let prepared = prepare(&png(1280, 12_000), "long page", Kind::Page).unwrap();
        let preview = image::load_from_memory(&prepared.preview_png).unwrap();
        assert_eq!(preview.height(), 8192);
        assert_eq!((prepared.item.width, prepared.item.height), (360.0, 3375.0));

        // The same image from a file keeps the usual bounds.
        let prepared = prepare(&png(1280, 6400), "tall.png", Kind::Image).unwrap();
        let preview = image::load_from_memory(&prepared.preview_png).unwrap();
        assert_eq!(preview.dimensions(), (410, 2048));
        assert_eq!((prepared.item.width, prepared.item.height), (84.0, 420.0));
    }
}
