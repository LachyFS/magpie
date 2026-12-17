//! Website captures: a link becomes a full-page screenshot on the board.
//!
//! The desktop app drives a Chromium-based browser that is already installed
//! (see [`browser`]). A browser tab can't read another site's pixels, so the
//! web build asks the site's `api/screenshot` endpoint instead. Both lay pages
//! out at the same width; the desktop app draws them at a higher pixel ratio.

#[cfg(not(target_family = "wasm"))]
mod browser;
#[cfg(not(target_family = "wasm"))]
pub use browser::{Cancel, capture, find_browser};

/// The width pages are laid out at, in CSS pixels.
pub const PAGE_WIDTH: u32 = 1280;
/// The browser window's height. Pages are captured past it, to their full length.
pub const VIEWPORT_HEIGHT: u32 = 800;
/// Captures stop here, so an endless feed can't make an enormous image.
pub const MAX_PAGE_HEIGHT: u32 = 12_000;
/// Pages are drawn at twice their CSS size, as on a high-density display.
pub const PIXEL_RATIO: u32 = 2;
/// The tallest image GPUs commonly draw. Longer pages are drawn smaller to fit.
pub const MAX_CAPTURE_HEIGHT: u32 = 16_384;
const MAX_LINK_LENGTH: usize = 2048;

/// A captured page.
pub struct Page {
    pub image: Vec<u8>,
    /// The page's title, or empty if it has none.
    pub title: String,
}

/// The web page `text` links to, as a normalised `http`/`https` URL.
///
/// Pasted text must look like a link, with a scheme or a leading `www.`, so
/// pasting a copied file name never starts a capture. Text typed into the
/// capture field may leave the scheme out.
pub fn parse_link(text: &str, typed: bool) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_LINK_LENGTH || text.contains(char::is_whitespace) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let schemed = lower.starts_with("http://") || lower.starts_with("https://");
    let candidate = if schemed {
        text.to_owned()
    } else if lower.contains("://") || !(typed || lower.starts_with("www.")) {
        return None;
    } else {
        format!("https://{text}")
    };
    let mut url = url::Url::parse(&candidate).ok()?;
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    match url.host()? {
        // A bare word is a search, not an address.
        url::Host::Domain(domain) if !schemed => {
            let local = domain == "localhost" || domain.ends_with(".localhost");
            let top = domain.rsplit('.').next().unwrap_or_default();
            if local {
                // Local development servers rarely have certificates.
                url.set_scheme("http").ok()?;
            } else if !domain.contains('.') || top.len() < 2 {
                return None;
            }
        }
        url::Host::Ipv4(_) | url::Host::Ipv6(_) if !schemed => url.set_scheme("http").ok()?,
        _ => {}
    }
    Some(url.into())
}

/// The site a link points to, for messages: `https://www.example.com/a` is `example.com`.
pub fn site(link: &str) -> String {
    url::Url::parse(link)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .map(|host| host.strip_prefix("www.").unwrap_or(&host).to_owned())
        .unwrap_or_else(|| link.to_owned())
}

/// What a capture is called on the board: the page's title, else its site.
pub fn image_name(title: &str, link: &str) -> String {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() { site(link) } else { title }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_text_must_look_like_a_link() {
        assert_eq!(
            parse_link(" https://example.com/a?b=c#d \n", false).as_deref(),
            Some("https://example.com/a?b=c#d")
        );
        assert_eq!(
            parse_link("HTTP://Example.com", false).as_deref(),
            Some("http://example.com/")
        );
        assert_eq!(
            parse_link("www.example.com", false).as_deref(),
            Some("https://www.example.com/")
        );
        for text in [
            "example.com",
            "photo.png",
            "hello",
            "",
            "two words.com",
            "https://example.com\nhttps://example.org",
            "ftp://example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://user:secret@example.com",
            "https://",
        ] {
            assert_eq!(parse_link(text, false), None, "{text:?}");
        }
    }

    #[test]
    fn typed_addresses_may_leave_out_the_scheme() {
        assert_eq!(
            parse_link("example.com/path", true).as_deref(),
            Some("https://example.com/path")
        );
        assert_eq!(
            parse_link("localhost:3000", true).as_deref(),
            Some("http://localhost:3000/")
        );
        assert_eq!(
            parse_link("127.0.0.1:8080/x", true).as_deref(),
            Some("http://127.0.0.1:8080/x")
        );
        assert_eq!(
            parse_link("https://localhost:3000", true).as_deref(),
            Some("https://localhost:3000/")
        );
        for text in [
            "hello",
            "a.b",
            "mailto:someone@example.com",
            "chrome://settings",
        ] {
            assert_eq!(parse_link(text, true), None, "{text:?}");
        }
    }

    #[test]
    fn captures_are_named_for_their_page() {
        assert_eq!(site("https://www.example.com/a"), "example.com");
        assert_eq!(site("http://localhost:3000/"), "localhost");
        assert_eq!(
            image_name("  Example\n Domain ", "https://example.com/"),
            "Example Domain"
        );
        assert_eq!(image_name("", "https://www.example.com/"), "example.com");
    }
}
