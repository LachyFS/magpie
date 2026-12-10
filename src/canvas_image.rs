//! At very high magnification, paint visible source pixels in viewport space.
//! Sending trillion-pixel image bounds to a float GPU loses the whole viewport.
use gpui::{prelude::*, *};
use magpie::{
    model::{Camera, ImageItem},
    navigation::clip_rect,
};
use std::sync::Arc;

pub fn magnified_image(
    item: &ImageItem,
    camera: Camera,
    viewport: [f64; 2],
    data: Option<Arc<RenderImage>>,
) -> impl IntoElement {
    let origin = camera.screen([item.x, item.y]);
    let dimensions = [item.width * camera.zoom, item.height * camera.zoom];
    canvas(
        move |_, _, _| data,
        move |_, data, window, _| {
            paint_rect(
                origin,
                dimensions,
                viewport,
                rgb(crate::theme::IMAGE_BACKDROP).into(),
                window,
            );
            let Some(data) = data else {
                return;
            };
            let size = data.size(0);
            let (width, height) = (size.width.0 as usize, size.height.0 as usize);
            let Some(bytes) = data.as_bytes(0) else {
                return;
            };
            let pixel = [dimensions[0] / width as f64, dimensions[1] / height as f64];
            let left = (-origin[0] / pixel[0]).floor().max(0.0) as usize;
            let top = (-origin[1] / pixel[1]).floor().max(0.0) as usize;
            let right =
                (((viewport[0] - origin[0]) / pixel[0]).ceil().max(0.0) as usize).min(width);
            let bottom =
                (((viewport[1] - origin[1]) / pixel[1]).ceil().max(0.0) as usize).min(height);
            for y in top..bottom {
                for x in left..right {
                    let offset = (y * width + x) * 4;
                    // GPUI's image loader supplies BGRA pixels.
                    let color = rgba(u32::from_be_bytes([
                        bytes[offset + 2],
                        bytes[offset + 1],
                        bytes[offset],
                        bytes[offset + 3],
                    ]));
                    paint_rect(
                        [
                            origin[0] + x as f64 * pixel[0],
                            origin[1] + y as f64 * pixel[1],
                        ],
                        pixel,
                        viewport,
                        color.into(),
                        window,
                    );
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// A crisp outline drawn in viewport space, so it survives any magnification.
pub fn selection_outline(
    origin: [f64; 2],
    dimensions: [f64; 2],
    viewport: [f64; 2],
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let [x, y] = [origin[0] - 2.0, origin[1] - 2.0];
            let [w, h] = [dimensions[0] + 4.0, dimensions[1] + 4.0];
            let color: Hsla = rgb(crate::theme::ACCENT).into();
            for (origin, size) in [
                ([x, y], [w, 1.5]),
                ([x, y + h - 1.5], [w, 1.5]),
                ([x, y], [1.5, h]),
                ([x + w - 1.5, y], [1.5, h]),
            ] {
                paint_rect(origin, size, viewport, color, window);
            }
        },
    )
    .absolute()
    .size_full()
}

fn paint_rect(
    origin: [f64; 2],
    dimensions: [f64; 2],
    viewport: [f64; 2],
    color: Hsla,
    window: &mut Window,
) {
    if let Some([x, y, w, h]) = clip_rect(origin, dimensions, viewport) {
        window.paint_quad(fill(
            Bounds::new(
                point(px(x as f32), px(y as f32)),
                size(px(w as f32), px(h as f32)),
            ),
            color,
        ));
    }
}
