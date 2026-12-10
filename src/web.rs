//! Browser integration. GPUI's web platform draws the canvas and routes input;
//! this module supplies what a mood board also needs in a tab: IndexedDB
//! persistence, image files from drops, pastes and the file picker, and a guard
//! against two tabs overwriting the same library.
use futures::channel::mpsc;
use gpui::{Image, ImageFormat};
use js_sys::{Array, Uint8Array};
use magpie::{
    import::{self, MAX_IMAGE_BYTES},
    model::{ImageItem, Library},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{IdbDatabase, IdbRequest, IdbTransactionMode};

const DB_NAME: &str = "magpie";
const FILES: &str = "files";
const LIBRARY_KEY: &str = "boards.json";
const OWNER_KEY: &str = "magpie.owner";
const HEARTBEAT_MS: i32 = 1500;
const OWNER_TIMEOUT_MS: f64 = 4500.0;

/// How a set of browser files reached the page.
#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    Drop([f64; 2]),
    Paste,
    Picker,
}

pub enum WebEvent {
    Files {
        files: Vec<(String, Result<Vec<u8>, String>)>,
        origin: Origin,
    },
    DragHover(bool),
    SaveFailed(String),
    /// Another tab took over this library. This tab stops writing.
    Replaced,
}

/// A DOM event listener that has to live as long as the page.
type Listener = Closure<dyn FnMut(web_sys::Event)>;

thread_local! {
    static DATABASE: RefCell<Option<IdbDatabase>> = const { RefCell::new(None) };
    static EVENTS: RefCell<Option<mpsc::UnboundedSender<WebEvent>>> = const { RefCell::new(None) };
    static DRAG_HOVER: Cell<bool> = const { Cell::new(false) };
    static TAB_ID: String = uuid::Uuid::new_v4().to_string();
    static KEEP_ALIVE: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
}

fn send(event: WebEvent) {
    EVENTS.with(|events| {
        if let Some(events) = events.borrow().as_ref() {
            let _ = events.unbounded_send(event);
        }
    });
}

/// Connects DOM listeners to a receiver owned by the app view.
pub fn events() -> mpsc::UnboundedReceiver<WebEvent> {
    let (sender, receiver) = mpsc::unbounded();
    EVENTS.with(|events| *events.borrow_mut() = Some(sender));
    receiver
}

fn browser() -> web_sys::Window {
    web_sys::window().expect("Magpie's web build runs in a browser window")
}

fn js_error(value: JsValue) -> anyhow::Error {
    let message = value
        .dyn_ref::<js_sys::Error>()
        .map(|error| String::from(error.message()))
        .or_else(|| {
            value
                .dyn_ref::<web_sys::DomException>()
                .map(|error| error.message())
        })
        .or_else(|| value.as_string())
        .unwrap_or_else(|| format!("{value:?}"));
    anyhow::anyhow!(message)
}

pub fn is_mac() -> bool {
    let navigator = browser().navigator();
    let platform = navigator.platform().unwrap_or_default();
    let agent = navigator.user_agent().unwrap_or_default();
    platform.starts_with("Mac")
        || platform.starts_with("iP")
        || agent.contains("Mac OS X")
        || agent.contains("iPhone")
        || agent.contains("iPad")
}

/// Waits for an IndexedDB request to settle. Both handlers are dropped
/// afterwards, so neither they nor the request's result outlive the call.
async fn settle(request: &IdbRequest) -> anyhow::Result<JsValue> {
    let (sender, receiver) = futures::channel::oneshot::channel();
    let sender = Rc::new(Cell::new(Some(sender)));
    let handler = |succeeded: bool| {
        let sender = sender.clone();
        Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            if let Some(sender) = sender.take() {
                let _ = sender.send(succeeded);
            }
        })
    };
    let (success, failure) = (handler(true), handler(false));
    request.set_onsuccess(Some(success.as_ref().unchecked_ref()));
    request.set_onerror(Some(failure.as_ref().unchecked_ref()));
    let succeeded = receiver.await.unwrap_or(false);
    request.set_onsuccess(None);
    request.set_onerror(None);
    if succeeded {
        request.result().map_err(js_error)
    } else {
        Err(match request.error() {
            Ok(Some(error)) => js_error(error.into()),
            _ => anyhow::anyhow!("IndexedDB request failed"),
        })
    }
}

