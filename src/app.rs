use crate::{
    input::TextInput,
    store::Store,
    theme::{
        self, ACCENT, FAINT, MUTED, TEXT, Tooltip, glass, icon, icon_button, icon_button_colored,
        keys, veil,
    },
};
use gpui::{prelude::*, *};
use magpie::import::Kind;
use magpie::model::{Camera, History, ImageItem, Library};
use magpie::navigation::{CameraTransition, format_zoom, grid_spacing, parse_zoom, step_zoom};
use std::{collections::HashSet, path::PathBuf, time::Duration};
use uuid::Uuid;
use web_time::Instant;

mod chrome;

fn coord(value: Pixels) -> f64 {
    f32::from(value) as f64
}
fn pixels(value: f64) -> Pixels {
    px(value as f32)
}

/// Floating chrome keeps this distance from the window edge.
const INSET: f64 = 10.0;
const SIDEBAR_WIDTH: f64 = 236.0;
/// Canvas space covered by the open sidebar, including its margin.
const SIDEBAR_SPACE: f64 = INSET + SIDEBAR_WIDTH;
const BAR_HEIGHT: f64 = 38.0;
const SIDEBAR_SECONDS: f64 = 0.24;
const CAMERA_SECONDS: f64 = 0.16;

pub const TRAFFIC_LIGHT_X: f32 = 24.0;
pub const TRAFFIC_LIGHT_Y: f32 = 25.0;
/// macOS draws its window buttons over the canvas; chrome starts after them.
const TRAFFIC_LIGHT_SPACE: f64 = if cfg!(target_os = "macos") { 76.0 } else { 0.0 };

enum Gesture {
    Pan {
        start: [f64; 2],
        camera: Camera,
    },
    Move {
        start: [f64; 2],
        positions: Vec<(Uuid, f64, f64)>,
    },
    Resize {
        start: [f64; 2],
        id: Uuid,
        size: [f64; 2],
    },
    Marquee {
        start: [f64; 2],
        end: [f64; 2],
    },
}

/// A board's actions menu, opened from its "⋯" button or by right-clicking it.
struct BoardMenu {
    board: Uuid,
    /// Where a right-click opened it; `None` anchors it to the "⋯" button.
    position: Option<Point<Pixels>>,
}

#[derive(Clone, Copy, PartialEq)]
enum RenamePlace {
    Sidebar,
    Header,
}

struct Toast {
    id: usize,
    message: SharedString,
    undo: bool,
}

#[cfg(not(target_family = "wasm"))]
type CaptureCancel = magpie::capture::Cancel;
#[cfg(target_family = "wasm")]
type CaptureCancel = crate::web::Abort;

/// A website on its way to the board.
struct Capture {
    id: usize,
    site: SharedString,
    cancel: CaptureCancel,
}

pub struct Magpie {
    store: Store,
    library: Library,
    history: History,
    selected: HashSet<Uuid>,
    focus: FocusHandle,
    gesture: Option<Gesture>,
    before_gesture: Option<Library>,
    space: bool,
    hand: bool,
    sidebar_open: bool,
    sidebar_motion: Option<Instant>,
    help_open: bool,
    rename: Option<Entity<TextInput>>,
    rename_place: RenamePlace,
    board_menu: Option<BoardMenu>,
    zoom_input: Option<Entity<TextInput>>,
    zoom_error: bool,
    /// The "Capture a website" field, while it's open.
    link_input: Option<Entity<TextInput>>,
    link_error: bool,
    capture: Option<Capture>,
    captures: usize,
    motion: Option<(Instant, CameraTransition)>,
    importing: bool,
    save_task: Option<Task<()>>,
    toast: Option<Toast>,
    toast_task: Option<Task<()>>,
    toasts: usize,
    drop_hover: bool,
    /// The browser library is open in a newer tab; this one is read-only.
    elsewhere: bool,
    viewport: [f64; 2],
    /// Website captures' originals, drawn while zoomed in. They're large, so
    /// each is freed once it's off screen or the preview is enough again.
    originals: Entity<RetainAllImageCache>,
    shown_originals: HashSet<Resource>,
    #[cfg(target_family = "wasm")]
    _web_events: Task<()>,
}

