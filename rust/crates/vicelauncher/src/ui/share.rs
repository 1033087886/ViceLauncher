//! Share a session: what goes with the report, and which screenshots the player picks.

use std::path::PathBuf;

use crate::ui::language::ParentElement;
use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, ObjectFit, SharedString, div, img, px, rgb};
use vl_services::board::SessionShot;
use vl_services::progress::RefreshKind;
use vl_services::sessions::{self, SessionReport};

use super::actions::modal_backdrop_sized;
use super::app::LauncherApp;
use super::pad::PadFocusExt;
use super::palette::Palette;
use super::widgets;

const MOST: usize = 5;

#[derive(Debug, Clone)]
pub struct ShareShot {
    path: PathBuf,
    at: Option<f64>,
    picked: bool,
}

#[derive(Debug, Clone)]
pub struct ShareView {
    report: SessionReport,
    shots: Vec<ShareShot>,
}

/// Ticks or unticks one screenshot; false when five are ticked already.
fn toggle(shots: &mut [ShareShot], index: usize) -> bool {
    let picked = shots.iter().filter(|shot| shot.picked).count();
    match shots.get_mut(index) {
        Some(shot) if shot.picked => {
            shot.picked = false;
            true
        }
        Some(shot) if picked < MOST => {
            shot.picked = true;
            true
        }
        _ => false,
    }
}

pub(super) fn shot_caption(at: Option<f64>, index: usize) -> String {
    match at {
        Some(at) if at >= 0.0 => format!("{} into the session", sessions::clock_text(at)),
        _ => format!("Screenshot {}", index + 1),
    }
}

impl LauncherApp {
    pub fn share_session_action(&mut self, report: &SessionReport, cx: &mut Context<Self>) {
        let share_on = self
            .snapshot
            .settings
            .raw("shareData")
            .and_then(serde_json::Value::as_bool)
            == Some(true);
        if !share_on {
            self.show_info(
                "Sharing is off",
                "Turn on “Share anonymous counts and reviews with the Vice Board” on the General page of Settings before sharing a session.",
            );
            cx.notify();
            return;
        }
        let shots = report
            .shots
            .iter()
            .enumerate()
            .filter_map(|(index, name)| {
                Some(ShareShot {
                    path: vl_services::session_shots::path(
                        &self.snapshot.local_root,
                        &report.port_id,
                        name,
                    )?,
                    at: report.shot_seconds.get(index).copied(),
                    picked: false,
                })
            })
            .collect();
        self.share_view = Some(ShareView {
            report: report.clone(),
            shots,
        });
        self.dialog_needs_focus = true;
        super::pad::reset_focus();
        cx.notify();
    }

    pub fn close_share(&mut self, cx: &mut Context<Self>) {
        self.share_view = None;
        super::pad::reset_focus();
        cx.notify();
    }

    pub fn send_share(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.share_view.take() else {
            return;
        };
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let task = format!("share:{}", view.report.key);
        self.start_task(
            &task,
            "Sharing the session",
            None,
            RefreshKind::None,
            cx,
            move |reporter| {
                reporter.progress(None, "Sending the report");
                let shots: Vec<SessionShot> = view
                    .shots
                    .iter()
                    .filter(|shot| shot.picked)
                    .map(|shot| SessionShot {
                        path: shot.path.to_string_lossy().into_owned(),
                        at: shot.at.unwrap_or(0.0),
                    })
                    .collect();
                vl_services::board::share_session(&local_root, &settings, &view.report, &shots)
            },
        );
    }
}