async fn open_database() -> anyhow::Result<IdbDatabase> {
    let factory = browser()
        .indexed_db()
        .map_err(js_error)?
        .ok_or_else(|| anyhow::anyhow!("This browser has no IndexedDB"))?;
    let request = factory.open_with_u32(DB_NAME, 1).map_err(js_error)?;
    let upgrade = Closure::once_into_js(move |event: web_sys::Event| {
        let Some(target) = event.target() else {
            return;
        };
        if let Ok(result) = target
            .unchecked_into::<web_sys::IdbOpenDbRequest>()
            .result()
        {
            let _ = result
                .unchecked_into::<IdbDatabase>()
                .create_object_store(FILES);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    Ok(settle(&request).await?.unchecked_into())
}

/// Reads one stored value in its own transaction; `undefined` when absent.
async fn get(database: &IdbDatabase, key: &str) -> anyhow::Result<JsValue> {
    let store = database
        .transaction_with_str(FILES)
        .and_then(|transaction| transaction.object_store(FILES))
        .map_err(js_error)?;
    settle(&store.get(&JsValue::from_str(key)).map_err(js_error)?).await
}

/// The saved library's JSON, if there is one.
async fn read_library(database: &IdbDatabase) -> anyhow::Result<Option<String>> {
    let value = get(database, LIBRARY_KEY).await?;
    if value.is_undefined() {
        return Ok(None);
    }
    // Anything else under this key isn't ours to overwrite.
    value
        .as_string()
        .map(Some)
        .ok_or_else(|| anyhow::anyhow!("Saved boards are in an unknown format"))
}

/// Loads the previews `library` shows. Originals are never read back, so a
/// large collection doesn't have to fit in memory.
async fn read_previews(database: &IdbDatabase, library: &Library) -> HashMap<String, Arc<Image>> {
    let mut previews = HashMap::new();
    for item in library.boards.iter().flat_map(|board| &board.images) {
        if previews.contains_key(&item.asset) {
            continue;
        }
        if let Ok(value) = get(database, &item.asset).await
            && value.is_instance_of::<Uint8Array>()
        {
            let bytes = value.unchecked_into::<Uint8Array>().to_vec();
            previews.insert(
                item.asset.clone(),
                Arc::new(Image::from_bytes(ImageFormat::Png, bytes)),
            );
        }
    }
    previews
}

fn put(key: String, value: JsValue) {
    let Some(database) = DATABASE.with(|database| database.borrow().clone()) else {
        return;
    };
    // Queue the write before returning rather than in the spawned task, so a
    // save made while the page unloads is already with the browser.
    let request = database
        .transaction_with_str_and_mode(FILES, IdbTransactionMode::Readwrite)
        .and_then(|transaction| transaction.object_store(FILES))
        .and_then(|store| store.put_with_key(&value, &JsValue::from_str(&key)))
        .map_err(js_error);
    spawn_local(async move {
        let result = match request {
            Ok(request) => settle(&request).await.map(drop),
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            let message = error.to_string();
            web_sys::console::error_1(&format!("Couldn't save {key}: {message}").into());
            send(WebEvent::SaveFailed(
                if message.contains("quota") || message.contains("Quota") {
                    "Browser storage is full. Remove some images or free up space.".into()
                } else {
                    format!("Couldn't save in this browser: {message}")
                },
            ));
        }
    });
}

#[derive(Clone)]
pub struct WebStore {
    previews: Arc<Mutex<HashMap<String, Arc<Image>>>>,
    writable: Arc<AtomicBool>,
}

/// What the browser had saved, and anything the person should know about it.
pub struct Opened {
    pub store: WebStore,
    pub library: Library,
    pub notice: Option<String>,
    pub elsewhere: bool,
}

pub async fn open() -> Opened {
    let elsewhere = !claim_tab(false);
    let mut store = WebStore {
        previews: Arc::default(),
        writable: Arc::new(AtomicBool::new(!elsewhere)),
    };
    let database = match open_database().await {
        Ok(database) => database,
        Err(error) => {
            store.writable.store(false, Ordering::SeqCst);
            return Opened {
                store,
                library: Library::default(),
                notice: Some(format!(
                    "This browser can't store boards ({error}). Changes will be lost when you close the tab."
                )),
                elsewhere,
            };
        }
    };
    request_persistence();
    let (library, notice) = match read_library(&database).await {
        Ok(json) => match json.map(|json| Library::from_json(json.as_bytes())) {
            None => (Library::default(), None),
            Some(Ok(library)) => (library, None),
            Some(Err(error)) => {
                // Never overwrite a library this version can't read.
                store.writable.store(false, Ordering::SeqCst);
                (
                    Library::default(),
                    Some(format!("{error}. Changes in this tab won't be saved.")),
                )
            }
        },
        Err(error) => {
            store.writable.store(false, Ordering::SeqCst);
            (
                Library::default(),
                Some(format!(
                    "Couldn't read saved boards ({error}). Changes won't be saved."
                )),
            )
        }
    };
    store.previews = Arc::new(Mutex::new(read_previews(&database, &library).await));
    DATABASE.with(|slot| *slot.borrow_mut() = Some(database));
    start_heartbeat(store.writable.clone());
    Opened {
        store,
        library,
        notice,
        elsewhere,
    }
}

impl WebStore {
    /// Whether this tab may write. Reads the shared owner record each time, so
    /// a tab that was just replaced stops before its next heartbeat would.
    fn owns_library(&self) -> bool {
        if !self.writable.load(Ordering::SeqCst) {
            return false;
        }
        if replaced() {
            self.writable.store(false, Ordering::SeqCst);
            send(WebEvent::Replaced);
            return false;
        }
        true
    }

    pub fn save(&self, library: &Library) -> anyhow::Result<()> {
        let json = String::from_utf8(library.to_json()?)?;
        if self.owns_library() {
            put(LIBRARY_KEY.into(), JsValue::from_str(&json));
        }
        Ok(())
    }

    pub fn import_bytes(&self, bytes: &[u8], name: &str) -> anyhow::Result<ImageItem> {
        let prepared = import::prepare(bytes, name)?;
        let item = prepared.item;
        if self.owns_library() {
            put(item.original.clone(), Uint8Array::from(bytes).into());
            put(
                item.asset.clone(),
                Uint8Array::from(prepared.preview_png.as_slice()).into(),
            );
        }
        self.previews.lock().unwrap().insert(
            item.asset.clone(),
            Arc::new(Image::from_bytes(ImageFormat::Png, prepared.preview_png)),
        );
        Ok(item)
    }

    pub fn preview(&self, asset: &str) -> Option<Arc<Image>> {
        self.previews.lock().unwrap().get(asset).cloned()
    }
}

fn request_persistence() {
    let Ok(persist) = browser().navigator().storage().persist() else {
        return;
    };
    spawn_local(async move {
        let _ = JsFuture::from(persist).await;
    });
}

fn now() -> f64 {
    js_sys::Date::now()
}

fn owner() -> Option<(String, f64)> {
    let value = browser()
        .local_storage()
        .ok()??
        .get_item(OWNER_KEY)
        .ok()??;
    let (id, time) = value.split_once(' ')?;
    Some((id.to_owned(), time.parse().ok()?))
}

/// Whether another tab holds the library and is still alive.
fn replaced() -> bool {
    let me = TAB_ID.with(Clone::clone);
    owner().is_some_and(|(id, time)| id != me && now() - time < OWNER_TIMEOUT_MS)
}

/// Claims the library for this tab unless another tab is active, or `force`.
pub fn claim_tab(force: bool) -> bool {
    if replaced() && !force {
        return false;
    }
    let me = TAB_ID.with(Clone::clone);
    if let Ok(Some(storage)) = browser().local_storage() {
        let _ = storage.set_item(OWNER_KEY, &format!("{me} {}", now()));
    }
    true
}

fn start_heartbeat(writable: Arc<AtomicBool>) {
    let tick = Closure::<dyn FnMut()>::new(move || {
        if !writable.load(Ordering::SeqCst) {
            return;
        }
        if replaced() {
            writable.store(false, Ordering::SeqCst);
            send(WebEvent::Replaced);
        } else {
            claim_tab(true);
        }
    });
    let _ = browser().set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        HEARTBEAT_MS,
    );
    tick.forget();

    // Hand ownership back when the page goes away, so reloading this tab
    // doesn't find its own previous heartbeat and think another tab has it.
    let me = TAB_ID.with(Clone::clone);
    let release = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
        if owner().is_some_and(|(id, _)| id == me)
            && let Ok(Some(storage)) = browser().local_storage()
        {
            let _ = storage.remove_item(OWNER_KEY);
        }
    });
    let _ =
        browser().add_event_listener_with_callback("pagehide", release.as_ref().unchecked_ref());
    release.forget();
}