impl Magpie {
    pub fn new(
        store: Store,
        library: Library,
        elsewhere: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.on_app_quit(|this, _| {
            // A capture's browser would otherwise outlive the app.
            this.cancel_capture();
            if let Err(error) = this.store.save(&this.library) {
                log::error!("Couldn't save boards: {error:#}");
            }
            async {}
        })
        .detach();
        // Browser tabs don't quit the app: they close, often inside the save debounce.
        #[cfg(target_family = "wasm")]
        {
            let view = cx.weak_entity();
            let mut app = cx.to_async();
            crate::web::on_page_hide(move || {
                let _ = view.update(&mut app, |this, cx| {
                    if this.save_task.take().is_some() {
                        this.write_library(cx);
                    }
                });
            });
        }
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            view.update(cx, |this, cx| this.prepare_close(cx))
                .unwrap_or(true)
        });
        window.set_window_title(&format!("{} — Magpie", library.board().name));
        Self {
            store,
            library,
            history: History::default(),
            selected: HashSet::new(),
            focus,
            gesture: None,
            before_gesture: None,
            space: false,
            hand: false,
            sidebar_open: true,
            sidebar_motion: None,
            help_open: false,
            rename: None,
            rename_place: RenamePlace::Header,
            board_menu: None,
            zoom_input: None,
            zoom_error: false,
            link_input: None,
            link_error: false,
            capture: None,
            captures: 0,
            originals: RetainAllImageCache::new(cx),
            shown_originals: HashSet::new(),
            motion: None,
            importing: false,
            save_task: None,
            toast: None,
            toast_task: None,
            toasts: 0,
            drop_hover: false,
            elsewhere,
            viewport: [1280.0, 820.0],
            #[cfg(target_family = "wasm")]
            _web_events: Self::listen_to_browser(cx),
        }
    }

    #[cfg(target_family = "wasm")]
    fn listen_to_browser(cx: &mut Context<Self>) -> Task<()> {
        use crate::web::{Origin, WebEvent};
        use futures::StreamExt;
        let mut events = crate::web::events();
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                let alive = this.update(cx, |this, cx| match event {
                    WebEvent::Files { files, origin } => {
                        if origin == Origin::Paste && this.editing_text() {
                            return;
                        }
                        let position = match origin {
                            Origin::Drop(point) => point,
                            Origin::Paste | Origin::Picker => this.import_anchor(),
                        };
                        this.import_files(files, position, cx);
                    }
                    // A link pasted into a text field belongs to the field.
                    WebEvent::Link(link) => {
                        if !this.editing_text() {
                            this.capture_link(link, cx);
                        }
                    }
                    WebEvent::DragHover(hover) => {
                        this.drop_hover = hover;
                        cx.notify();
                    }
                    WebEvent::SaveFailed(message) => this.toast(message, cx),
                    WebEvent::Replaced => {
                        this.elsewhere = true;
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
    }

    fn prepare_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.importing {
            self.toast("Finishing your import. Close again in a moment.", cx);
            return false;
        }
        self.cancel_capture();
        match self.store.save(&self.library) {
            Ok(()) => true,
            Err(error) => {
                self.toast(format!("Couldn't save your boards: {error}"), cx);
                false
            }
        }
    }

    pub fn toast(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.show_toast(message, false, cx);
    }

    fn show_toast(&mut self, message: impl Into<SharedString>, undo: bool, cx: &mut Context<Self>) {
        self.toasts += 1;
        self.toast = Some(Toast {
            id: self.toasts,
            message: message.into(),
            undo,
        });
        let id = self.toasts;
        self.toast_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|toast| toast.id == id) {
                    this.toast = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    /// Saves an edit. A browser tab can close without warning, and a write
    /// that starts while the page unloads may never land, so there an edit is
    /// written at once. The desktop app saves after a pause and when it quits.
    fn save(&mut self, cx: &mut Context<Self>) {
        if cfg!(target_family = "wasm") {
            self.save_task = None;
            self.write_library(cx);
            cx.notify();
        } else {
            self.save_later(cx);
        }
    }

    /// Saves after a short pause, so pans and zooms don't write every frame.
    fn save_later(&mut self, cx: &mut Context<Self>) {
        self.save_task = Some(cx.spawn(async |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.save_task = None;
                this.write_library(cx);
            });
        }));
        cx.notify();
    }

    fn write_library(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.store.save(&self.library) {
            self.toast(format!("Couldn't save: {error}"), cx);
        }
    }

    fn checkpoint(&mut self) {
        self.history.checkpoint(&self.library);
    }

    fn board_changed(&mut self, window: &mut Window) {
        window.set_window_title(&format!("{} — Magpie", self.library.board().name));
    }

    fn reset_transient(&mut self, cx: &mut Context<Self>) {
        self.finish_gesture(cx);
        self.motion = None;
        self.zoom_input = None;
        self.link_input = None;
        self.rename = None;
        self.board_menu = None;
        self.help_open = false;
        self.selected.clear();
    }

    /// Whether a text field has the keyboard, so pastes belong to it.
    fn editing_text(&self) -> bool {
        self.rename.is_some() || self.zoom_input.is_some() || self.link_input.is_some()
    }

    fn new_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_transient(cx);
        self.checkpoint();
        self.library.add_board();
        self.board_changed(window);
        self.focus.focus(window, cx);
        self.save(cx);
    }

    fn switch_board(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        if id == self.library.active {
            return;
        }
        self.reset_transient(cx);
        self.library.active = id;
        self.board_changed(window);
        self.focus.focus(window, cx);
        self.save(cx);
    }

    fn delete_board(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .library
            .boards
            .iter()
            .find(|board| board.id == id)
            .map(|board| board.name.clone())
        else {
            return;
        };
        self.reset_transient(cx);
        self.checkpoint();
        self.library.delete(id);
        self.board_changed(window);
        self.focus.focus(window, cx);
        self.save(cx);
        self.show_toast(format!("Deleted “{name}”"), true, cx);
    }

    /// Starts renaming `board` where the request came from: in its sidebar row
    /// or in the canvas title.
    fn rename_board(
        &mut self,
        board: Uuid,
        place: RenamePlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.switch_board(board, window, cx);
        self.zoom_input = None;
        self.link_input = None;
        self.help_open = false;
        self.board_menu = None;
        let name = self.library.board().name.clone();
        let input = cx.new(|cx| TextInput::new(name, "Board name", cx));
        input.focus_handle(cx).focus(window, cx);
        self.rename = Some(input);
        self.rename_place = if place == RenamePlace::Sidebar && !self.sidebar_open {
            RenamePlace::Header
        } else {
            place
        };
        cx.notify();
    }

    fn toggle_board_menu(
        &mut self,
        board: Uuid,
        position: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let reopen = position.is_some();
        if self
            .board_menu
            .as_ref()
            .is_some_and(|menu| menu.board == board)
            && !reopen
        {
            self.board_menu = None;
        } else {
            if self.rename.is_some() {
                self.rename = None;
            }
            self.board_menu = Some(BoardMenu { board, position });
        }
        cx.notify();
    }

    fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = self.rename.take() {
            let name = input
                .read(cx)
                .content
                .trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(100)
                .collect::<String>();
            if !name.is_empty() && name != self.library.board().name {
                self.checkpoint();
                self.library.board_mut().name = name;
                self.board_changed(window);
                self.save(cx);
            }
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rename = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn undo(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_transient(cx);
        let changed = if redo {
            self.history.redo(&mut self.library)
        } else {
            self.history.undo(&mut self.library)
        };
        if changed {
            self.toast = None;
            self.board_changed(window);
            self.save(cx);
        }
        cx.notify();
    }

    /// Where pasted or picked images land: the middle of the visible canvas.
    fn import_anchor(&self) -> [f64; 2] {
        self.center()
    }

    fn choose_images(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_family = "wasm")]
        {
            let _ = cx;
            crate::web::choose_files();
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: true,
                prompt: Some("Add to board".into()),
            });
            cx.spawn(async move |this, cx| match receiver.await {
                Ok(Ok(Some(paths))) => {
                    let _ = this.update(cx, |this, cx| {
                        let anchor = this.import_anchor();
                        this.import_paths(paths, anchor, cx);
                    });
                }
                Ok(Err(error)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toast(format!("Couldn't open the file picker: {error}"), cx)
                    });
                }
                _ => {}
            })
            .detach();
        }
    }

    pub fn import_paths(
        &mut self,
        paths: Vec<PathBuf>,
        position: [f64; 2],
        cx: &mut Context<Self>,
    ) {
        #[cfg(target_family = "wasm")]
        {
            let _ = (paths, position);
            self.toast("Drop or paste images into the browser window", cx);
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let store = self.store.clone();
            self.run_import(position, cx, move || {
                let mut images = vec![];
                let mut errors = vec![];
                for path in paths {
                    match store.import_path(&path) {
                        Ok(image) => images.push(image),
                        Err(error) => errors.push(format!(
                            "{}: {error}",
                            path.file_name().unwrap_or_default().to_string_lossy()
                        )),
                    }
                }
                (images, errors)
            });
        }
    }

    #[cfg(target_family = "wasm")]
    fn import_files(
        &mut self,
        files: Vec<(String, Result<Vec<u8>, String>)>,
        position: [f64; 2],
        cx: &mut Context<Self>,
    ) {
        let store = self.store.clone();
        self.run_import(position, cx, move || {
            let mut images = vec![];
            let mut errors = vec![];
            for (name, bytes) in files {
                match bytes
                    .map_err(anyhow::Error::msg)
                    .and_then(|bytes| store.import_bytes(&bytes, &name, Kind::Image))
                {
                    Ok(image) => images.push(image),
                    Err(error) => errors.push(format!("{name}: {error}")),
                }
            }
            (images, errors)
        });
    }

    fn import_bytes(&mut self, images: Vec<Vec<u8>>, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let anchor = self.import_anchor();
        self.run_import(anchor, cx, move || {
            let mut result = vec![];
            let mut errors = vec![];
            for bytes in images {
                match store.import_bytes(&bytes, "Pasted image", Kind::Image) {
                    Ok(image) => result.push(image),
                    Err(e) => errors.push(e.to_string()),
                }
            }
            (result, errors)
        });
    }

    /// Imports run off the UI thread, then land where they were dropped.
    fn run_import(
        &mut self,
        position: [f64; 2],
        cx: &mut Context<Self>,
        work: impl FnOnce() -> (Vec<ImageItem>, Vec<String>) + Send + 'static,
    ) {
        if self.elsewhere {
            return;
        }
        if self.importing {
            self.toast("Adding images… one moment", cx);
            return;
        }
        self.importing = true;
        let board = self.library.active;
        let world = self.library.board().camera.world(position);
        let task = cx.background_executor().spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let (images, errors) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.importing = false;
                this.finish_import(board, world, images, errors, cx)
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_import(
        &mut self,
        board: Uuid,
        position: [f64; 2],
        images: Vec<ImageItem>,
        errors: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let count = self.place_images(board, position, images, cx);
        let noun = |n: usize| if n == 1 { "image" } else { "images" };
        if let Some(error) = errors.first() {
            self.toast(
                if count == 0 {
                    error.clone()
                } else {
                    format!(
                        "{count} {} added · {} skipped. {error}",
                        noun(count),
                        errors.len()
                    )
                },
                cx,
            );
        } else if count > 0 {
            self.toast(format!("{count} {} added", noun(count)), cx);
        }
        cx.notify();
    }

    /// Adds new images to `board`, centred on `position`, selects them, and
    /// brings them into view. Returns how many landed: none if the board is gone.
    fn place_images(
        &mut self,
        board: Uuid,
        position: [f64; 2],
        mut images: Vec<ImageItem>,
        cx: &mut Context<Self>,
    ) -> usize {
        let count = images.len();
        if count == 0 || !self.library.boards.iter().any(|b| b.id == board) {
            return 0;
        }
        self.checkpoint();
        let active = self.library.active == board;
        magpie::model::arrange(&mut images, position);
        // Frame the new images if any of them would land under the chrome
        // or off-screen.
        let margin = 24.0;
        let (left, top) = (self.canvas_left() + margin, BAR_HEIGHT + INSET + margin);
        let (right, bottom) = (self.viewport[0] - margin, self.viewport[1] - 64.0 - margin);
        let Some(target) = self.library.boards.iter_mut().find(|b| b.id == board) else {
            return 0;
        };
        let camera = target.camera;
        let visible = images.iter().all(|item| {
            let [x0, y0] = camera.screen([item.x, item.y]);
            let [x1, y1] = camera.screen([item.x + item.width, item.y + item.height]);
            x0 >= left && y0 >= top && x1 <= right && y1 <= bottom
        });
        if active {
            self.selected = images.iter().map(|item| item.id).collect();
        }
        target.images.extend(images);
        if active && !visible {
            self.fit(true, cx);
        }
        self.save(cx);
        count
    }

    /// Captures the whole page at `link` and adds it to the board that was
    /// active when the capture started, where the view was then.
    fn capture_link(&mut self, link: String, cx: &mut Context<Self>) {
        if self.elsewhere {
            return;
        }
        if let Some(capture) = &self.capture {
            self.toast(format!("Still capturing {}…", capture.site), cx);
            return;
        }
        self.captures += 1;
        let id = self.captures;
        let board = self.library.active;
        let world = self.library.board().camera.world(self.import_anchor());
        let cancel = CaptureCancel::default();
        let task = self.capture_task(link.clone(), cancel.clone(), cx);
        self.capture = Some(Capture {
            id,
            site: magpie::capture::site(&link).into(),
            cancel,
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.finish_capture(id, board, world, result, cx)
            });
        })
        .detach();
        cx.notify();
    }

    /// Drives a local headless browser, which blocks, so off the UI thread.
    #[cfg(not(target_family = "wasm"))]
    fn capture_task(
        &self,
        link: String,
        cancel: CaptureCancel,
        cx: &mut Context<Self>,
    ) -> Task<anyhow::Result<ImageItem>> {
        let store = self.store.clone();
        cx.background_executor().spawn(async move {
            let page = magpie::capture::capture(&link, &cancel)?;
            let name = magpie::capture::image_name(&page.title, &link);
            store.import_bytes(&page.image, &name, Kind::Page)
        })
    }

    /// Asks the site's capture endpoint, since a tab can't read other sites.
    #[cfg(target_family = "wasm")]
    fn capture_task(
        &self,
        link: String,
        cancel: CaptureCancel,
        cx: &mut Context<Self>,
    ) -> Task<anyhow::Result<ImageItem>> {
        let store = self.store.clone();
        cx.foreground_executor().spawn(async move {
            let page = crate::web::capture(&link, &cancel).await?;
            let name = magpie::capture::image_name(&page.title, &link);
            store.import_bytes(&page.image, &name, Kind::Page)
        })
    }

    fn finish_capture(
        &mut self,
        id: usize,
        board: Uuid,
        position: [f64; 2],
        result: anyhow::Result<ImageItem>,
        cx: &mut Context<Self>,
    ) {
        // A cancelled capture's result has nowhere to go.
        if self.capture.as_ref().is_none_or(|capture| capture.id != id) {
            return;
        }
        let Some(Capture { site, .. }) = self.capture.take() else {
            return;
        };
        match result {
            Ok(item) => {
                if self.place_images(board, position, vec![item], cx) > 0 {
                    self.toast(format!("Captured {site}"), cx);
                }
            }
            Err(error) => self.toast(error.to_string(), cx),
        }
        cx.notify();
    }

    fn cancel_capture(&mut self) {
        if let Some(capture) = self.capture.take() {
            capture.cancel.cancel();
        }
    }

    fn toggle_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.link_input.is_some() {
            self.close_link(window, cx);
            return;
        }
        let input = cx.new(|cx| TextInput::new(String::new(), "Paste or type a web address", cx));
        input.focus_handle(cx).focus(window, cx);
        self.link_input = Some(input);
        self.link_error = false;
        self.zoom_input = None;
        self.help_open = false;
        self.rename = None;
        self.board_menu = None;
        cx.notify();
    }

    fn close_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.link_input = None;
        self.link_error = false;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn submit_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let link = self
            .link_input
            .as_ref()
            .and_then(|input| magpie::capture::parse_link(&input.read(cx).content, true));
        if let Some(link) = link {
            self.close_link(window, cx);
            self.capture_link(link, cx);
        } else {
            self.link_error = true;
            cx.notify();
        }
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        if self.importing {
            return;
        }
        const HINT: &str = "Copy an image or a link, then paste it here";
        let Some(clipboard) = cx.read_from_clipboard() else {
            self.toast(HINT, cx);
            return;
        };
        let mut images = Vec::new();
        let mut link = None;
        for entry in clipboard.into_entries() {
            match entry {
                ClipboardEntry::Image(image) => images.push(image.bytes.clone()),
                ClipboardEntry::String(text) if link.is_none() => {
                    link = magpie::capture::parse_link(text.text(), false);
                }
                _ => {}
            }
        }
        // Copying an image in a browser also copies its address; the image wins.
        if !images.is_empty() {
            self.import_bytes(images, cx);
        } else if let Some(link) = link {
            self.capture_link(link, cx);
        } else {
            self.toast(HINT, cx);
        }
    }

    fn delete_selection(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            return;
        }
        let count = self.selected.len();
        self.checkpoint();
        self.library
            .board_mut()
            .images
            .retain(|item| !self.selected.contains(&item.id));
        self.selected.clear();
        self.save(cx);
        self.show_toast(
            format!(
                "{count} {} removed",
                if count == 1 { "image" } else { "images" }
            ),
            true,
            cx,
        );
    }

    fn duplicate(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        let images = self
            .library
            .board()
            .images
            .iter()
            .filter(|i| self.selected.contains(&i.id))
            .cloned()
            .collect::<Vec<_>>();
        self.selected.clear();
        for mut item in images {
            item.id = Uuid::new_v4();
            item.x += 28.0;
            item.y += 28.0;
            self.selected.insert(item.id);
            self.library.board_mut().images.push(item);
        }
        self.save(cx);
    }

    /// Sidebar openness in [0, 1], eased while it slides.
    fn sidebar_progress(&self) -> f64 {
        let target = if self.sidebar_open { 1.0 } else { 0.0 };
        let Some(started) = self.sidebar_motion else {
            return target;
        };
        let t = (started.elapsed().as_secs_f64() / SIDEBAR_SECONDS).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(4);
        if self.sidebar_open {
            eased
        } else {
            1.0 - eased
        }
    }

    /// Left edge of the visible canvas for layout and fitting, ignoring animation.
    fn canvas_left(&self) -> f64 {
        if self.sidebar_open {
            SIDEBAR_SPACE
        } else {
            0.0
        }
    }

    fn center(&self) -> [f64; 2] {
        [
            (self.viewport[0] + self.canvas_left()) / 2.0,
            self.viewport[1] / 2.0,
        ]
    }

    fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_gesture(cx);
        self.zoom_input = None;
        self.sidebar_open = !self.sidebar_open;
        self.sidebar_motion = Some(Instant::now());
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn target_zoom(&self) -> f64 {
        self.motion
            .map_or(self.library.board().camera.zoom, |(_, motion)| {
                motion.to.zoom
            })
    }

    fn animate_to(&mut self, to: Camera, anchor: [f64; 2], cx: &mut Context<Self>) {
        self.motion = Some((
            Instant::now(),
            CameraTransition {
                from: self.library.board().camera,
                to,
                anchor,
            },
        ));
        self.save_later(cx);
    }

    fn animate_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((started, transition)) = self.motion {
            let progress = started.elapsed().as_secs_f64() / CAMERA_SECONDS;
            self.library.board_mut().camera = transition.sample(progress);
            if progress >= 1.0 {
                self.motion = None;
                self.save_later(cx);
            } else {
                window.request_animation_frame();
            }
        }
        if let Some(started) = self.sidebar_motion {
            if started.elapsed().as_secs_f64() >= SIDEBAR_SECONDS {
                self.sidebar_motion = None;
            } else {
                window.request_animation_frame();
            }
        }
    }

    fn fit(&mut self, selection: bool, cx: &mut Context<Self>) {
        if self.gesture.is_some() {
            return;
        }
        let images: Vec<_> = self
            .library
            .board()
            .images
            .iter()
            .filter(|item| !selection || self.selected.contains(&item.id))
            .cloned()
            .collect();
        if selection && images.is_empty() {
            self.toast("Select an image to zoom to it", cx);
            return;
        }
        let mut camera = self.library.board().camera;
        camera.fit(
            &images,
            [self.viewport[0] - self.canvas_left(), self.viewport[1]],
        );
        camera.x += self.canvas_left();
        self.animate_to(camera, self.center(), cx);
    }

    fn zoom_at(&mut self, anchor: [f64; 2], zoom: f64, smooth: bool, cx: &mut Context<Self>) {
        if self.gesture.is_some() {
            return;
        }
        let mut camera = self.library.board().camera;
        camera.zoom_at(anchor, zoom);
        if smooth {
            self.animate_to(camera, anchor, cx);
        } else {
            self.motion = None;
            self.library.board_mut().camera = camera;
            self.save_later(cx);
        }
    }

    fn zoom_step(&mut self, zoom_in: bool, cx: &mut Context<Self>) {
        self.zoom_at(
            self.center(),
            step_zoom(self.target_zoom(), zoom_in),
            true,
            cx,
        );
    }

    fn close_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.zoom_input = None;
        self.zoom_error = false;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn toggle_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.zoom_input.is_some() {
            self.close_zoom(window, cx);
        } else {
            let value = format_zoom(self.target_zoom());
            let input = cx.new(|cx| TextInput::new(value, "Zoom percentage", cx));
            input.focus_handle(cx).focus(window, cx);
            self.zoom_input = Some(input);
            self.zoom_error = false;
            self.link_input = None;
            self.help_open = false;
            self.rename = None;
            cx.notify();
        }
    }

    fn apply_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let zoom = self
            .zoom_input
            .as_ref()
            .and_then(|input| parse_zoom(&input.read(cx).content));
        if let Some(zoom) = zoom {
            self.zoom_at(self.center(), zoom, true, cx);
            self.close_zoom(window, cx);
        } else {
            self.zoom_error = true;
            cx.notify();
        }
    }

    fn pinch(&mut self, event: &PinchEvent, _: &mut Window, cx: &mut Context<Self>) {
        let anchor = [coord(event.position.x), coord(event.position.y)];
        if self.editing_text() || self.gesture.is_some() {
            return;
        }
        let factor = 1.0 + event.delta as f64;
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        self.zoom_at(anchor, self.library.board().camera.zoom * factor, false, cx);
        cx.stop_propagation();
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if self.rename.is_some() {
            self.finish_rename(window, cx);
        }
        self.zoom_input = None;
        self.link_input = None;
        self.board_menu = None;
        self.motion = None;
        self.help_open = false;
        let p = [coord(event.position.x), coord(event.position.y)];
        let board = self.library.board();
        let camera = board.camera;
        if self.space || self.hand || event.button != MouseButton::Left {
            self.gesture = Some(Gesture::Pan { start: p, camera });
        } else {
            let world = camera.world(p);
            let handle = if self.selected.len() == 1 {
                board
                    .images
                    .iter()
                    .find(|i| self.selected.contains(&i.id))
                    .filter(|i| {
                        let corner = camera.screen([i.x + i.width, i.y + i.height]);
                        (corner[0] - p[0]).abs() < 10.0 && (corner[1] - p[1]).abs() < 10.0
                    })
            } else {
                None
            };
            if let Some(item) = handle {
                self.gesture = Some(Gesture::Resize {
                    start: p,
                    id: item.id,
                    size: [item.width, item.height],
                });
                self.before_gesture = Some(self.library.clone());
            } else if let Some(item) = board.images.iter().rev().find(|i| i.contains(world)) {
                let id = item.id;
                if event.modifiers.shift {
                    if !self.selected.insert(id) {
                        self.selected.remove(&id);
                    }
                } else if !self.selected.contains(&id) {
                    self.selected.clear();
                    self.selected.insert(id);
                }
                let positions = self
                    .library
                    .board()
                    .images
                    .iter()
                    .filter(|i| self.selected.contains(&i.id))
                    .map(|i| (i.id, i.x, i.y))
                    .collect();
                self.gesture = Some(Gesture::Move {
                    start: p,
                    positions,
                });
                self.before_gesture = Some(self.library.clone());
            } else if event.modifiers.shift {
                self.gesture = Some(Gesture::Marquee { start: p, end: p });
            } else {
                self.selected.clear();
                self.gesture = Some(Gesture::Pan { start: p, camera });
            }
        }
        cx.notify();
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.gesture.is_none() {
            return;
        }
        if event.pressed_button.is_none() {
            self.finish_gesture(cx);
            return;
        }
        let p = [coord(event.position.x), coord(event.position.y)];
        let board = self.library.board_mut();
        match self.gesture.as_mut().unwrap() {
            Gesture::Pan { start, camera } => {
                board.camera.x = camera.x + p[0] - start[0];
                board.camera.y = camera.y + p[1] - start[1];
            }
            Gesture::Move { start, positions } => {
                let delta = [
                    (p[0] - start[0]) / board.camera.zoom,
                    (p[1] - start[1]) / board.camera.zoom,
                ];
                for (id, x, y) in positions {
                    if let Some(item) = board.images.iter_mut().find(|i| i.id == *id) {
                        item.x = *x + delta[0];
                        item.y = *y + delta[1];
                    }
                }
            }
            Gesture::Resize { start, id, size } => {
                let delta = [
                    (p[0] - start[0]) / board.camera.zoom,
                    (p[1] - start[1]) / board.camera.zoom,
                ];
                if let Some(item) = board.images.iter_mut().find(|i| i.id == *id) {
                    item.resize(*size, delta);
                }
            }
            Gesture::Marquee { end, .. } => *end = p,
        }
        cx.notify();
    }

    fn finish_gesture(&mut self, cx: &mut Context<Self>) {
        if let Some(Gesture::Marquee { start, end }) = &self.gesture {
            let board = self.library.board();
            let a = board.camera.world(*start);
            let b = board.camera.world(*end);
            for item in &board.images {
                if item.x < a[0].max(b[0])
                    && item.x + item.width > a[0].min(b[0])
                    && item.y < a[1].max(b[1])
                    && item.y + item.height > a[1].min(b[1])
                {
                    self.selected.insert(item.id);
                }
            }
        }
        // A click that moved nothing has nothing to save.
        let changed = match &self.gesture {
            Some(Gesture::Pan { camera, .. }) => *camera != self.library.board().camera,
            _ => self
                .before_gesture
                .as_ref()
                .is_some_and(|before| *before != self.library),
        };
        if let Some(before) = self.before_gesture.take()
            && before != self.library
        {
            self.history.checkpoint(&before);
        }
        if self.gesture.take().is_some() && changed {
            self.save(cx);
        }
    }

    fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.editing_text() || self.gesture.is_some() {
            return;
        }
        let delta = event.delta.pixel_delta(pixels(40.0));
        if event.modifiers.control || event.modifiers.platform {
            let anchor = [coord(event.position.x), coord(event.position.y)];
            // High-resolution trackpad input follows the fingers directly. Wheel
            // ticks ease towards a target, accumulating even between frames.
            let smooth = !event.delta.precise();
            let zoom = if smooth {
                self.target_zoom()
            } else {
                self.library.board().camera.zoom
            };
            let distance = if event.modifiers.shift && delta.y == pixels(0.0) {
                coord(delta.x)
            } else {
                coord(delta.y)
            };
            let sensitivity = if smooth { 0.0015 } else { 0.004 };
            let factor = (distance.clamp(-500.0, 500.0) * sensitivity).exp();
            self.zoom_at(anchor, zoom * factor, smooth, cx);
        } else {
            self.motion = None;
            let camera = &mut self.library.board_mut().camera;
            if event.modifiers.shift && !event.delta.precise() {
                // X11 already translates Shift+wheel into horizontal deltas.
                camera.x += if delta.y == pixels(0.0) {
                    coord(delta.x)
                } else {
                    coord(delta.y)
                };
            } else {
                camera.x += coord(delta.x);
                camera.y += coord(delta.y);
            }
            self.save_later(cx);
        }
        cx.stop_propagation();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if self.zoom_input.is_some() {
            match key {
                "enter" => self.apply_zoom(window, cx),
                "escape" => self.close_zoom(window, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.link_input.is_some() {
            match key {
                "enter" => self.submit_link(window, cx),
                "escape" => self.close_link(window, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.rename.is_some() {
            match key {
                "enter" => self.finish_rename(window, cx),
                "escape" => self.cancel_rename(window, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.elsewhere {
            return;
        }
        let command = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        if command {
            match key {
                "=" | "+" => self.zoom_step(true, cx),
                "-" | "_" => self.zoom_step(false, cx),
                "0" => self.zoom_at(self.center(), 1.0, true, cx),
                "b" => self.toggle_sidebar(window, cx),
                "n" => self.new_board(window, cx),
                "o" | "i" => self.choose_images(cx),
                // Browsers only reveal clipboard images inside their own paste
                // event, which fires when this keystroke is left alone.
                "v" if cfg!(target_family = "wasm") => return,
                "v" => self.paste(cx),
                "a" => {
                    self.selected = self.library.board().images.iter().map(|i| i.id).collect();
                    cx.notify();
                }
                "d" => self.duplicate(cx),
                "z" | "y" => {
                    let redo = event.keystroke.modifiers.shift || key == "y";
                    self.undo(redo, window, cx);
                }
                "s" => self.save(cx),
                "q" if cfg!(not(target_family = "wasm")) => {
                    if self.prepare_close(cx) {
                        cx.quit();
                    }
                }
                _ => return,
            }
        } else {
            match key {
                "space" => {
                    self.space = true;
                    cx.notify();
                }
                "h" => {
                    self.hand = true;
                    cx.notify();
                }
                "v" => {
                    self.hand = false;
                    cx.notify();
                }
                // Cmd+L belongs to the browser's address bar.
                "l" => self.toggle_link(window, cx),
                "f" | "1" | "!" => self.fit(false, cx),
                "2" | "@" => self.fit(true, cx),
                "0" | ")" => self.zoom_at(self.center(), 1.0, true, cx),
                "=" | "+" => self.zoom_step(true, cx),
                "-" | "_" => self.zoom_step(false, cx),
                "backspace" | "delete" => self.delete_selection(cx),
                "f2" => self.rename_board(self.library.active, RenamePlace::Sidebar, window, cx),
                "escape" => {
                    self.board_menu = None;
                    self.motion = None;
                    if let Some(before) = self.before_gesture.take() {
                        self.library = before;
                    }
                    self.gesture = None;
                    self.selected.clear();
                    self.help_open = false;
                    self.space = false;
                    cx.notify();
                }
                "?" | "/" => {
                    self.help_open = !self.help_open;
                    self.zoom_input = None;
                    self.link_input = None;
                    cx.notify();
                }
                _ => return,
            }
        }
        cx.stop_propagation();
    }
}

impl Render for Magpie {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport = [
            coord(window.viewport_size().width),
            coord(window.viewport_size().height),
        ];
        self.animate_frame(window, cx);
        let progress = self.sidebar_progress();
        let board = self.library.board();
        let camera = board.camera;
        let viewport = self.viewport;
        let panning = self.space || self.hand || matches!(self.gesture, Some(Gesture::Pan { .. }));
        let mut root = div()
            .id("magpie")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(theme::CANVAS))
            .text_color(rgb(TEXT))
            .font_family("Inter")
            .track_focus(&self.focus)
            .cursor(if self.gesture.is_some() {
                CursorStyle::ClosedHand
            } else if panning {
                CursorStyle::OpenHand
            } else {
                CursorStyle::Arrow
            })
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| {
                if event.keystroke.key == "space" {
                    this.space = false;
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_gesture(cx)),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _, _, cx| this.finish_gesture(cx)),
            )
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| this.finish_gesture(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_gesture(cx)),
            )
            .on_scroll(cx.listener(Self::scroll))
            .on_pinch(cx.listener(Self::pinch))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                let p = window.mouse_position();
                this.import_paths(paths.paths().to_vec(), [coord(p.x), coord(p.y)], cx);
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let spacing = grid_spacing(camera.zoom);
                        // Dots fade in as they spread apart, so density changes never pop.
                        let strength = ((spacing - 24.0) / 24.0).clamp(0.0, 1.0) as f32;
                        let color = Hsla::from(rgb(theme::DOT)).opacity(0.45 + 0.55 * strength);
                        let mut x = camera.x.rem_euclid(spacing);
                        while x < viewport[0] {
                            let mut y = camera.y.rem_euclid(spacing);
                            while y < viewport[1] {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(bounds.left() + pixels(x), bounds.top() + pixels(y)),
                                        size(pixels(1.5), pixels(1.5)),
                                    ),
                                    color,
                                ));
                                y += spacing;
                            }
                            x += spacing;
                        }
                    },
                )
                .absolute()
                .size_full(),
            );

        let scale_factor = window.scale_factor() as f64;
        let mut shown_originals = HashSet::new();
        for item in &board.images {
            let p = camera.screen([item.x, item.y]);
            let w = item.width * camera.zoom;
            let h = item.height * camera.zoom;
            if p[0] + w < -20.0
                || p[1] + h < -20.0
                || p[0] > viewport[0] + 20.0
                || p[1] > viewport[1] + 20.0
            {
                continue;
            }
            let selected = self.selected.contains(&item.id);
            let original = item
                .detail_above
                .filter(|&above| w * scale_factor > above as f64)
                .and_then(|_| self.store.original(item));
            if let Some(original) = &original {
                shown_originals.insert(original.clone());
            }
            if w.max(h) > 1_000_000.0 {
                let data = original
                    .as_ref()
                    .and_then(|original| {
                        self.originals
                            .update(cx, |cache, cx| cache.load(original, window, cx))
                    })
                    .and_then(Result::ok)
                    .or_else(|| self.store.render_image(&item.asset, window, cx));
                root = root.child(crate::canvas_image::magnified_image(
                    item, camera, viewport, data,
                ));
            } else {
                // Corners and shadows scale down with the image, so tiny
                // thumbnails at low zoom stay crisp rectangles.
                let radius = (w.min(h) * 0.012).clamp(0.0, 5.0) as f32;
                let lift = (w.min(h) / 40.0).clamp(0.0, 1.0) as f32;
                root = root.child(
                    div()
                        .absolute()
                        .left(pixels(p[0]))
                        .top(pixels(p[1]))
                        .w(pixels(w))
                        .h(pixels(h))
                        .rounded(px(radius))
                        .bg(rgb(theme::IMAGE_BACKDROP))
                        .shadow(vec![
                            // Short, dense shadows: wide soft ones band on dark canvases.
                            BoxShadow {
                                color: hsla(0., 0., 0., 0.34 * lift),
                                offset: point(px(0.), px(3. * lift)),
                                blur_radius: px(7. * lift),
                                spread_radius: px(-lift),
                                inset: false,
                            },
                            BoxShadow {
                                color: hsla(0., 0., 0., 0.3 * lift),
                                offset: point(px(0.), px(1.)),
                                blur_radius: px(1.5 * lift),
                                spread_radius: px(0.),
                                inset: false,
                            },
                        ])
                        .child(
                            img(self.store.source(&item.asset))
                                .size_full()
                                .rounded(px(radius))
                                .object_fit(ObjectFit::Contain),
                        )
                        // The preview stays underneath while the original loads.
                        .when_some(original, |frame, original| {
                            frame.child(
                                img(ImageSource::Resource(original))
                                    .image_cache(&self.originals)
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full()
                                    .rounded(px(radius))
                                    .object_fit(ObjectFit::Contain),
                            )
                        }),
                );
            }
            if selected {
                root = root.child(crate::canvas_image::selection_outline(p, [w, h], viewport));
                if self.selected.len() == 1
                    && p[0] + w >= -8.0
                    && p[0] + w <= viewport[0] + 8.0
                    && p[1] + h >= -8.0
                    && p[1] + h <= viewport[1] + 8.0
                {
                    root = root.child(
                        div()
                            .absolute()
                            .left(pixels(p[0] + w - 5.0))
                            .top(pixels(p[1] + h - 5.0))
                            .size(px(10.))
                            .rounded_full()
                            .bg(rgb(0xf6f6f2))
                            .border_2()
                            .border_color(rgb(ACCENT))
                            .shadow_sm()
                            .cursor(CursorStyle::ResizeUpLeftDownRight),
                    );
                }
            }
        }
        for gone in self.shown_originals.difference(&shown_originals) {
            self.originals
                .update(cx, |cache, cx| cache.remove(gone, window, cx));
        }
        self.shown_originals = shown_originals;
        if let Some(Gesture::Marquee { start, end }) = self.gesture {
            root = root.child(
                div()
                    .absolute()
                    .left(pixels(start[0].min(end[0])))
                    .top(pixels(start[1].min(end[1])))
                    .w(pixels((end[0] - start[0]).abs()))
                    .h(pixels((end[1] - start[1]).abs()))
                    .rounded(px(3.))
                    .bg(Hsla::from(rgb(ACCENT)).opacity(0.07))
                    .border_1()
                    .border_color(Hsla::from(rgb(ACCENT)).opacity(0.8)),
            );
        }
        if board.images.is_empty() {
            root = root.child(self.empty(progress, cx));
        }
        if cfg!(target_os = "macos") && progress < 1.0 {
            // A drag strip beside the traffic lights while the sidebar is away.
            root = root.child(
                Self::window_drag(div())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(pixels(INSET + TRAFFIC_LIGHT_SPACE))
                    .h(pixels(INSET * 2.0 + BAR_HEIGHT)),
            );
        }
        root = root
            .child(self.drop_overlay())
            .child(self.header(progress, cx))
            .child(self.toolbar(progress, cx))
            .child(self.help_button(cx));
        if progress > 0.0 {
            root = root.child(self.sidebar(progress, cx));
        }
        if self.help_open {
            root = root.child(self.help());
        }
        if let Some(input) = &self.zoom_input {
            root = root.child(self.zoom_menu(input.clone(), progress, cx));
        }
        if let Some(input) = &self.link_input {
            root = root.child(self.link_menu(input.clone(), progress, cx));
        }
        // Menus above the toolbar cover its place while they're open.
        if let Some(capture) = self
            .capture
            .as_ref()
            .filter(|_| self.zoom_input.is_none() && self.link_input.is_none())
        {
            root = root.child(self.capture_status(capture, progress, cx));
        }
        if let Some(toast) = &self.toast {
            root = root.child(self.toast_view(toast, progress, cx));
        }
        if self.elsewhere {
            root = root.child(self.elsewhere_overlay(cx));
        }
        root
    }
}
