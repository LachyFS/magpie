//! Captures pages with a Chromium-based browser that's already installed:
//! Chrome, Edge, Brave, or Chromium. Each capture starts the browser headless
//! with a throwaway profile, so it never sees the person's own cookies or
//! history, and talks to it over the DevTools protocol on a local WebSocket.
use super::{
    MAX_CAPTURE_HEIGHT, MAX_PAGE_HEIGHT, PAGE_WIDTH, PIXEL_RATIO, Page, VIEWPORT_HEIGHT, site,
};
use anyhow::{Context, Result, anyhow, bail};
use image::{
    ExtendedColorType, ImageEncoder, ImageFormat, RgbaImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
    imageops,
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, ErrorKind},
    net::{TcpStream, ToSocketAddrs},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket, protocol::WebSocketConfig};

/// The longest a whole capture may take, browser start-up included.
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(60);
const START_TIMEOUT: Duration = Duration::from_secs(20);
/// Some pages never finish loading (analytics, long polling); capture them anyway.
const LOAD_TIMEOUT: Duration = Duration::from_secs(20);

const NO_BROWSER: &str = "Capturing websites needs Chrome, Edge, Brave, or Chromium installed";
const CANCELLED: &str = "Capture cancelled";

/// Pages are captured in slices this tall, in CSS pixels. Chrome draws a
/// screenshot all at once, and a long, busy page can exhaust its drawing memory,
/// leaving parts of the capture blank.
const SLICE_HEIGHT: f64 = 1024.0;

/// Runs in the page once it has loaded. It first draws sections Chrome skips
/// while they're off screen. Scrolling through the page once wakes lazy images
/// and scroll-triggered content, letting each step's animations play out; then
/// it returns to the top, waits briefly for images and fonts, and pauses videos
/// and animations so the slices of the capture line up.
/// Animations are left to finish on their own: jumping them to the end can
/// drop images a site swaps in when they're done.
const SETTLE: &str = r#"(async () => {
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const deadline = performance.now() + 15000;
  const playing = (animation) =>
    animation.playState === "running" &&
    Number.isFinite(animation.effect?.getComputedTiming().endTime);
  const still = async (limit) => {
    const until = Math.min(performance.now() + limit, deadline);
    while (performance.now() < until && document.getAnimations().some(playing)) await wait(100);
  };
  // Draws `content-visibility: auto` sections, which Chrome skips off screen.
  // Keeps the layout, style, and paint containment `auto` implies, so nothing
  // in them moves.
  const reveal = () => {
    for (const element of document.querySelectorAll("*")) {
      const style = getComputedStyle(element);
      if (style.contentVisibility !== "auto") continue;
      if (style.contain !== "strict" && style.contain !== "content") {
        const contain = new Set(style.contain === "none" ? [] : style.contain.split(" "));
        for (const kind of ["layout", "style", "paint"]) contain.add(kind);
        element.style.setProperty("contain", [...contain].join(" "), "important");
      }
      element.style.setProperty("content-visibility", "visible", "important");
    }
  };
  reveal();
  const end = Math.min(document.documentElement.scrollHeight, MAX_HEIGHT);
  for (let y = 0; y < end; y += Math.max(innerHeight * 0.75, 200)) {
    scrollTo({ top: y, behavior: "instant" });
    await wait(150);
    await still(1500);
  }
  scrollTo({ top: 0, behavior: "instant" });
  // Again, for sections the page added while scrolling.
  reveal();
  const loading = [...document.images]
    .filter((image) => !image.complete)
    .map((image) => new Promise((resolve) => {
      image.addEventListener("load", resolve, { once: true });
      image.addEventListener("error", resolve, { once: true });
    }));
  await Promise.race([Promise.all([document.fonts && document.fonts.ready, ...loading]), wait(5000)]);
  await wait(150);
  await still(3000);
  await wait(300);
  for (const video of document.querySelectorAll("video")) video.pause();
  for (const animation of document.getAnimations()) animation.pause();
  for (const svg of document.querySelectorAll("svg")) svg.pauseAnimations();
  return document.title;
})()"#;

/// Stops a capture from another thread. Killing the browser also ends
/// whatever the capture was waiting for.
#[derive(Clone, Default)]
pub struct Cancel(Arc<CancelState>);