/// Calls `flush` when the tab is hidden or the page goes away, so a change
/// still waiting on the save debounce is written before the tab can close.
pub fn on_page_hide(flush: impl FnMut() + 'static) {
    let flush = Rc::new(RefCell::new(flush));
    let on_hide = flush.clone();
    listen(browser().as_ref(), "pagehide", move |_| {
        (on_hide.borrow_mut())()
    });
    listen(browser().as_ref(), "visibilitychange", move |_| {
        let hidden = browser().document().is_some_and(|document| {
            document.visibility_state() == web_sys::VisibilityState::Hidden
        });
        if hidden {
            (flush.borrow_mut())();
        }
    });
}

/// Takes the library over from another tab and reloads its latest saved state.
pub fn use_here() {
    claim_tab(true);
    let _ = browser().location().reload();
}

fn read_files(files: Vec<web_sys::File>, origin: Origin) {
    if files.is_empty() {
        return;
    }
    spawn_local(async move {
        let mut results = Vec::new();
        for file in files {
            let name = file.name();
            if file.size() > MAX_IMAGE_BYTES as f64 {
                results.push((name, Err("Images must be smaller than 100 MB".into())));
                continue;
            }
            let bytes = JsFuture::from(file.array_buffer())
                .await
                .map(|buffer| Uint8Array::new(&buffer).to_vec())
                .map_err(|error| js_error(error).to_string());
            results.push((name, bytes));
        }
        send(WebEvent::Files {
            files: results,
            origin,
        });
    });
}

