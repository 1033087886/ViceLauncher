//! The offer of a new ViceLauncher version: what changed, how big a step it is, the download, and
//! the restart into it. A major update fills the screen; a bug fix gets a small window.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, px, rgb, rgba, svg};
use serde_json::json;
use vl_services::updater::{self, AppUpdateInfo};

use super::app::LauncherApp;
use super::pad::PadFocusExt;
use super::palette::Palette;
use super::palette_extra::extra;
use super::widgets;

const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(super) const LEGACY_TASK: &str = "legacy-app";

#[derive(Debug, Default)]
pub struct UpdateScreen {
    pub open: bool,
    /// The finished download, waiting for the restart.
    pub ready: Option<PathBuf>,
    pub error: Option<String>,
}

impl LauncherApp {
    /// Shows the update that a check found.
    pub fn offer_app_update(&mut self) {
        if self.app_update.is_some() {
            self.update_screen.open = true;
            super::pad::reset_focus();
        }
    }

    /// What a finished check does with a newer version.
    pub(super) fn app_update_found(
        &mut self,
        info: AppUpdateInfo,
        asked: bool,
        cx: &mut Context<Self>,
    ) {
        if self
            .app_update
            .as_ref()
            .is_some_and(|known| known.version != info.version)
        {
            self.update_screen.ready = None;
        }
        self.app_update = Some(info.clone());
        self.update_screen.open |= asked;
        // The error screen recommends the update itself, and setup comes first.
        if !asked && (self.failure_view.is_some() || self.onboarding.is_some()) {
            return;
        }
        if self.snapshot.settings.boolean("autoUpdateApp", false)
            && updater::can_update_itself()
            && !info.asset_url.is_empty()
            // One that failed before waits for a click.
            && self.snapshot.settings.string("updateTried") != Some(info.version.as_str())
        {
            self.start_app_update_download(cx);
            return;
        }
        // The header keeps offering it; the screen comes by itself once a version.
        let seen = self.snapshot.settings.string("updateOffered") == Some(info.version.as_str());
        if asked || !seen {
            self.set_setting("updateOffered", json!(info.version), cx);
            self.offer_app_update();
        }
    }