#[derive(Default)]
struct CancelState {
    cancelled: AtomicBool,
    browser: Mutex<Option<Child>>,
}

impl Cancel {
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        if let Some(browser) = self.0.browser.lock().unwrap().as_mut() {
            let _ = browser.kill();
        }
    }

    fn cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// Whether the browser has quit on its own.
    fn browser_exited(&self) -> bool {
        self.0
            .browser
            .lock()
            .unwrap()
            .as_mut()
            .is_none_or(|browser| !matches!(browser.try_wait(), Ok(None)))
    }
}

/// Owns the headless browser for one capture and ends it when dropped.
struct Running(Cancel);

impl Running {
    fn start(mut command: Command, cancel: &Cancel) -> Result<(Self, std::process::ChildStderr)> {
        let mut child = command
            .spawn()
            .context("Couldn't start the browser for capturing")?;
        let stderr = child.stderr.take().context("The browser has no output")?;
        *cancel.0.browser.lock().unwrap() = Some(child);
        let running = Self(cancel.clone());
        // A cancel that arrived before the browser existed had nothing to kill.
        if cancel.cancelled() {
            bail!(CANCELLED);
        }
        Ok((running, stderr))
    }

    /// Gives the browser a moment to shut down cleanly, so its profile can be removed.
    fn wait_for_exit(&self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while !self.0.browser_exited() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(mut browser) = self.0.0.browser.lock().unwrap().take() {
            let _ = browser.kill();
            let _ = browser.wait();
        }
    }
}

/// The first installed browser that can capture pages. `MAGPIE_BROWSER`
/// names a specific Chromium-based executable.
pub fn find_browser() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("MAGPIE_BROWSER").filter(|path| !path.is_empty()) {
        return Some(path.into());
    }
    candidates().into_iter().find(|path| path.is_file())
}

#[cfg(target_os = "macos")]
fn candidates() -> Vec<PathBuf> {
    const APPS: [&str; 5] = [
        "Google Chrome",
        "Microsoft Edge",
        "Brave Browser",
        "Chromium",
        "Google Chrome Canary",
    ];
    let mut roots = vec![PathBuf::from("/Applications")];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    APPS.iter()
        .flat_map(|app| {
            roots.iter().map(move |root| {
                root.join(format!("{app}.app"))
                    .join("Contents/MacOS")
                    .join(app)
            })
        })
        .collect()
}

#[cfg(windows)]
fn candidates() -> Vec<PathBuf> {
    const PATHS: [&str; 4] = [
        r"Google\Chrome\Application\chrome.exe",
        r"Microsoft\Edge\Application\msedge.exe",
        r"BraveSoftware\Brave-Browser\Application\brave.exe",
        r"Chromium\Application\chrome.exe",
    ];
    let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    PATHS
        .iter()
        .flat_map(|path| roots.iter().map(move |root| root.join(path)))
        .collect()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn candidates() -> Vec<PathBuf> {
    const NAMES: [&str; 7] = [
        "google-chrome-stable",
        "google-chrome",
        "chromium",
        "chromium-browser",
        "microsoft-edge-stable",
        "microsoft-edge",
        "brave-browser",
    ];
    let mut directories: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    directories.push("/snap/bin".into());
    NAMES
        .iter()
        .flat_map(|name| {
            directories
                .iter()
                .map(move |directory| directory.join(name))
        })
        .collect()
}

/// Opens `link` in a headless browser and captures the whole page as a PNG.
/// Blocks until the capture finishes, fails, or is cancelled.
pub fn capture(link: &str, cancel: &Cancel) -> Result<Page> {
    let deadline = Instant::now() + CAPTURE_TIMEOUT;
    let executable = find_browser().context(NO_BROWSER)?;
    // Declared before the browser, so it's removed only after the browser exits.
    let profile = tempfile::Builder::new()
        .prefix("magpie-capture-")
        .tempdir()?;
    let mut command = Command::new(&executable);
    command
        .args([
            "--headless=new",
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-default-apps",
            "--disable-sync",
            "--hide-scrollbars",
            "--mute-audio",
            "--force-color-profile=srgb",
            // A fresh profile would otherwise ask for the macOS keychain.
            "--use-mock-keychain",
            "--password-store=basic",
        ])
        .arg(format!("--user-data-dir={}", profile.path().display()))
        .arg(format!("--window-size={PAGE_WIDTH},{VIEWPORT_HEIGHT}"))
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let (running, stderr) = Running::start(command, cancel)?;
    let endpoint = devtools_endpoint(stderr, cancel)?;
    let mut devtools = DevTools::connect(&endpoint, cancel.clone(), deadline)?;
    let page = devtools.capture(link)?;
    // Closing cleanly lets the browser release its profile.
    devtools.session = None;
    let _ = devtools.send("Browser.close", json!({}));
    running.wait_for_exit(Duration::from_secs(3));
    drop(running);
    drop(profile);
    Ok(page)
}

/// Reads the DevTools address the browser prints at start-up. The rest of its
/// output is drained, so the browser never blocks on a full pipe.
fn devtools_endpoint(stderr: std::process::ChildStderr, cancel: &Cancel) -> Result<String> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(endpoint) = line.strip_prefix("DevTools listening on ") {
                let _ = sender.send(endpoint.trim().to_owned());
            }
        }
    });
    let started = Instant::now();
    loop {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(endpoint) => return Ok(endpoint),
            Err(mpsc::RecvTimeoutError::Timeout) if started.elapsed() < START_TIMEOUT => {
                if cancel.cancelled() {
                    bail!(CANCELLED);
                }
            }
            _ if cancel.cancelled() => bail!(CANCELLED),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                bail!("The browser quit before the capture could start")
            }
            Err(mpsc::RecvTimeoutError::Timeout) => bail!("The browser didn't start in time"),
        }
    }
}