fn file_list(files: Option<web_sys::FileList>) -> Vec<web_sys::File> {
    files
        .map(|files| {
            (0..files.length())
                .filter_map(|index| files.get(index))
                .collect()
        })
        .unwrap_or_default()
}

/// Opens the download page that ships next to the browser build in a new tab.
pub fn open_download_page() {
    // Relative to the app's URL, so it works under any path prefix.
    let _ = browser().open_with_url_and_target_and_features("download/", "_blank", "noopener");
}

/// Opens the browser's file chooser. Call from a click or key handler, which
/// browsers require for user activation.
pub fn choose_files() {
    let Some(document) = browser().document() else {
        return;
    };
    let Ok(input) = document
        .create_element("input")
        .map(|element| element.unchecked_into::<web_sys::HtmlInputElement>())
    else {
        return;
    };
    input.set_type("file");
    input.set_multiple(true);
    input.set_accept("image/png,image/jpeg,image/webp,image/gif,image/bmp,image/tiff,.png,.jpg,.jpeg,.webp,.gif,.bmp,.tif,.tiff");
    let chosen = input.clone();
    let change = Closure::once_into_js(move |_: web_sys::Event| {
        read_files(file_list(chosen.files()), Origin::Picker);
    });
    input.set_onchange(Some(change.unchecked_ref()));
    input.click();
}

