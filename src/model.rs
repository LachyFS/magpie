use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Numerical guardrails, not preset limits. Double precision preserves navigation
// far beyond the old 8%–600% range while keeping GPU coordinates finite.
pub const MIN_ZOOM: f64 = 1e-9;
pub const MAX_ZOOM: f64 = 1e9;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub fn world(&self, screen: [f64; 2]) -> [f64; 2] {
        [
            (screen[0] - self.x) / self.zoom,
            (screen[1] - self.y) / self.zoom,
        ]
    }

    pub fn screen(&self, world: [f64; 2]) -> [f64; 2] {
        [world[0] * self.zoom + self.x, world[1] * self.zoom + self.y]
    }

    pub fn zoom_at(&mut self, screen: [f64; 2], zoom: f64) {
        if !zoom.is_finite() || zoom <= 0.0 || !screen.iter().all(|v| v.is_finite()) {
            return;
        }
        let world = self.world(screen);
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.x = screen[0] - world[0] * self.zoom;
        self.y = screen[1] - world[1] * self.zoom;
    }

    pub fn fit(&mut self, items: &[ImageItem], viewport: [f64; 2]) {
        let Some(first) = items.first() else {
            *self = Self::default();
            return;
        };
        let mut bounds = [
            first.x,
            first.y,
            first.x + first.width,
            first.y + first.height,
        ];
        for item in items.iter().skip(1) {
            bounds[0] = bounds[0].min(item.x);
            bounds[1] = bounds[1].min(item.y);
            bounds[2] = bounds[2].max(item.x + item.width);
            bounds[3] = bounds[3].max(item.y + item.height);
        }
        let available = [
            (viewport[0] - 160.0).max(100.0),
            (viewport[1] - 210.0).max(100.0),
        ];
        self.zoom = (available[0] / (bounds[2] - bounds[0]))
            .min(available[1] / (bounds[3] - bounds[1]))
            .clamp(MIN_ZOOM, MAX_ZOOM);
        self.x = viewport[0] / 2.0 - (bounds[0] + bounds[2]) / 2.0 * self.zoom;
        self.y = viewport[1] / 2.0 - (bounds[1] + bounds[3]) / 2.0 * self.zoom;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageItem {
    pub id: Uuid,
    pub asset: String,
    pub original: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Website captures keep an original sharper than their preview. Once the
    /// item is drawn wider than this many pixels, the board draws the original.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_above: Option<u32>,
}

impl ImageItem {
    pub fn contains(&self, p: [f64; 2]) -> bool {
        p[0] >= self.x
            && p[0] <= self.x + self.width
            && p[1] >= self.y
            && p[1] <= self.y + self.height
    }

    pub fn resize(&mut self, initial: [f64; 2], delta: [f64; 2]) {
        let ratio = initial[1] / initial[0];
        let width = if delta[0].abs() >= delta[1].abs() {
            initial[0] + delta[0]
        } else {
            (initial[1] + delta[1]) / ratio
        };
        self.width = width.clamp(32.0, 12000.0);
        self.height = self.width * ratio;
    }
}

/// Lays a batch of new images out in a near-square grid of centred rows,
/// with the whole block centred on `center` (world coordinates).
pub fn arrange(items: &mut [ImageItem], center: [f64; 2]) {
    const GAP: f64 = 24.0;
    if items.is_empty() {
        return;
    }
    let columns = (items.len() as f64).sqrt().ceil() as usize;
    let row_height = |row: &[ImageItem]| row.iter().map(|item| item.height).fold(0.0, f64::max);
    let rows = items.len().div_ceil(columns);
    let height = items.chunks(columns).map(row_height).sum::<f64>() + GAP * (rows - 1) as f64;
    let mut y = center[1] - height / 2.0;
    for row in items.chunks_mut(columns) {
        let row_width =
            row.iter().map(|item| item.width).sum::<f64>() + GAP * (row.len() - 1) as f64;
        let tallest = row_height(row);
        let mut x = center[0] - row_width / 2.0;
        for item in row {
            item.x = x;
            item.y = y + (tallest - item.height) / 2.0;
            x += item.width + GAP;
        }
        y += tallest + GAP;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub id: Uuid,
    pub name: String,
    pub camera: Camera,
    pub images: Vec<ImageItem>,
}

impl Board {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            camera: Camera::default(),
            images: vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub version: u32,
    pub active: Uuid,
    pub boards: Vec<Board>,
}

impl Default for Library {
    fn default() -> Self {
        let board = Board::new("Untitled board");
        Self {
            version: 1,
            active: board.id,
            boards: vec![board],
        }
    }
}

impl Library {
    pub fn board(&self) -> &Board {
        self.boards
            .iter()
            .find(|b| b.id == self.active)
            .expect("validated active board")
    }
    pub fn board_mut(&mut self) -> &mut Board {
        self.boards
            .iter_mut()
            .find(|b| b.id == self.active)
            .expect("validated active board")
    }

    pub fn add_board(&mut self) {
        let mut number = self.boards.len() + 1;
        while self
            .boards
            .iter()
            .any(|b| b.name == format!("Untitled {number}"))
        {
            number += 1;
        }
        let board = Board::new(format!("Untitled {number}"));
        self.active = board.id;
        self.boards.push(board);
    }

    /// Removes a board. Deleting the active board selects its neighbour,
    /// keeping the list position stable instead of jumping to the end.
    pub fn delete(&mut self, id: Uuid) {
        let Some(index) = self.boards.iter().position(|b| b.id == id) else {
            return;
        };
        self.boards.remove(index);
        if self.boards.is_empty() {
            self.boards.push(Board::new("Untitled board"));
        }
        if self.active == id {
            self.active = self.boards[index.min(self.boards.len() - 1)].id;
        }
    }

    pub fn delete_active(&mut self) {
        self.delete(self.active);
    }

    pub fn from_json(bytes: &[u8]) -> anyhow::Result<Self> {
        let library: Library = serde_json::from_slice(bytes).map_err(|error| {
            anyhow::anyhow!("Couldn't read boards.json; it has been left untouched ({error})")
        })?;
        library.validate()?;
        Ok(library)
    }

    pub fn to_json(&self) -> anyhow::Result<Vec<u8>> {
        self.validate()?;
        Ok(serde_json::to_vec_pretty(self)?)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.version == 1,
            "This library was created by a newer version of Magpie."
        );
        anyhow::ensure!(
            !self.boards.is_empty() && self.boards.iter().any(|b| b.id == self.active),
            "The library has no active board."
        );
        for board in &self.boards {
            anyhow::ensure!(
                board.camera.x.is_finite()
                    && board.camera.y.is_finite()
                    && (MIN_ZOOM..=MAX_ZOOM).contains(&board.camera.zoom),
                "Invalid canvas position."
            );
            for item in &board.images {
                anyhow::ensure!(
                    item.x.is_finite()
                        && item.y.is_finite()
                        && item.width.is_finite()
                        && item.height.is_finite()
                        && item.width > 0.0
                        && item.height > 0.0,
                    "Invalid image dimensions."
                );
                for file in [&item.asset, &item.original] {
                    anyhow::ensure!(
                        std::path::Path::new(file).components().count() == 1
                            && matches!(
                                std::path::Path::new(file).components().next(),
                                Some(std::path::Component::Normal(_))
                            ),
                        "Invalid image path."
                    );
                }
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct History {
    undo: Vec<Library>,
    redo: Vec<Library>,
}

impl History {
    pub fn checkpoint(&mut self, library: &Library) {
        self.undo.push(library.clone());
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn undo(&mut self, library: &mut Library) -> bool {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(library, previous));
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self, library: &mut Library) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(library, next));
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item() -> ImageItem {
        ImageItem {
            id: Uuid::new_v4(),
            asset: "preview.png".into(),
            original: "original.png".into(),
            name: "image".into(),
            x: -300.0,
            y: 500.0,
            width: 400.0,
            height: 200.0,
            detail_above: None,
        }
    }
    #[test]
    fn arranged_batches_are_centred_without_overlap() {
        let mut items: Vec<_> = (0..3).map(|_| item()).collect();
        arrange(&mut items, [1000.0, -50.0]);
        let left = items.iter().map(|i| i.x).fold(f64::MAX, f64::min);
        let right = items.iter().map(|i| i.x + i.width).fold(f64::MIN, f64::max);
        let top = items.iter().map(|i| i.y).fold(f64::MAX, f64::min);
        let bottom = items
            .iter()
            .map(|i| i.y + i.height)
            .fold(f64::MIN, f64::max);
        assert_eq!(
            [(left + right) / 2.0, (top + bottom) / 2.0],
            [1000.0, -50.0]
        );
        // Three images make two columns, so the block stays close to square.
        assert_eq!(items[0].y, items[1].y);
        assert!(items[2].y >= items[0].y + items[0].height);
        assert!(items[0].x + items[0].width < items[1].x);
        let mut single = vec![item()];
        arrange(&mut single, [0.0, 0.0]);
        assert_eq!([single[0].x, single[0].y], [-200.0, -100.0]);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor_fixed_even_at_limits() {
        let mut camera = Camera {
            x: -400.0,
            y: 700.0,
            zoom: 0.8,
        };
        let cursor = [750.0, 220.0];
        let world = camera.world(cursor);
        for zoom in [1.3, MIN_ZOOM / 100.0, MAX_ZOOM * 100.0] {
            camera.zoom_at(cursor, zoom);
            let after = camera.world(cursor);
            assert!((world[0] - after[0]).abs() < 0.001 && (world[1] - after[1]).abs() < 0.001);
            assert!((MIN_ZOOM..=MAX_ZOOM).contains(&camera.zoom));
        }
    }
    #[test]
    fn invalid_zoom_input_does_not_corrupt_the_camera() {
        let initial = Camera::default();
        for zoom in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            let mut camera = initial;
            camera.zoom_at([300.0, 500.0], zoom);
            assert_eq!(camera, initial);
        }
    }

    #[test]
    fn extreme_camera_coordinates_survive_persistence() {
        let mut library = Library::default();
        library.board_mut().camera = Camera {
            x: -392.45781771469433,
            y: 161.39645479252678,
            zoom: 1.6046128816099652,
        };
        let restored: Library =
            serde_json::from_str(&serde_json::to_string(&library).unwrap()).unwrap();
        assert_eq!(
            restored, library,
            "Fractional camera coordinates roundtrip exactly"
        );
        library.board_mut().camera.zoom_at([730.0, 260.0], MAX_ZOOM);
        library.validate().unwrap();
        let restored: Library =
            serde_json::from_str(&serde_json::to_string(&library).unwrap()).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored, library);
        library.board_mut().camera.zoom_at([730.0, 260.0], MIN_ZOOM);
        library.validate().unwrap();
    }

    #[test]
    fn fit_centers_content_with_negative_coordinates() {
        let item = item();
        let mut camera = Camera::default();
        camera.fit(std::slice::from_ref(&item), [1000.0, 800.0]);
        assert_eq!(
            camera.screen([item.x + item.width / 2.0, item.y + item.height / 2.0]),
            [500.0, 400.0]
        );
    }
    #[test]
    fn resizing_preserves_aspect_ratio_and_minimum_size() {
        let mut item = item();
        item.resize([400.0, 200.0], [-900.0, 0.0]);
        assert_eq!([item.width, item.height], [32.0, 16.0]);
        item.resize([400.0, 200.0], [0.0, 200.0]);
        assert_eq!([item.width, item.height], [800.0, 400.0]);
    }
    #[test]
    fn undo_restores_deleted_boards_and_images_and_new_edits_clear_redo() {
        let mut library = Library::default();
        library.board_mut().images.push(item());
        let original = library.clone();
        let mut history = History::default();
        history.checkpoint(&library);
        library.delete_active();
        library.validate().unwrap();
        assert!(history.undo(&mut library));
        assert_eq!(library, original);
        assert!(history.redo(&mut library));
        assert!(library.board().images.is_empty());
        history.undo(&mut library);
        history.checkpoint(&library);
        library.add_board();
        assert!(!history.redo(&mut library));
    }

    #[test]
    fn deleting_a_board_selects_its_neighbour() {
        let mut library = Library::default();
        let first = library.active;
        library.add_board();
        let second = library.active;
        library.add_board();
        let third = library.active;
        library.active = second;
        library.delete_active();
        assert_eq!(library.active, third);
        library.delete_active();
        assert_eq!(library.active, first);
        library.delete_active();
        assert_eq!(library.boards.len(), 1);
        library.validate().unwrap();
    }

    #[test]
    fn deleting_another_board_keeps_the_active_one() {
        let mut library = Library::default();
        let first = library.active;
        library.add_board();
        let second = library.active;
        library.delete(first);
        assert_eq!((library.active, library.boards.len()), (second, 1));
        library.delete(Uuid::new_v4());
        assert_eq!(library.boards.len(), 1);
    }

    #[test]
    fn json_roundtrip_validates_untrusted_input() {
        let library = Library::default();
        assert_eq!(
            Library::from_json(&library.to_json().unwrap()).unwrap(),
            library
        );
        assert!(Library::from_json(b"{").is_err());
        let mut escaping = library.clone();
        escaping.board_mut().images.push(ImageItem {
            asset: "../../etc/passwd".into(),
            ..item()
        });
        assert!(escaping.to_json().is_err());
        let json = serde_json::to_vec(&escaping).unwrap();
        assert!(Library::from_json(&json).is_err());
    }
}
