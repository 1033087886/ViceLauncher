//! Short messages in the corner that can carry one action.

use std::time::Duration;

use crate::ui::language::ParentElement;
use gpui::prelude::*;
use gpui::{Animation, AnimationExt as _, Context, Div, Role, SharedString, div, px, rgb, svg};

use super::app::LauncherApp;
use super::pad::PadFocusExt;
use super::palette::Palette;
use super::widgets;

const SHOWN_FOR: Duration = Duration::from_secs(7);
const MOST: usize = 3;

#[derive(Debug, Clone)]
pub struct Toast {
    seq: u64,
    text: String,
    /// The port it is about; an installed one can be played from here.
    port: Option<String>,
    /// The headline of a new port card, which stays until it is answered.
    news: Option<String>,
}

impl LauncherApp {
    pub(super) fn toast(
        &mut self,
        text: impl Into<String>,
        port: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let seq = self.status_seq_next();
        self.toasts.push_back(Toast {
            seq,
            text: text.into(),
            port,
            news: None,
        });
        self.trim_toasts();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOWN_FOR).await;
            let _ = this.update(cx, |app, cx| app.drop_toast(seq, cx));
        })
        .detach();
        cx.notify();
    }

    pub(super) fn new_ports_toast(
        &mut self,
        title: String,
        text: String,
        port: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let seq = self.status_seq_next();
        self.toasts.push_back(Toast {
            seq,
            text,
            port,
            news: Some(title),
        });
        self.trim_toasts();
        cx.notify();
    }

    /// Passing messages make room before a new port card does.
    fn trim_toasts(&mut self) {
        while self.toasts.len() > MOST {
            let oldest = self.toasts.iter().position(|toast| toast.news.is_none());
            self.toasts.remove(oldest.unwrap_or(0));
        }
    }

    fn show_new_port(&mut self, port: Option<String>, cx: &mut Context<Self>) {
        self.save_manager = None;
        self.select_app_tab(super::state::Tab::Ports, cx);
        if let Some(id) = port {
            self.shell.select_port(&id);
            self.remember_selected_port(&id, cx);
        }
        cx.notify();
    }

    fn drop_toast(&mut self, seq: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|toast| toast.seq != seq);
        cx.notify();
    }
}

pub fn render(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let mut stack = div()
        .absolute()
        .right(px(18.0))
        .bottom(px(46.0))
        .flex()
        .flex_col()
        .gap(px(8.0));
    for toast in &app.toasts {
        let seq = toast.seq;
        let playable = toast.port.clone().filter(|id| {
            toast.news.is_none()
                && app.ports.find(id).is_some_and(|row| row.installed)
                && app.running_port_id().is_none()
        });
        let view = toast.news.is_some().then(|| toast.port.clone());
        let icon = if toast.news.is_some() {
            "icons/ports.svg"
        } else {
            "icons/check.svg"
        };
        let picture = super::quick_find::icon_tile(icon, 40.0, p);
        stack = stack.child(
            widgets::panel_card(p, 16.0)
                .occlude()
                .relative()
                .w(px(360.0))
                .p(px(12.0))
                .map(|card| widgets::floating(card, p))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(picture)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(13.0))
                        .text_color(rgb(p.text))
                        .children(toast.news.clone().map(|title| {
                            div().font_weight(gpui::FontWeight::SEMIBOLD).child(title)
                        }))
                        .child(
                            div()
                                .when(toast.news.is_some(), |line| line.text_color(rgb(p.muted)))
                                .child(toast.text.clone()),
                        ),
                )
                .when_some(view, |this, port| {
                    this.child(
                        widgets::secondary_icon_button_sized(
                            SharedString::from(format!("toast-view-{seq}")),
                            "icons/eye.svg",
                            "View",
                            p,
                            12.0,
                            12.0,
                            5.0,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.drop_toast(seq, cx);
                            this.show_new_port(port.clone(), cx);
                        }))
                        .pad_focus(),
                    )
                })
                .when_some(playable, |this, id| {
                    this.child(
                        widgets::secondary_icon_button_sized(
                            SharedString::from(format!("toast-play-{seq}")),
                            "icons/play.svg",
                            "Play",
                            p,
                            12.0,
                            12.0,
                            5.0,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.drop_toast(seq, cx);
                            this.launch_port(&id, false, cx);
                        }))
                        .pad_focus(),
                    )
                })
                .child(
                    div()
                        .id(SharedString::from(format!("toast-close-{seq}")))
                        .role(Role::Button)
                        .aria_label("Dismiss")
                        .cursor_pointer()
                        .p(px(4.0))
                        .rounded(px(6.0))
                        .hover(|style| style.bg(rgb(p.panel2)))
                        .child(
                            svg()
                                .path("icons/win-close.svg")
                                .size(px(10.0))
                                .text_color(rgb(p.muted)),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.drop_toast(seq, cx)))
                        .pad_focus(),
                )
                .with_animation(
                    SharedString::from(format!("toast-in-{seq}")),
                    Animation::new(Duration::from_millis(220))
                        .with_easing(|t| 1.0 - (1.0 - t).powi(3))
                        .with_max_fps(60.0),
                    |el, t| el.opacity(t).left(px(40.0 * (1.0 - t))),
                ),
        );
    }
    stack
}