fn carries_files(event: &web_sys::DragEvent) -> bool {
    event.data_transfer().is_some_and(|transfer| {
        Array::from(&transfer.types())
            .iter()
            .any(|kind| kind.as_string().as_deref() == Some("Files"))
    })
}

fn set_drag_hover(hover: bool) {
    if DRAG_HOVER.with(|state| state.replace(hover)) != hover {
        send(WebEvent::DragHover(hover));
    }
}

fn canvas_position(event: &web_sys::MouseEvent) -> [f64; 2] {
    let origin = browser()
        .document()
        .and_then(|document| document.query_selector("canvas").ok().flatten())
        .map(|canvas| canvas.get_bounding_client_rect())
        .map_or([0.0, 0.0], |rect| [rect.left(), rect.top()]);
    [
        event.client_x() as f64 - origin[0],
        event.client_y() as f64 - origin[1],
    ]
}

fn listen(
    target: &web_sys::EventTarget,
    name: &str,
    handler: impl FnMut(web_sys::Event) + 'static,
) {
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(handler);
    let _ = target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    KEEP_ALIVE.with(|listeners| listeners.borrow_mut().push(closure));
}

/// Brings dropped and pasted image files into the app. GPUI's web platform
/// swallows file drops, since browsers never expose file paths.
pub fn install_listeners() {
    let Some(document) = browser().document() else {
        return;
    };
    let target: &web_sys::EventTarget = document.as_ref();
    for name in ["dragenter", "dragover"] {
        listen(target, name, |event| {
            let event: &web_sys::DragEvent = event.unchecked_ref();
            if carries_files(event) {
                event.prevent_default();
                if let Some(transfer) = event.data_transfer() {
                    transfer.set_drop_effect("copy");
                }
                set_drag_hover(true);
            }
        });
    }
    listen(target, "dragleave", |event| {
        let event: &web_sys::DragEvent = event.unchecked_ref();
        // `relatedTarget` is null when the pointer leaves the page entirely.
        if event.related_target().is_none() {
            set_drag_hover(false);
        }
    });
    listen(target, "drop", |event| {
        let event: &web_sys::DragEvent = event.unchecked_ref();
        set_drag_hover(false);
        if !carries_files(event) {
            return;
        }
        event.prevent_default();
        let files = file_list(event.data_transfer().and_then(|transfer| transfer.files()));
        read_files(files, Origin::Drop(canvas_position(event)));
    });
    listen(target, "paste", |event| {
        let event: &web_sys::ClipboardEvent = event.unchecked_ref();
        let files = file_list(event.clipboard_data().and_then(|data| data.files()))
            .into_iter()
            .filter(|file| file.type_().starts_with("image/"))
            .collect::<Vec<_>>();
        if !files.is_empty() {
            event.prevent_default();
            read_files(files, Origin::Paste);
        }
    });
}

/// Removes the HTML loading screen once GPUI has taken over the page.
pub fn remove_boot_screen() {
    if let Some(boot) = browser()
        .document()
        .and_then(|document| document.get_element_by_id("boot"))
    {
        boot.remove();
    }
}

pub fn report_startup_failure(message: &str) {
    web_sys::console::error_1(&message.into());
    if let Some(boot) = browser()
        .document()
        .and_then(|document| document.get_element_by_id("boot-status"))
    {
        boot.set_text_content(Some(message));
    }
}
