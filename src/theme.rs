//! Magpie's visual language: a quiet near-black canvas with floating glass
//! chrome. Glass here means layered translucency, a hairline edge, an inner
//! highlight, and a soft shadow, not blur for its own sake.
use gpui::{prelude::*, *};

pub const CANVAS: u32 = 0x111213;
pub const DOT: u32 = 0x2a2d30;
pub const TEXT: u32 = 0xecebe6;
pub const MUTED: u32 = 0x9a9d99;
pub const FAINT: u32 = 0x5f6366;
pub const ACCENT: u32 = 0xc6d5b5;
pub const ACCENT_INK: u32 = 0x1a2214;
pub const DANGER: u32 = 0xe8a598;
pub const IMAGE_BACKDROP: u32 = 0x1c1e20;

/// Translucent white used for hover and pressed states on glass.
pub fn veil(alpha: f32) -> Hsla {
    hsla(0., 0., 1., alpha)
}

pub fn accent_tint() -> Hsla {
    Hsla::from(rgb(ACCENT)).opacity(0.16)
}

pub fn hairline() -> Hsla {
    veil(0.085)
}

/// Flat translucency. Large gradients and wide soft shadows band and dither on
/// a near-black canvas, so depth comes from an inner highlight and a tight
/// contact shadow instead.
pub fn glass_fill() -> Hsla {
    rgba(0x222427e8).into()
}

pub fn glass_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: veil(0.06),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        },
        BoxShadow {
            color: hsla(0., 0., 0., 0.38),
            offset: point(px(0.), px(2.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// A menu that opens over other chrome. Nearly opaque, so the text beneath
/// doesn't bleed through its own.
pub fn popover(radius: f32) -> Div {
    glass(radius).bg(rgba(0x26282bfa))
}

/// The glass look alone, for decoration that must never take input.
pub fn glass_surface(radius: f32) -> Div {
    div()
        .bg(glass_fill())
        .border_1()
        .border_color(hairline())
        .rounded(px(radius))
        .shadow(glass_shadow())
}

/// A floating panel. It keeps clicks and scrolls from reaching the canvas below.
pub fn glass(radius: f32) -> Div {
    glass_surface(radius)
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
}

/// An icon glyph. GPUI only paints an `svg()` that has its own text colour; it
/// does not inherit one from the parent, so every icon names its colour.
pub fn icon(name: &'static str, color: impl Into<Hsla>) -> Svg {
    svg()
        .path(SharedString::new_static(name))
        .size(px(16.))
        .flex_shrink_0()
        .text_color(color)
}

/// A square, quiet button that holds one icon.
pub fn icon_button(id: impl Into<ElementId>, name: &'static str) -> Stateful<Div> {
    icon_button_colored(id, name, rgb(MUTED), rgb(TEXT))
}

/// An icon button whose glyph is `rest`, and `hover` while the pointer is over it.
pub fn icon_button_colored(
    id: impl Into<ElementId>,
    name: &'static str,
    rest: impl Into<Hsla>,
    hover: impl Into<Hsla>,
) -> Stateful<Div> {
    let hover = hover.into();
    div()
        .id(id)
        .group("icon-button")
        .size(px(32.))
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .cursor_pointer()
        .hover(|s| s.bg(veil(0.06)))
        .active(|s| s.bg(veil(0.1)))
        // Buttons consume their press so it never starts a canvas or window drag.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(name, rest).group_hover("icon-button", move |s| s.text_color(hover)))
}

/// Text button for menus and dialogs.
pub fn text_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(9.))
        .text_size(px(12.5))
        .text_color(rgb(TEXT))
        .cursor_pointer()
        .hover(|s| s.bg(veil(0.06)))
        .active(|s| s.bg(veil(0.1)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(label.into())
}

pub fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(34.))
        .px(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .rounded(px(10.))
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(0xd3e0c3), 0.),
            linear_color_stop(rgb(0xbccdaa), 1.),
        ))
        .shadow(vec![
            BoxShadow {
                color: veil(0.35),
                offset: point(px(0.), px(1.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: true,
            },
            BoxShadow {
                color: hsla(0., 0., 0., 0.35),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(-1.),
                inset: false,
            },
        ])
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(ACCENT_INK))
        .cursor_pointer()
        .hover(|s| s.opacity(0.92))
        .active(|s| s.opacity(0.84))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(label.into())
}

pub fn divider_vertical() -> Div {
    div().w(px(1.)).h(px(18.)).mx(px(3.)).bg(hairline())
}

pub fn keycap(label: impl Into<SharedString>) -> Div {
    div()
        .h(px(18.))
        .min_w(px(18.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(veil(0.06))
        .border_1()
        .border_color(veil(0.07))
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(MUTED))
        .child(label.into())
}

pub fn keys(shortcut: &str) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .gap(px(3.))
        .children(shortcut.split(' ').map(|key| keycap(key.to_owned())))
}

/// Whether to label shortcuts with ⌘ and ⌥ rather than Ctrl and Alt.
pub fn mac_keys() -> bool {
    #[cfg(target_family = "wasm")]
    {
        crate::web::is_mac()
    }
    #[cfg(not(target_family = "wasm"))]
    {
        cfg!(target_os = "macos")
    }
}

/// Shortcut text with the platform's command key, e.g. `shortcut("cmd B")`.
pub fn shortcut(keys: &str) -> String {
    let mac = mac_keys();
    keys.split(' ')
        .map(|key| match key {
            "cmd" if mac => "⌘",
            "cmd" => "Ctrl",
            "shift" if mac => "⇧",
            "shift" => "Shift",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub struct Tooltip {
    label: SharedString,
    shortcut: Option<String>,
}

impl Tooltip {
    pub fn view(
        label: impl Into<SharedString>,
        keys: Option<&str>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        let label = label.into();
        let shortcut = keys.map(shortcut);
        move |_, cx| {
            cx.new(|_| Tooltip {
                label: label.clone(),
                shortcut: shortcut.clone(),
            })
            .into()
        }
    }
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pl(px(10.)).pt(px(18.)).child(
            popover(8.)
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(28.))
                .px(px(9.))
                .font_family("Inter")
                .text_size(px(12.))
                .text_color(rgb(TEXT))
                .child(self.label.clone())
                .when_some(self.shortcut.as_ref(), |s, shortcut| {
                    s.child(keys(shortcut))
                }),
        )
    }
}