    /// Why the launcher cannot restart right now.
    fn restart_blocked(&self) -> Option<&'static str> {
        if self.running_port_id().is_some() || vl_services::install::session_open() {
            Some("更新会重启 ViceLauncher。请先关闭正在运行的游戏。")
        } else if self.is_install_busy() || vl_services::install::any_installing() {
            Some(
                "更新会重启 ViceLauncher。请等待当前安装完成。",
            )
        } else {
            None
        }
    }

    /// The main button: download, restart, or the release page where neither works.
    pub fn update_screen_go(&mut self, cx: &mut Context<Self>) {
        let Some(info) = self.app_update.clone() else {
            self.close_update_screen(cx);
            return;
        };
        if self.tasks.contains_key("app-update") {
            return;
        }
        if !updater::can_update_itself() || info.asset_url.trim().is_empty() {
            self.open_release_page(&info.page_url, cx);
        } else if self.update_screen.ready.is_some() {
            self.apply_app_update(cx);
        } else {
            self.start_app_update_download(cx);
        }
    }

    fn open_release_page(&mut self, url: &str, cx: &mut Context<Self>) {
        self.update_screen.error = vl_platform::open_url(url)
            .err()
            .map(|error| format!("无法打开页面：{error}"));
        cx.notify();
    }

    pub fn start_app_update_download(&mut self, cx: &mut Context<Self>) {
        let Some(info) = self.app_update.clone() else {
            return;
        };
        if self.tasks.contains_key("app-update") {
            return;
        }
        self.update_screen.error = None;
        self.update_screen.ready = None;
        let settings = self.snapshot.settings.clone();
        let target = std::env::temp_dir().join(if info.asset_name.trim().is_empty() {
            "ViceLauncher-Setup.exe"
        } else {
            info.asset_name.trim()
        });
        self.start_task(
            "app-update",
            format!("正在下载 ViceLauncher {}", info.version),
            None,
            vl_services::progress::RefreshKind::None,
            cx,
            move |reporter| {
                updater::download_app_update(&info, &target, &settings, reporter)
                    .map(|path| path.to_string_lossy().into_owned())
            },
        );
    }

    /// The download ended: `message` is the file, or what went wrong.
    pub(super) fn app_update_downloaded(
        &mut self,
        ok: bool,
        message: String,
        cx: &mut Context<Self>,
    ) {
        if ok {
            self.update_screen.ready = Some(PathBuf::from(message));
            let wanted =
                self.update_screen.open || self.snapshot.settings.boolean("autoUpdateApp", false);
            if wanted && self.restart_blocked().is_none() {
                self.apply_app_update(cx);
            } else if !self.update_screen.open {
                self.toast(
                    "ViceLauncher 更新已就绪。可随时从顶部栏重启以完成更新。",
                    None,
                    cx,
                );
            }
        } else {
            self.update_screen.error = Some(format!("下载失败：{message}"));
            if !self.update_screen.open {
                self.toast("无法下载 ViceLauncher 更新。", None, cx);
            }
        }
        cx.notify();
    }

    fn apply_app_update(&mut self, cx: &mut Context<Self>) {
        if self.restart_blocked().is_some() {
            cx.notify();
            return;
        }
        let Some(path) = self.update_screen.ready.take() else {
            return;
        };
        if let Some(info) = &self.app_update {
            let version = json!(info.version);
            self.set_setting("updateTried", version, cx);
            self.set_setting("updateFailed", json!(""), cx);
        }
        match updater::apply_and_restart(&path) {
            Ok(updater::Applied::Restarting) => self.quit(cx),
            Ok(updater::Applied::NextStart) => {
                self.app_update = None;
                self.update_screen.open = false;
                self.show_info(
                    "更新已安装",
                    "关闭并重新打开 ViceLauncher 即可使用新版本。",
                );
            }
            Err(error) => {
                self.update_screen.open = true;
                self.update_screen.error = Some(format!("无法启动更新：{error}"));
            }
        }
        cx.notify();
    }

    /// Asks before the older client replaces this one.
    pub(super) fn ask_revert_to_legacy(&mut self, cx: &mut Context<Self>) {
        let old = updater::LEGACY_VERSION;
        let how = if updater::can_update_itself() {
            "启动器将自动下载、校验并安装旧版，随后自动打开。"
        } else {
            "当前副本无法自动替换自身，将打开旧版下载页面。"
        };
        self.queue_dialog(super::actions::DialogState::confirm(
            "确定要回退到旧版吗？",
            format!(
                "ViceLauncher {old} 是使用 Rust 重写前的版本。{how}\n\n回退后会保留移植版、存档、模组和主要设置。旧版不支持手柄配置、画质预设和存档同步等新版功能。\n\n如需恢复，请在 {old} 中手动安装最新版本。回退后会关闭启动器自动更新，以免自动升回新版。"
            ),
            "回退到旧版",
            true,
            super::actions::DialogAction::RevertToLegacy,
        ));
        cx.notify();
    }

    pub(super) fn revert_to_legacy(&mut self, cx: &mut Context<Self>) {
        if !updater::can_update_itself() {
            if let Err(error) = vl_platform::open_url(&updater::legacy_page()) {
                self.show_info("无法打开页面", error);
            }
            return;
        }
        if self.restart_blocked().is_some() {
            self.legacy_blocked();
            return;
        }
        if self.tasks.contains_key(LEGACY_TASK) || self.tasks.contains_key("app-update") {
            return;
        }
        let settings = self.snapshot.settings.clone();
        self.start_task(
            LEGACY_TASK,
            format!("正在下载 ViceLauncher {}", updater::LEGACY_VERSION),
            None,
            vl_services::progress::RefreshKind::None,
            cx,
            move |reporter| {
                let info = updater::legacy_release(&settings)?;
                let target = std::env::temp_dir().join(info.asset_name.trim());
                updater::download_app_update(&info, &target, &settings, reporter)
                    .map(|path| path.to_string_lossy().into_owned())
            },
        );
    }

    fn legacy_blocked(&mut self) {
        self.show_info(
            "暂时无法回退",
            "游戏或安装任务正在运行。请等待任务结束，再点击“回退到旧版”。",
        );
    }

    /// The older client is here, or `message` says why not.
    pub(super) fn legacy_downloaded(&mut self, ok: bool, message: String, cx: &mut Context<Self>) {
        if !ok {
            self.show_info("未能更改 ViceLauncher 版本", message);
        } else if self.restart_blocked().is_some() {
            self.legacy_blocked();
        } else {
            // Left on, the older client would install this version again right away.
            let auto = self.snapshot.settings.boolean("autoUpdateApp", false);
            self.set_setting("autoUpdateApp", json!(false), cx);
            match updater::apply_and_restart(std::path::Path::new(&message)) {
                Ok(updater::Applied::Restarting) => self.quit(cx),
                Ok(updater::Applied::NextStart) => self.show_info(
                    "已安装旧版",
                    "关闭并重新打开 ViceLauncher 即可使用旧版。",
                ),
                Err(error) => {
                    self.set_setting("autoUpdateApp", json!(auto), cx);
                    self.show_info("未能更改 ViceLauncher 版本", error);
                }
            }
        }
        cx.notify();
    }

    /// Says after the restart how the update went.
    pub(super) fn report_last_update(&mut self, cx: &mut Context<Self>) {
        let Some(tried) = self
            .snapshot
            .settings
            .string("updateTried")
            .map(str::to_owned)
        else {
            return;
        };
        if updater::version_newer(&tried, VERSION) {
            // Kept, so that an automatic update does not fail again at every start.
            if self.snapshot.settings.string("updateFailed") != Some(tried.as_str()) {
                self.set_setting("updateFailed", json!(tried), cx);
                self.toast(
                    format!("更新到 {tried} 的操作未完成，当前版本仍为 {VERSION}。可以从顶部栏重试。"),
                    None,
                    cx,
                );
            }
        } else if !tried.is_empty() {
            self.set_setting("updateTried", json!(""), cx);
            self.toast(format!("ViceLauncher 已更新至 {VERSION}。"), None, cx);
        }
    }

    pub fn close_update_screen(&mut self, cx: &mut Context<Self>) {
        self.update_screen.open = false;
        super::pad::reset_focus();
        cx.notify();
    }
}

