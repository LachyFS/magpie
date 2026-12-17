//! The floating chrome around the canvas: sidebar, title, toolbar, menus, and overlays.
use super::*;

impl Magpie {
    /// On macOS the transparent titlebar has no drag area of its own.
    pub(super) fn window_drag(element: Div) -> Div {
        if cfg!(target_os = "macos") {
            element.on_mouse_down(MouseButton::Left, |event, window, cx| {
                if event.click_count >= 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
                cx.stop_propagation();
            })
        } else {
            element
        }
    }

    pub(super) fn header(&self, progress: f64, cx: &mut Context<Self>) -> impl IntoElement {
        let left = INSET + TRAFFIC_LIGHT_SPACE * (1.0 - progress) + SIDEBAR_SPACE * progress;
        let board = self.library.board();
        let count = board.images.len();
        let renaming = self
            .rename
            .as_ref()
            .filter(|_| self.rename_place == RenamePlace::Header);
        let title: AnyElement = if let Some(input) = renaming {
            div()
                .w(px(220.))
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .bg(veil(0.05))
                .border_1()
                .border_color(rgb(ACCENT))
                .child(input.clone())
                .into_any_element()
        } else {
            div()
                .id("board-title")
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(veil(0.05)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .tooltip(Tooltip::view("Rename board", Some("F2")))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.rename_board(this.library.active, RenamePlace::Header, window, cx)
                }))
                .child(
                    div()
                        .max_w(px(280.))
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(TEXT))
                        .child(board.name.clone()),
                )
                .when(count > 0, |s| {
                    s.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(FAINT))
                            .child(count.to_string()),
                    )
                })
                .into_any_element()
        };
        div()
            .absolute()
            .top(pixels(INSET))
            .left(pixels(left))
            .child(
                Self::window_drag(glass(12.))
                    .h(pixels(BAR_HEIGHT))
                    .pl(px(4.))
                    .pr(px(5.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .when(progress < 0.5, |bar| {
                        bar.child(
                            icon_button("show-sidebar", "icons/sidebar.svg")
                                .size(px(28.))
                                .tooltip(Tooltip::view("Show boards", Some("cmd B")))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_sidebar(window, cx)
                                })),
                        )
                    })
                    .child(title),
            )
    }

    pub(super) fn sidebar(&self, progress: f64, cx: &mut Context<Self>) -> impl IntoElement {
        let hidden = SIDEBAR_WIDTH + INSET + 24.0;
        let mac = cfg!(target_os = "macos");
        let mut rows = Vec::with_capacity(self.library.boards.len());
        for board in &self.library.boards {
            rows.push(self.board_row(board, cx).into_any_element());
        }
        div()
            .id("board-sidebar")
            .absolute()
            .top(pixels(INSET))
            .bottom(pixels(INSET))
            .left(pixels(INSET - hidden * (1.0 - progress)))
            .w(pixels(SIDEBAR_WIDTH))
            .opacity(progress.powf(0.6) as f32)
            .child(
                glass(16.)
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        Self::window_drag(div())
                            .h(px(46.))
                            .flex_shrink_0()
                            .pl(px(if mac { 80. } else { 14. }))
                            .pr(px(7.))
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .when(!mac, |row| {
                                row.child(
                                    img(crate::assets::app_icon())
                                        .size(px(20.))
                                        .rounded(px(5.))
                                        .mr(px(8.)),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Magpie"),
                                )
                            })
                            .child(div().flex_1())
                            .child(
                                icon_button("new-board", "icons/plus.svg")
                                    .size(px(28.))
                                    .tooltip(Tooltip::view("New board", Some("cmd N")))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.new_board(window, cx)
                                    })),
                            )
                            .child(
                                icon_button("hide-sidebar", "icons/sidebar.svg")
                                    .size(px(28.))
                                    .tooltip(Tooltip::view("Hide sidebar", Some("cmd B")))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_sidebar(window, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("board-list")
                            .flex_1()
                            .min_h_0()
                            .px(px(7.))
                            .pt(px(2.))
                            .pb(px(8.))
                            .overflow_y_scroll()
                            .children(rows),
                    )
                    .when(cfg!(target_family = "wasm"), |panel| {
                        panel.child(self.desktop_app_link(cx))
                    }),
            )
    }

    /// The browser build's quiet pointer to the native app.
    pub(super) fn desktop_app_link(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_shrink_0()
            .p(px(7.))
            .border_t_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .id("desktop-app")
                    .group("desktop-app")
                    .h(px(34.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(9.))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .text_color(rgb(MUTED))
                    .hover(|s| s.bg(veil(0.045)).text_color(rgb(TEXT)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|_, _, _, _| {
                        #[cfg(target_family = "wasm")]
                        crate::web::open_download_page();
                    }))
                    .child(
                        icon("icons/download.svg", rgb(MUTED))
                            .size(px(15.))
                            .group_hover("desktop-app", |s| s.text_color(rgb(ACCENT))),
                    )
                    .child(div().flex_1().child("Get the desktop app"))
                    .child(
                        icon("icons/arrow-up-right.svg", rgb(FAINT))
                            .size(px(14.))
                            .group_hover("desktop-app", |s| s.text_color(rgb(MUTED))),
                    ),
            )
    }

    pub(super) fn board_row(
        &self,
        board: &magpie::model::Board,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = board.id;
        let active = id == self.library.active;
        let menu = self.board_menu.as_ref().filter(|menu| menu.board == id);
        let renaming = self
            .rename
            .as_ref()
            .filter(|_| active && self.rename_place == RenamePlace::Sidebar);
        let count = board.images.len();
        let label: AnyElement = match renaming {
            Some(input) => div()
                .flex_1()
                .min_w_0()
                .h(px(24.))
                .px(px(6.))
                .ml(px(-6.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .bg(hsla(0., 0., 0., 0.25))
                .border_1()
                .border_color(rgb(ACCENT))
                .child(input.clone())
                .into_any_element(),
            None => div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.))
                .child(board.name.clone())
                .into_any_element(),
        };
        div()
            .id(SharedString::from(id.to_string()))
            .group("board-row")
            .h(px(34.))
            .mb(px(2.))
            .pl(px(10.))
            .pr(px(4.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(9.))
            .cursor_pointer()
            .text_color(rgb(MUTED))
            .hover(|s| s.bg(veil(0.045)).text_color(rgb(TEXT)))
            .when(active, |s| {
                s.bg(veil(0.075))
                    .text_color(rgb(TEXT))
                    .shadow(vec![BoxShadow {
                        color: veil(0.05),
                        offset: point(px(0.), px(1.)),
                        blur_radius: px(0.),
                        spread_radius: px(0.),
                        inset: true,
                    }])
            })
            .when(menu.is_some(), |s| s.bg(veil(0.075)).text_color(rgb(TEXT)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.toggle_board_menu(id, Some(event.position), cx);
                }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if this.rename.is_some() && this.library.active == id {
                    return;
                }
                this.switch_board(id, window, cx);
                if event.click_count() == 2 {
                    this.rename_board(id, RenamePlace::Sidebar, window, cx);
                }
            }))
            .child(
                div()
                    .size(px(6.))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(if active {
                        rgb(ACCENT).into()
                    } else {
                        veil(0.18)
                    }),
            )
            .child(label)
            .when(renaming.is_none(), |row| {
                row.child(
                    div()
                        .relative()
                        .w(px(26.))
                        .h(px(26.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .when(count > 0 && menu.is_none(), |slot| {
                            slot.child(
                                div()
                                    .pr(px(6.))
                                    .text_size(px(11.5))
                                    .text_color(rgb(FAINT))
                                    .group_hover("board-row", |s| s.opacity(0.))
                                    .child(count.to_string()),
                            )
                        })
                        .child(
                            {
                                let id = SharedString::from(format!("board-actions-{id}"));
                                if menu.is_some() {
                                    icon_button_colored(id, "icons/more.svg", rgb(TEXT), rgb(TEXT))
                                } else {
                                    icon_button(id, "icons/more.svg")
                                }
                            }
                            .absolute()
                            .top_0()
                            .right_0()
                            .size(px(26.))
                            .rounded(px(7.))
                            .when(menu.is_none(), |s| {
                                // Opacity, not visibility: GPUI skips hidden elements
                                // entirely, including the hover tracking that reveals them.
                                s.opacity(0.).group_hover("board-row", |s| s.opacity(1.))
                            })
                            .when(menu.is_some(), |s| s.bg(veil(0.08)))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_board_menu(id, None, cx);
                                },
                            )),
                        )
                        .when_some(menu.filter(|menu| menu.position.is_none()), |slot, _| {
                            // A zero-size point just below the button's right edge, so
                            // the menu drops down right-aligned with it.
                            slot.child(
                                div().absolute().top(px(33.)).right_0().size_0().child(
                                    deferred(
                                        anchored()
                                            .anchor(Anchor::TopRight)
                                            .snap_to_window_with_margin(px(8.))
                                            .child(self.board_menu_view(id, cx)),
                                    )
                                    .with_priority(1),
                                ),
                            )
                        }),
                )
            })
            .when_some(menu.and_then(|menu| menu.position), |row, position| {
                row.child(
                    deferred(
                        anchored()
                            .position(position)
                            .snap_to_window_with_margin(px(8.))
                            .child(self.board_menu_view(id, cx)),
                    )
                    .with_priority(1),
                )
            })
    }

    pub(super) fn board_menu_view(&self, id: Uuid, cx: &mut Context<Self>) -> impl IntoElement {
        let item = |key: &'static str, icon_name: &'static str, label: &'static str, color: u32| {
            div()
                .id(SharedString::from(format!("{key}-{id}")))
                .h(px(30.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(9.))
                .rounded(px(7.))
                .text_size(px(12.5))
                .cursor_pointer()
                .hover(|s| s.bg(veil(0.06)))
                .active(|s| s.bg(veil(0.1)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .text_color(rgb(color))
                .child(icon(icon_name, rgb(color)).size(px(14.)))
                .child(div().flex_1().child(label))
        };
        theme::popover(11.)
            .id(SharedString::from(format!("board-menu-{id}")))
            .w(px(168.))
            .p(px(4.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.board_menu = None;
                cx.notify();
            }))
            .child(
                item("rename-board", "icons/pencil.svg", "Rename", TEXT)
                    .child(keys("F2"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.rename_board(id, RenamePlace::Sidebar, window, cx)
                    })),
            )
            .child(
                item("delete-board", "icons/trash.svg", "Delete", theme::DANGER).on_click(
                    cx.listener(move |this, _, window, cx| this.delete_board(id, window, cx)),
                ),
            )
            .with_animation(
                "board-menu-in",
                Animation::new(Duration::from_millis(120)).with_easing(ease_out_quint()),
                |menu, t| menu.opacity(t),
            )
    }

    pub(super) fn tool(
        &self,
        id: &'static str,
        name: &'static str,
        active: bool,
        tip: &'static str,
        shortcut: &'static str,
    ) -> Stateful<Div> {
        let button = if active {
            icon_button_colored(id, name, rgb(ACCENT), rgb(ACCENT)).bg(theme::accent_tint())
        } else {
            icon_button(id, name)
        };
        button.tooltip(Tooltip::view(tip, Some(shortcut)))
    }

    pub(super) fn toolbar(&self, progress: f64, cx: &mut Context<Self>) -> impl IntoElement {
        let zoom_open = self.zoom_input.is_some();
        div()
            .absolute()
            .bottom(px(14.))
            .left(pixels(SIDEBAR_SPACE * progress))
            .right_0()
            .flex()
            .justify_center()
            .child(
                glass(14.)
                    .id("toolbar")
                    .flex()
                    .items_center()
                    .p(px(4.))
                    .gap(px(2.))
                    .child(
                        icon_button("add-images", "icons/image-plus.svg")
                            .tooltip(Tooltip::view("Add images", Some("cmd O")))
                            .on_click(cx.listener(|this, _, _, cx| this.choose_images(cx))),
                    )
                    .child(
                        self.tool(
                            "capture-website",
                            "icons/globe.svg",
                            self.link_input.is_some(),
                            "Capture a website",
                            "L",
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_link(window, cx))),
                    )
                    .child(theme::divider_vertical())
                    .child(
                        self.tool(
                            "select-tool",
                            "icons/pointer.svg",
                            !self.hand,
                            "Select",
                            "V",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.hand = false;
                            cx.notify();
                        })),
                    )
                    .child(
                        self.tool("pan-tool", "icons/hand.svg", self.hand, "Pan", "H")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.hand = true;
                                cx.notify();
                            })),
                    )
                    .child(theme::divider_vertical())
                    .child(
                        icon_button("zoom-out", "icons/minus.svg")
                            .tooltip(Tooltip::view("Zoom out", Some("−")))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.zoom_step(false, cx);
                                this.close_zoom(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("zoom-menu")
                            .h(px(32.))
                            .min_w(px(70.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(3.))
                            .rounded(px(9.))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT))
                            .hover(|s| s.bg(veil(0.06)))
                            .when(zoom_open, |s| {
                                s.bg(theme::accent_tint()).text_color(rgb(ACCENT))
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .tooltip(Tooltip::view("Zoom options", None))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_zoom(window, cx)),
                            )
                            .child(format_zoom(self.library.board().camera.zoom))
                            .child(icon("icons/chevron-down.svg", rgb(FAINT)).size(px(12.))),
                    )
                    .child(
                        icon_button("zoom-in", "icons/plus.svg")
                            .tooltip(Tooltip::view("Zoom in", Some("+")))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.zoom_step(true, cx);
                                this.close_zoom(window, cx);
                            })),
                    )
                    .child(
                        icon_button("fit", "icons/fit.svg")
                            .tooltip(Tooltip::view("Fit all images", Some("shift 1")))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.fit(false, cx);
                                this.close_zoom(window, cx);
                            })),
                    ),
            )
    }

    pub(super) fn zoom_menu(
        &self,
        input: Entity<TextInput>,
        progress: f64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let row = |id: &'static str, label: &'static str, shortcut: &str| {
            theme::text_button(id, label)
                .w_full()
                .justify_between()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(keys(&theme::shortcut(shortcut)))
        };
        div()
            .absolute()
            .bottom(px(68.))
            .left(pixels(SIDEBAR_SPACE * progress))
            .right_0()
            .flex()
            .justify_center()
            .child(
                theme::popover(14.)
                    .w(px(264.))
                    .p(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .with_animation(
                        "zoom-menu-in",
                        Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
                        |menu, t| menu.opacity(t).mt(px(6. * (1. - t))),
                    )
                    .child(
                        div()
                            .p(px(4.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(32.))
                                    .px(px(10.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(9.))
                                    .bg(hsla(0., 0., 0., 0.22))
                                    .border_1()
                                    .border_color(if self.zoom_error {
                                        rgb(theme::DANGER).into()
                                    } else {
                                        Hsla::from(rgb(ACCENT)).opacity(0.7)
                                    })
                                    .child(input),
                            )
                            .child(
                                icon_button_colored(
                                    "apply-zoom",
                                    "icons/check.svg",
                                    rgb(ACCENT),
                                    rgb(ACCENT),
                                )
                                .bg(theme::accent_tint())
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.apply_zoom(window, cx)),
                                ),
                            ),
                    )
                    .when(self.zoom_error, |s| {
                        s.child(
                            div()
                                .px(px(8.))
                                .pb(px(4.))
                                .text_size(px(11.5))
                                .text_color(rgb(theme::DANGER))
                                .child("Enter a percentage from 1e-7 to 1e11."),
                        )
                    })
                    .child(
                        div().flex().gap(px(4.)).px(px(4.)).pb(px(4.)).children(
                            [
                                ("preset-25", "25%", 0.25),
                                ("preset-50", "50%", 0.5),
                                ("preset-100", "100%", 1.0),
                                ("preset-200", "200%", 2.0),
                            ]
                            .map(|(id, label, zoom)| {
                                theme::text_button(id, label)
                                    .flex_1()
                                    .px_0()
                                    .h(px(28.))
                                    .justify_center()
                                    .text_size(px(12.))
                                    .bg(veil(0.04))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.zoom_at(this.center(), zoom, true, cx);
                                        this.close_zoom(window, cx);
                                    }))
                            }),
                        ),
                    )
                    .child(div().h(px(1.)).mx(px(6.)).my(px(2.)).bg(theme::hairline()))
                    .child(
                        row("menu-fit-all", "Fit all images", "shift 1").on_click(cx.listener(
                            |this, _, window, cx| {
                                this.fit(false, cx);
                                this.close_zoom(window, cx);
                            },
                        )),
                    )
                    .child(
                        row("menu-fit-selection", "Fit selection", "shift 2")
                            .when(self.selected.is_empty(), |s| s.text_color(rgb(FAINT)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.fit(true, cx);
                                this.close_zoom(window, cx);
                            })),
                    )
                    .child(row("menu-actual-size", "Actual size", "shift 0").on_click(
                        cx.listener(|this, _, window, cx| {
                            this.zoom_at(this.center(), 1.0, true, cx);
                            this.close_zoom(window, cx);
                        }),
                    )),
            )
    }

    /// The "Capture a website" field, above the toolbar.
    pub(super) fn link_menu(
        &self,
        input: Entity<TextInput>,
        progress: f64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let note = if cfg!(target_family = "wasm") {
            "Saves the whole page as an image. Magpie's server opens the page to capture it."
        } else {
            "Saves the whole page as an image, using Chrome, Edge, Brave, or Chromium on this computer."
        };
        div()
            .absolute()
            .bottom(px(68.))
            .left(pixels(SIDEBAR_SPACE * progress))
            .right_0()
            .flex()
            .justify_center()
            .child(
                theme::popover(14.)
                    .w(px(380.))
                    .p(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .with_animation(
                        "link-menu-in",
                        Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
                        |menu, t| menu.opacity(t).mt(px(6. * (1. - t))),
                    )
                    .child(
                        div()
                            .p(px(4.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h(px(32.))
                                    .px(px(10.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .rounded(px(9.))
                                    .bg(hsla(0., 0., 0., 0.22))
                                    .border_1()
                                    .border_color(if self.link_error {
                                        rgb(theme::DANGER).into()
                                    } else {
                                        Hsla::from(rgb(ACCENT)).opacity(0.7)
                                    })
                                    .child(icon("icons/globe.svg", rgb(FAINT)).size(px(14.)))
                                    .child(div().flex_1().min_w_0().child(input)),
                            )
                            .child(
                                theme::primary_button("submit-link", "Capture")
                                    .h(px(32.))
                                    .px(px(12.))
                                    .text_size(px(12.5))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_link(window, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .px(px(8.))
                            .pt(px(2.))
                            .pb(px(6.))
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(if self.link_error {
                                rgb(theme::DANGER)
                            } else {
                                rgb(FAINT)
                            })
                            .child(if self.link_error {
                                "Enter a web address, like example.com."
                            } else {
                                note
                            }),
                    ),
            )
    }

    /// Progress for a website capture, with a way to stop it.
    pub(super) fn capture_status(
        &self,
        capture: &Capture,
        progress: f64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .absolute()
            .bottom(px(70.))
            .left(pixels(SIDEBAR_SPACE * progress))
            .right_0()
            .flex()
            .justify_center()
            .child(
                glass(12.)
                    .id("capture-status")
                    .h(px(38.))
                    .pl(px(12.))
                    .pr(px(4.))
                    .max_w(px(640.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(12.5))
                    .text_color(rgb(TEXT))
                    .child(icon("icons/loader.svg", rgb(ACCENT)).with_animation(
                        "capture-spinner",
                        Animation::new(Duration::from_millis(900)).repeat(),
                        |spinner, t| {
                            spinner.with_transformation(Transformation::rotate(percentage(t)))
                        },
                    ))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(format!("Capturing {}…", capture.site)),
                    )
                    .child(
                        theme::text_button("cancel-capture", "Cancel")
                            .h(px(30.))
                            .text_color(rgb(MUTED))
                            .hover(|s| s.bg(veil(0.06)).text_color(rgb(TEXT)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cancel_capture();
                                this.toast("Capture cancelled", cx);
                            })),
                    ),
            )
    }

    pub(super) fn empty(&self, progress: f64, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .left(pixels(SIDEBAR_SPACE * progress))
            .right_0()
            .top_0()
            .bottom_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .with_animation(
                        "empty-in",
                        Animation::new(Duration::from_millis(420)).with_easing(ease_out_quint()),
                        |content, t| content.opacity(t).mt(px(10. * (1. - t))),
                    )
                    .child(
                        glass(16.)
                            .size(px(56.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("icons/image-plus.svg", rgb(ACCENT)).size(px(22.))),
                    )
                    .child(
                        div()
                            .mt(px(22.))
                            .text_size(px(19.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT))
                            .child("Start collecting"),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child("Drop images anywhere, or paste an image or a website link."),
                    )
                    .child(
                        div()
                            .mt(px(22.))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                theme::primary_button("empty-add", "Choose images")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.choose_images(cx))),
                            )
                            .child(keys(&theme::shortcut("cmd O"))),
                    )
                    .child(
                        div()
                            .mt(px(18.))
                            .text_size(px(11.))
                            .text_color(rgb(FAINT))
                            .child("PNG · JPEG · WebP · GIF · BMP · TIFF"),
                    ),
            )
    }

    pub(super) fn help(&self) -> impl IntoElement {
        let groups: [(&str, &[(&str, &str)]); 3] = [
            (
                "Canvas",
                &[
                    ("Pan", "space drag"),
                    ("Zoom at pointer", "cmd scroll"),
                    ("Zoom in / out", "+ −"),
                    ("Fit all / selection", "shift 1 shift 2"),
                    ("Actual size", "shift 0"),
                    ("Select / pan tool", "V H"),
                ],
            ),
            (
                "Images",
                &[
                    ("Add images", "cmd O"),
                    ("Capture a website", "L"),
                    ("Paste image or link", "cmd V"),
                    ("Select all", "cmd A"),
                    ("Duplicate", "cmd D"),
                    ("Remove", "⌫"),
                    ("Undo / redo", "cmd Z shift cmd Z"),
                ],
            ),
            (
                "Boards",
                &[
                    ("New board", "cmd N"),
                    ("Rename", "F2"),
                    ("Toggle sidebar", "cmd B"),
                ],
            ),
        ];
        div().absolute().right(px(14.)).bottom(px(64.)).child(
            theme::popover(16.)
                .w(px(300.))
                .p(px(6.))
                .flex()
                .flex_col()
                .with_animation(
                    "help-in",
                    Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
                    |panel, t| panel.opacity(t).mt(px(8. * (1. - t))),
                )
                .children(groups.into_iter().map(|(title, rows)| {
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .flex()
                        .flex_col()
                        .gap(px(7.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(FAINT))
                                .child(title),
                        )
                        .children(rows.iter().map(|(name, shortcut)| {
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(12.5))
                                .text_color(rgb(theme::MUTED))
                                .child(*name)
                                .child(keys(&theme::shortcut(shortcut)))
                        }))
                })),
        )
    }

    pub(super) fn toast_view(
        &self,
        toast: &Toast,
        progress: f64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Above a capture's progress, when there is one.
        let bottom = if self.capture.is_some() { 116. } else { 70. };
        div()
            .absolute()
            .bottom(px(bottom))
            .left(pixels(SIDEBAR_SPACE * progress))
            .right_0()
            .flex()
            .justify_center()
            .child(
                glass(12.)
                    .h(px(38.))
                    .pl(px(14.))
                    .pr(px(if toast.undo { 4. } else { 14. }))
                    .max_w(px(640.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(12.5))
                    .text_color(rgb(TEXT))
                    .with_animation(
                        ElementId::NamedInteger("toast".into(), toast.id as u64),
                        Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                        |toast, t| toast.opacity(t).mb(px(8. * (1. - t))),
                    )
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(toast.message.clone()),
                    )
                    .when(toast.undo, |s| {
                        s.child(
                            theme::text_button("toast-undo", "Undo")
                                .h(px(30.))
                                .text_color(rgb(ACCENT))
                                .font_weight(FontWeight::MEDIUM)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.undo(false, window, cx)),
                                ),
                        )
                    }),
            )
    }

    pub(super) fn drop_overlay(&self) -> impl IntoElement {
        let overlay = |style: StyleRefinement| style.opacity(1.);
        div()
            .absolute()
            .inset(pixels(INSET))
            .rounded(px(18.))
            .border_2()
            .border_dashed()
            .border_color(Hsla::from(rgb(ACCENT)).opacity(0.55))
            .bg(Hsla::from(rgb(ACCENT)).opacity(0.04))
            .flex()
            .items_center()
            .justify_center()
            .opacity(if self.drop_hover { 1. } else { 0. })
            .drag_over::<ExternalPaths>(move |style, _, _, _| overlay(style))
            .child(
                // This overlay stays mounted while invisible, so it must not
                // catch clicks or scrolls meant for the canvas.
                theme::glass_surface(12.)
                    .h(px(40.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(TEXT))
                    .child(icon("icons/upload.svg", rgb(ACCENT)))
                    .child("Drop to add to this board"),
            )
    }

    pub(super) fn elsewhere_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("elsewhere")
            .absolute()
            .size_full()
            .bg(hsla(0., 0., 0., 0.55))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .child(
                glass(18.)
                    .w(px(360.))
                    .p(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Magpie is open in another tab"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child("Your boards stay in one place at a time, so edits never overwrite each other."),
                    )
                    .child(
                        div().mt(px(10.)).flex().child(
                            theme::primary_button("use-here", "Use Magpie here")
                                .on_click(cx.listener(|_, _, _, _| {
                                    #[cfg(target_family = "wasm")]
                                    crate::web::use_here();
                                })),
                        ),
                    ),
            )
    }

    pub(super) fn help_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().absolute().right(px(14.)).bottom(px(14.)).child(
            glass(12.).p(px(4.)).child(
                icon_button("help", "icons/keyboard.svg")
                    .when(self.help_open, |s| {
                        s.bg(theme::accent_tint()).text_color(rgb(ACCENT))
                    })
                    .tooltip(Tooltip::view("Keyboard shortcuts", Some("?")))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.zoom_input = None;
                        this.link_input = None;
                        this.focus.focus(window, cx);
                        this.help_open = !this.help_open;
                        cx.notify();
                    })),
            ),
        )
    }
}