pub fn render(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(view) = &app.share_view else {
        return div().into_any_element();
    };
    let report = &view.report;
    let machine: Vec<&str> = report
        .machine
        .split('·')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let part = |index: usize| machine.get(index).copied().unwrap_or("—").to_owned();
    let facts = [
        (
            "LAUNCHER",
            format!("ViceLauncher {}", env!("CARGO_PKG_VERSION")),
        ),
        ("PLAYTIME", report.duration_text.clone()),
        ("SYSTEM", vl_services::board::os_name().to_owned()),
        ("GPU", part(0)),
        ("CPU", part(1)),
        ("RAM", part(2)),
    ];
    let mut grid = widgets::panel_card(p, 16.0)
        .w_full()
        .px(px(16.0))
        .pt(px(12.0))
        .pb(px(4.0))
        .flex()
        .flex_wrap();
    for (label, value) in facts {
        grid = grid.child(
            div()
                .w(gpui::relative(1.0 / 3.0))
                .pr(px(12.0))
                .pb(px(8.0))
                .child(widgets::eyebrow(label, p))
                .child(div().mt(px(4.0)).truncate().child(value)),
        );
    }

    let heading = |text: &'static str| {
        div()
            .text_size(px(16.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
    };
    let picked = view.shots.iter().filter(|shot| shot.picked).count();
    let count = if view.shots.is_empty() {
        "none kept".to_owned()
    } else if picked == 0 {
        format!("{} kept", view.shots.len())
    } else {
        format!("{picked} of {MOST} ticked")
    };
    let shots: AnyElement = if view.shots.is_empty() {
        widgets::panel_card(p, 16.0)
            .px(px(16.0))
            .py(px(12.0))
            .child(widgets::meta_text(
                "This session has no screenshots. The launcher takes them while a port runs; choose how often in Settings, Statistics.",
                p,
            ))
            .into_any_element()
    } else {
        let mut flow = div().flex().flex_wrap().gap(px(8.0));
        for (index, shot) in view.shots.iter().enumerate() {
            let caption = shot_caption(shot.at, index);
            flow = flow.child(
                div()
                    .id(SharedString::from(format!("share-shot-{index}")))
                    .role(gpui::Role::CheckBox)
                    .aria_label(caption.clone())
                    .cursor_pointer()
                    .relative()
                    .w(px(232.0))
                    .p(px(4.0))
                    .rounded(px(10.0))
                    .border_2()
                    .border_color(rgb(if shot.picked { p.accent } else { p.line }))
                    .bg(rgb(p.panel))
                    .hover(|style| style.border_color(rgb(p.muted)))
                    .child(
                        img(shot.path.clone())
                            .w_full()
                            .h(px(126.0))
                            .rounded(px(6.0))
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(
                        widgets::meta_text(caption, p)
                            .text_size(px(11.0))
                            .mt(px(4.0))
                            .mx(px(4.0))
                            .mb(px(4.0)),
                    )
                    .when(shot.picked, |card| {
                        card.child(
                            div()
                                .absolute()
                                .top(px(10.0))
                                .right(px(10.0))
                                .size(px(24.0))
                                .rounded(px(16.0))
                                .bg(rgb(p.accent))
                                .text_color(rgb(p.accent_text))
                                .font_weight(FontWeight::BOLD)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child("✓"),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let ok = this
                            .share_view
                            .as_mut()
                            .is_none_or(|view| toggle(&mut view.shots, index));
                        if !ok {
                            this.set_status(
                                "Five screenshots is the most a report carries.",
                                true,
                                cx,
                            );
                        }
                        cx.notify();
                    }))
                    .pad_focus(),
            );
        }
        flow.into_any_element()
    };

    let card = div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Share this session"),
        )
        .child(
            widgets::meta_text(
                format!("{} · {}", report.port_name, report.started_text),
                p,
            )
            .mt(px(4.0)),
        )
        .child(
            widgets::meta_text(
                format!("{} · build {}", report.duration_text, report.build),
                p,
            )
            .mt(px(4.0)),
        )
        .child(heading("What goes with it").mt(px(24.0)).mb(px(8.0)))
        .child(grid)
        .child(
            widgets::meta_text(
                "Anonymous only: port reports are sent under a random install id. No account, name, file path, save or game folder is sent, and anonymous sharing has to be on.",
                p,
            )
            .text_size(px(11.0))
            .mt(px(8.0)),
        )
        .child(
            div()
                .mt(px(24.0))
                .mb(px(4.0))
                .flex()
                .items_center()
                .justify_between()
                .child(heading("Screenshots"))
                .child(widgets::meta_text(count, p)),
        )
        .when(!view.shots.is_empty(), |card| {
            card.child(
                widgets::meta_text(
                    "Tick up to five. Only the ticked frames are sent; every screenshot stays on this PC.",
                    p,
                )
                .text_size(px(11.0))
                .mb(px(8.0)),
            )
        })
        .child(shots)
        .child(
            div()
                .mt(px(16.0))
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .child(
                    widgets::ghost_button_sized("share-cancel", "Cancel", p, 12.5, 12.0, 6.0)
                        .on_click(cx.listener(|this, _, _, cx| this.close_share(cx)))
                        .pad_focus(),
                )
                .child(app.primary_button_ext(
                    "share-send",
                    "Share report",
                    None,
                    p,
                    13.0,
                    16.0,
                    8.0,
                    Some(168.0),
                    super::actions::PrimaryAction::SendShare,
                    cx,
                )),
        );
    modal_backdrop_sized(p, card, 780.0).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_five_screenshots_can_be_ticked() {
        let mut shots: Vec<ShareShot> = (0..7)
            .map(|index| ShareShot {
                path: PathBuf::from(format!("{index}.png")),
                at: None,
                picked: false,
            })
            .collect();
        for index in 0..5 {
            assert!(toggle(&mut shots, index));
        }
        assert!(!toggle(&mut shots, 5), "a sixth is refused");
        assert!(toggle(&mut shots, 0), "unticking always works");
        assert!(toggle(&mut shots, 5));
        assert_eq!(shot_caption(Some(-1.0), 2), "Screenshot 3");
    }
}