pub fn render(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(info) = app.app_update.clone() else {
        return div().into_any_element();
    };
    let major = updater::is_major_update(&info.version, VERSION);
    let task = app.tasks.get("app-update");
    let blocked = app.restart_blocked();
    let ready = app.update_screen.ready.is_some();
    let itself = updater::can_update_itself() && !info.asset_url.trim().is_empty();

    let (kind, icon, about) = if major {
        (
            "重大更新",
            "icons/star.svg",
            "包含新功能和较大改动。移植版、存档、模组和设置都会保留。",
        )
    } else {
        (
            "修复更新",
            "icons/wrench.svg",
            "包含问题修复和小幅改进。移植版、存档、模组和设置都会保留。",
        )
    };
    let label = |text: String| {
        div()
            .text_size(px(11.0))
            .text_color(rgb(p.muted))
            .child(text)
    };
    let mut side = div()
        .id("update-side")
        .flex_none()
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(if major { 16.0 } else { 8.0 }))
        .when(major, |side| {
            side.w(px(330.0))
                .h_full()
                .overflow_y_scroll()
                .bg(rgb(p.panel))
                .border_r_1()
                .border_color(rgb(p.line))
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    svg()
                        .path(icon)
                        .size(px(16.0))
                        .text_color(rgb(widgets::chart_ink(p))),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(kind),
                ),
        )
        .child(
            div()
                .text_size(px(if major { 32.0 } else { 24.0 }))
                .line_height(px(if major { 38.0 } else { 30.0 }))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.text))
                .child(format!(
                    "ViceLauncher {}",
                    info.version.trim_start_matches(['v', 'V'])
                )),
        )
        .child(label(format!("当前版本为 {VERSION}。")))
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(rgb(p.text))
                .child(about),
        );
    if itself && info.size > 0 && task.is_none() && !ready {
        side = side.child(label(format!(
            "需下载 {:.0} MB，安装前将校验文件。",
            info.size as f64 / 1_048_576.0
        )));
    }
    if let Some(task) = task {
        side = side.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(widgets::progress_track(
                    SharedString::from("update-progress"),
                    task.percent,
                    6.0,
                    extra(p.id).progress,
                    p,
                ))
                .child(label(task.detail.clone()))
                .child(label(
                    "下载完成后 ViceLauncher 将自动重启。".to_owned(),
                )),
        );
    } else if let Some(why) = blocked.filter(|_| itself) {
        side = side.child(label(why.to_owned()));
    }
    if let Some(error) = &app.update_screen.error {
        side = side.child(
            div()
                .flex()
                .gap(px(8.0))
                .child(
                    svg()
                        .path("icons/alert.svg")
                        .flex_none()
                        .size(px(14.0))
                        .text_color(rgb(p.warn)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .line_height(px(16.0))
                        .text_color(rgb(p.text))
                        .child(error.clone()),
                ),
        );
    }
    let mut buttons = div()
        .flex()
        .gap(px(8.0))
        .map(|row| if major { row.flex_col() } else { row });
    if task.is_none() {
        let text = if !itself {
            "打开下载页面"
        } else if ready {
            "重启并更新"
        } else if app.update_screen.error.is_some() {
            "重试"
        } else {
            "立即更新"
        };
        let button = widgets::action_button("update-go", Some("icons/download.svg"), text, true, p);
        buttons = buttons.child(if itself && blocked.is_some() {
            widgets::disabled(button).into_any_element()
        } else {
            button
                .on_click(cx.listener(|this, _, _, cx| this.update_screen_go(cx)))
                .pad_focus()
                .into_any_element()
        });
    }
    buttons = buttons.child(
        widgets::action_button(
            "update-later",
            None,
            if task.is_some() {
                "继续使用 ViceLauncher"
            } else {
                "稍后"
            },
            false,
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| this.close_update_screen(cx)))
        .pad_focus(),
    );

    let notes = if info.notes.trim().is_empty() {
        "此版本未提供更新说明。"
    } else {
        info.notes.as_str()
    };
    if !major {
        let card = div()
            .w(px(520.0))
            .max_w(gpui::relative(0.94))
            .max_h(gpui::relative(0.8))
            .flex()
            .flex_col()
            .rounded(px(16.0))
            .bg(rgb(p.window))
            .map(|card| widgets::floating(card, p))
            .overflow_hidden()
            .child(side)
            .child(
                div()
                    .id("update-notes")
                    .flex_initial()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(24.0))
                    .child(super::whats_new::markdown_body(notes, p)),
            )
            .child(buttons.flex_none().p(px(24.0)));
        return div()
            .id("update-screen")
            .occlude()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000080))
            .child(card)
            .into_any_element();
    }
    let side = side.child(div().flex_1()).child(buttons);
    let page_url = info.page_url.clone();
    let main = div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .px(px(24.0))
                .pt(px(24.0))
                .pb(px(12.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child("更新内容"),
                )
                .when(!page_url.is_empty(), |row| {
                    row.child(
                        widgets::ghost_button_sized(
                            "update-page",
                            "发布页面",
                            p,
                            12.5,
                            12.0,
                            6.0,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_release_page(&page_url, cx);
                        }))
                        .pad_focus(),
                    )
                }),
        )
        .child(
            div()
                .id("update-notes")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .px(px(24.0))
                .pb(px(24.0))
                .child(
                    div()
                        .max_w(px(820.0))
                        .child(super::whats_new::markdown_body(notes, p)),
                ),
        );

    div()
        .id("update-screen")
        .occlude()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .bg(rgb(p.window))
        .child(side)
        .child(main)
        .into_any_element()
}