/// A DevTools protocol connection to the browser, and optionally to one page in it.
struct DevTools {
    socket: WebSocket<TcpStream>,
    next_id: u64,
    session: Option<String>,
    /// Events that arrived while waiting for a reply.
    events: VecDeque<Value>,
    cancel: Cancel,
    deadline: Instant,
}

impl DevTools {
    fn connect(endpoint: &str, cancel: Cancel, deadline: Instant) -> Result<Self> {
        let url = url::Url::parse(endpoint).context("The browser gave an invalid address")?;
        let address = (
            url.host_str().context("The browser gave no address")?,
            url.port().context("The browser gave no port")?,
        )
            .to_socket_addrs()?
            .next()
            .context("The browser gave no address")?;
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(5))?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_nodelay(true)?;
        // Screenshots arrive as one base64 message, far over the default limits.
        let config = WebSocketConfig::default()
            .max_message_size(Some(512 << 20))
            .max_frame_size(Some(512 << 20));
        let (socket, _) = tungstenite::client::client_with_config(endpoint, stream, Some(config))
            .map_err(|error| anyhow!("Couldn't connect to the browser: {error}"))?;
        // Short reads, so waits notice a cancel or the deadline promptly.
        socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(100)))?;
        Ok(Self {
            socket,
            next_id: 0,
            session: None,
            events: VecDeque::new(),
            cancel,
            deadline,
        })
    }

    fn capture(&mut self, link: &str) -> Result<Page> {
        // Sites often turn away browsers that call themselves headless.
        let agent = self.send("Browser.getVersion", json!({}))?["userAgent"]
            .as_str()
            .unwrap_or_default()
            .replace("HeadlessChrome", "Chrome");
        let target = self.send("Target.createTarget", json!({ "url": "about:blank" }))?;
        let target = target["targetId"]
            .as_str()
            .context("The browser opened no page")?;
        let attached = self.send(
            "Target.attachToTarget",
            json!({ "targetId": target, "flatten": true }),
        )?;
        self.session = Some(
            attached["sessionId"]
                .as_str()
                .context("The browser opened no page")?
                .to_owned(),
        );
        self.send("Page.enable", json!({}))?;
        if !agent.is_empty() {
            self.send(
                "Emulation.setUserAgentOverride",
                json!({ "userAgent": agent }),
            )?;
        }
        self.send(
            "Emulation.setDeviceMetricsOverride",
            json!({
                "width": PAGE_WIDTH,
                "height": VIEWPORT_HEIGHT,
                "deviceScaleFactor": PIXEL_RATIO,
                "mobile": false,
            }),
        )?;
        // Many sites then show content in its final place instead of animating
        // it in, which a capture would catch half-drawn.
        self.send(
            "Emulation.setEmulatedMedia",
            json!({ "features": [{ "name": "prefers-reduced-motion", "value": "reduce" }] }),
        )?;
        self.events.clear();
        let navigation = self.send("Page.navigate", json!({ "url": link }))?;
        if let Some(error) = navigation["errorText"].as_str().filter(|e| !e.is_empty()) {
            bail!(navigation_error(error, &site(link)));
        }
        self.wait_for_event("Page.loadEventFired", LOAD_TIMEOUT)?;
        let settle = SETTLE.replace("MAX_HEIGHT", &MAX_PAGE_HEIGHT.to_string());
        let title = self
            .evaluate(&settle)?
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let metrics = self.send("Page.getLayoutMetrics", json!({}))?;
        let content = metrics
            .get("cssContentSize")
            .or_else(|| metrics.get("contentSize"))
            .unwrap_or(&Value::Null);
        let height = content["height"]
            .as_f64()
            .unwrap_or(VIEWPORT_HEIGHT as f64)
            .ceil()
            .clamp(1.0, MAX_PAGE_HEIGHT as f64);
        // Pixels per CSS pixel. Long pages get fewer, to fit the tallest image.
        // Counted in 1024ths, so every slice is a whole number of pixels tall.
        let ratio = ((MAX_CAPTURE_HEIGHT as f64 / height).min(PIXEL_RATIO as f64) * 1024.0).floor()
            / 1024.0;
        let mut page: Option<RgbaImage> = None;
        let mut filled = 0;
        let mut top = 0.0;
        while top < height {
            let slice = self.capture_slice(top, SLICE_HEIGHT.min(height - top), ratio)?;
            let page = page.get_or_insert_with(|| {
                RgbaImage::new(slice.width(), (height * ratio).ceil() as u32)
            });
            imageops::replace(page, &slice, 0, filled.into());
            filled += slice.height();
            top += SLICE_HEIGHT;
        }
        let page = page.context("The browser returned no image")?;
        let filled_bytes = page.width() as usize * filled as usize * 4;
        let mut image = Vec::new();
        PngEncoder::new_with_quality(&mut image, CompressionType::Fast, FilterType::Adaptive)
            .write_image(
                &page.as_raw()[..filled_bytes],
                page.width(),
                filled,
                ExtendedColorType::Rgba8,
            )?;
        Ok(Page { image, title })
    }

    /// Draws `height` CSS pixels of the page from `top`, at `ratio` pixels each.
    fn capture_slice(&mut self, top: f64, height: f64, ratio: f64) -> Result<RgbaImage> {
        let shot = self.send(
            "Page.captureScreenshot",
            json!({
                "format": "png",
                "captureBeyondViewport": true,
                "clip": {
                    "x": 0,
                    "y": top,
                    "width": PAGE_WIDTH,
                    "height": height,
                    "scale": ratio / PIXEL_RATIO as f64,
                },
            }),
        )?;
        let data = shot["data"]
            .as_str()
            .context("The browser returned no image")?;
        let bytes = data_encoding::BASE64
            .decode(data.as_bytes())
            .context("The browser returned an unreadable image")?;
        Ok(
            image::load_from_memory_with_format(&bytes, ImageFormat::Png)
                .context("The browser returned an unreadable image")?
                .into_rgba8(),
        )
    }

    fn evaluate(&mut self, expression: &str) -> Result<Value> {
        let result = self.send(
            "Runtime.evaluate",
            json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
        )?;
        if let Some(exception) = result.get("exceptionDetails") {
            log::warn!("Page script failed during capture: {exception}");
            return Ok(Value::Null);
        }
        Ok(result["result"]["value"].clone())
    }

    /// Sends a command and waits for its reply.
    fn send(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = &self.session {
            message["sessionId"] = session.clone().into();
        }
        self.socket
            .send(Message::text(message.to_string()))
            .map_err(|error| self.lost(error))?;
        loop {
            let Some(message) = self.receive(self.deadline)? else {
                bail!("The page took too long to capture");
            };
            if message["id"].as_u64() == Some(id) {
                if let Some(error) = message.get("error") {
                    bail!(
                        "The browser couldn't capture the page ({method}: {})",
                        error["message"].as_str().unwrap_or("unknown error")
                    );
                }
                return Ok(message.get("result").cloned().unwrap_or(Value::Null));
            }
            if message.get("method").is_some() {
                if self.events.len() >= 256 {
                    self.events.pop_front();
                }
                self.events.push_back(message);
            }
        }
    }

    /// Waits up to `timeout` for an event. `Ok(false)` if it didn't come.
    fn wait_for_event(&mut self, method: &str, timeout: Duration) -> Result<bool> {
        if let Some(index) = self
            .events
            .iter()
            .position(|event| event["method"] == method)
        {
            self.events.remove(index);
            return Ok(true);
        }
        let until = (Instant::now() + timeout).min(self.deadline);
        while let Some(message) = self.receive(until)? {
            if message["method"] == method {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The next protocol message, or `None` once `until` passes.
    fn receive(&mut self, until: Instant) -> Result<Option<Value>> {
        loop {
            if self.cancel.cancelled() {
                bail!(CANCELLED);
            }
            if Instant::now() >= until {
                return Ok(None);
            }
            match self.socket.read() {
                Ok(Message::Text(text)) => {
                    return Ok(Some(serde_json::from_str(text.as_str())?));
                }
                Ok(Message::Close(_)) => return Err(self.lost("closed")),
                Ok(_) => {}
                Err(tungstenite::Error::Io(error))
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(error) => return Err(self.lost(error)),
            }
        }
    }

    /// The error for a connection that ended. A cancel kills the browser, so
    /// it's reported as one.
    fn lost(&self, error: impl std::fmt::Display) -> anyhow::Error {
        if self.cancel.cancelled() {
            anyhow!(CANCELLED)
        } else {
            anyhow!("The browser stopped during the capture ({error})")
        }
    }
}

/// A navigation failure, worded for people. `error` is Chromium's net error.
fn navigation_error(error: &str, site: &str) -> String {
    match error {
        "net::ERR_NAME_NOT_RESOLVED" | "net::ERR_NAME_RESOLUTION_FAILED" => {
            format!("Couldn't find {site}. Check the address.")
        }
        "net::ERR_INTERNET_DISCONNECTED" => "You're offline".into(),
        "net::ERR_CONNECTION_REFUSED" => format!("{site} refused the connection"),
        "net::ERR_TIMED_OUT" | "net::ERR_CONNECTION_TIMED_OUT" => {
            format!("{site} took too long to respond")
        }
        error if error.starts_with("net::ERR_CERT_") || error.starts_with("net::ERR_SSL_") => {
            format!("{site} has a certificate problem")
        }
        error => format!("Couldn't open {site} ({error})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_errors_are_readable() {
        assert_eq!(
            navigation_error("net::ERR_NAME_NOT_RESOLVED", "example.com"),
            "Couldn't find example.com. Check the address."
        );
        assert_eq!(
            navigation_error("net::ERR_CERT_DATE_INVALID", "example.com"),
            "example.com has a certificate problem"
        );
        assert_eq!(
            navigation_error("net::ERR_ABORTED", "example.com"),
            "Couldn't open example.com (net::ERR_ABORTED)"
        );
    }

    #[test]
    fn a_cancel_before_the_browser_starts_is_kept() {
        let cancel = Cancel::default();
        cancel.cancel();
        assert!(cancel.cancelled());
        assert!(cancel.browser_exited());
    }

    /// Captures a real page. Needs a browser and the network:
    /// `cargo test --lib -- --ignored captures_a_live_page`
    #[test]
    #[ignore]
    fn captures_a_live_page() {
        let link = std::env::var("MAGPIE_CAPTURE_URL").unwrap_or("https://example.com/".into());
        let page = capture(&link, &Cancel::default()).unwrap();
        let image = image::load_from_memory(&page.image).unwrap();
        assert!(image.width() > PAGE_WIDTH && image.width() <= PAGE_WIDTH * PIXEL_RATIO);
        assert!(image.height() >= 1 && image.height() <= MAX_CAPTURE_HEIGHT);
        if let Ok(path) = std::env::var("MAGPIE_CAPTURE_OUT") {
            std::fs::write(path, &page.image).unwrap();
        }
        eprintln!("{:?}: {}x{}", page.title, image.width(), image.height());
    }
}
