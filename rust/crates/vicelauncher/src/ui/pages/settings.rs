use super::super::pad::PadFocusExt;
use gpui::prelude::*;

use gpui::{
    AnimationExt as _, AnyElement, Context, Div, FontWeight, Role, SharedString, Stateful, Window,
    div, px, rgb, svg,
};
use serde_json::{Value, json};

use super::super::actions::{DialogAction, DialogState, SearchTarget};
use super::super::app::LauncherApp;
use super::super::art;
use super::super::dropdown;
use super::super::palette::{Palette, THEME_OPTIONS, palette};
use super::super::quick_find::{find_settings, icon_tile};
use super::super::state::SettingsPage;
use super::super::widgets::{self, Tone};
use vl_core::theme::normalize_theme;

fn clickable(
    id: &'static str,
    child: impl gpui::IntoElement,
    cx: &mut Context<LauncherApp>,
    f: impl Fn(&mut LauncherApp, &mut Window, &mut Context<LauncherApp>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .cursor_pointer()
        .hover(|style| style.opacity(0.88))
        .child(child)
        .on_click(cx.listener(move |this, _, window, cx| {
            f(this, window, cx);
            cx.notify();
        }))
        .pad_focus()
}

fn help(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(11.0))
        .line_height(px(16.0))
        .text_color(rgb(p.muted))
        .child(text.into())
}

fn card(p: &Palette) -> Div {
    widgets::panel_card(p, 16.0).p(px(16.0)).flex().flex_col()
}

fn card_title(title: &'static str, p: &Palette) -> Div {
    div()
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(p.text))
        .child(title)
}

fn toggle_row(
    key: &'static str,
    label: impl Into<SharedString>,
    desc: &'static str,
    on: bool,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> gpui::Stateful<Div> {
    let mut text_col = div().flex_1().min_w(px(0.0)).flex().flex_col().child(
        div()
            .text_size(px(13.0))
            .text_color(rgb(p.text))
            .child(label.into()),
    );
    if !desc.is_empty() {
        text_col = text_col.child(
            div()
                .mt(px(4.0))
                .max_w(px(560.0))
                .text_size(px(11.0))
                .line_height(px(16.0))
                .text_color(rgb(p.muted))
                .child(desc),
        );
    }
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .px(px(12.0))
        .mx(px(-12.0))
        .py(px(8.0))
        .rounded(px(10.0))
        .child(text_col)
        .child(widgets::switch(
            SharedString::from(format!("setting-{key}")),
            on,
            p,
        ))
        .id(SharedString::from(format!("toggle-{key}")))
        .role(Role::Button)
        .aria_label(match key {
            "minimiseOnLaunch" => "移植版启动后最小化启动器",
            "homeReturns" => "长按 HOME 键 5 秒，从游戏切换回启动器",
            "showConsole" => "启用控制台窗口",
            "useMirrors" => "当 GitHub 不再提供移植版时使用镜像",
            "notifyNewPorts" => "有新移植版时通知我",
            "keepInTray" => "关闭窗口后仍在系统托盘运行",
            "shareData" => "与 Vice Board 分享匿名统计数据和评价",
            "reduceMotion" => "减少动态效果",
            "highContrast" => "高对比度",
            "colorBlindStatus" => "色觉障碍友好配色",
            "boldText" => "粗体文字",
            "reduceEffects" => "减少背景效果",
            "christmasDecorations" => "圣诞装饰",
            "checkOnStart" => "启动时检查更新",
            "virusCheck" => "对每个下载文件进行病毒扫描",
            "autoUpdatePorts" => "自动更新已安装的移植版",
            "autoUpdateApp" => "自动安装 ViceLauncher 更新",
            "autoSaveBackups" => "自动备份存档",
            "autoSaveBefore" => "每次开始游戏前",
            "autoSaveAfter" => "每次结束游戏后",
            "sessionReports" => "保留每次游戏的运行报告",
            "sessionSystem" => "游戏期间采集 CPU、内存和显存使用情况",
            "sessionScreenshots" => "移植版运行期间自动截图",
            "proxyEnabled" => "为启动器的 HTTP 和 HTTPS 流量使用代理",
            "mcpEnabled" => {
                "允许 Claude / OpenCode 通过本地 MCP 服务器控制 ViceLauncher"
            }
            "controllerUiNavigation" => "允许使用手柄操作启动器",
            other => other,
        })
        .cursor_pointer()
        .hover(|style| style.bg(rgb(p.panel2)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_setting(key, cx);
        }))
        .pad_focus()
}

fn path_box(path: String, p: &Palette) -> Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(6.0))
        .bg(rgb(p.play_card))
        .border_1()
        .border_color(rgb(p.line))
        .font_family(super::super::fonts::mono())
        .text_size(px(11.0))
        .text_color(rgb(p.muted))
        .truncate()
        .child(path)
}

fn folder_row(
    label: &'static str,
    path: String,
    note: &'static str,
    actions: Option<AnyElement>,
    p: &Palette,
) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(path_box(path, p));
    if let Some(actions) = actions {
        row = row.child(actions);
    }
    div()
        .flex()
        .flex_col()
        .mb(px(12.0))
        .child(
            div()
                .mb(px(4.0))
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.muted))
                .child(label),
        )
        .child(row)
        .child(div().mt(px(4.0)).child(help(note, p)))
}

fn dependency_report() -> String {
    let mut lines = Vec::new();
    for (name, program, args) in [
        ("Git", "git", ["--version"].as_slice()),
        ("Rust", "rustc", ["--version"].as_slice()),
        ("Cargo", "cargo", ["--version"].as_slice()),
    ] {
        let output = vl_platform::command(program).args(args).output();
        match output {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                lines.push(format!("✓ {name}：{text}"));
            }
            _ => lines.push(format!("✗ {name}：在 PATH 中未找到")),
        }
    }
    if cfg!(target_os = "windows") {
        lines
            .push("安装时如需 Visual C++ 运行库，启动器会自动检查。".to_owned());
        lines.push(
            "\nGit 来自 git-scm.com/download/win，Rust 来自 rustup.rs，Microsoft Visual C++ 运行库来自 aka.ms/vs/17/release/vc_redist.x64.exe。\n点击上方的“安装”即可一键配置。"
                .to_owned(),
        );
    }
    lines.join("\n")
}

fn hw_row(label: &'static str, value: String, p: &Palette) -> Div {
    div()
        .flex()
        .items_start()
        .py(px(2.0))
        .child(
            div()
                .w(px(108.0))
                .flex_none()
                .text_size(px(11.0))
                .text_color(rgb(p.muted))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(13.0))
                .text_color(rgb(p.text))
                .child(value),
        )
}

pub(crate) fn theme_card(
    id: &'static str,
    name: &'static str,
    selected: bool,
    system_dark: bool,
    width: f32,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let preview = palette(id, system_dark);
    let pref = id.to_owned();
    let mut card = div()
        .id(SharedString::from(format!("theme-{id}")))
        .role(Role::Button)
        .aria_label(name)
        .cursor_pointer()
        .relative()
        .w(px(width))
        .flex()
        .flex_col()
        .rounded(px(10.0))
        .overflow_hidden()
        .bg(rgb(p.play_card))
        .border_1()
        .border_color(if selected { rgb(p.accent) } else { rgb(p.line) })
        .hover(|style| style.border_color(rgb(p.muted)))
        .active(|style| style.opacity(0.85))
        .child(
            div()
                .w_full()
                .h(px(62.0))
                .rounded_t(px(9.0))
                .bg(rgb(preview.window))
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(div().size(px(8.0)).rounded(px(2.0)).bg(rgb(preview.accent)))
                        .child(
                            div()
                                .w(px(26.0))
                                .h(px(4.0))
                                .rounded(px(2.0))
                                .bg(rgb(preview.text))
                                .opacity(0.75),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h(px(4.0))
                                .rounded(px(2.0))
                                .bg(rgb(preview.panel)),
                        )
                        .child(
                            div()
                                .w(px(14.0))
                                .h(px(4.0))
                                .rounded(px(2.0))
                                .bg(rgb(preview.muted))
                                .opacity(0.7),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .gap(px(4.0))
                        .child(
                            div()
                                .w(px(34.0))
                                .h_full()
                                .rounded(px(6.0))
                                .bg(rgb(preview.panel))
                                .border_1()
                                .border_color(rgb(preview.line)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(14.0))
                                        .rounded(px(6.0))
                                        .bg(rgb(preview.panel2))
                                        .border_1()
                                        .border_color(rgb(preview.line)),
                                )
                                .child(
                                    div()
                                        .w(px(34.0))
                                        .h(px(4.0))
                                        .rounded(px(2.0))
                                        .bg(rgb(preview.accent)),
                                )
                                .child(
                                    div()
                                        .w(px(22.0))
                                        .h(px(4.0))
                                        .rounded(px(2.0))
                                        .bg(rgb(preview.line)),
                                ),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(12.0))
                .py(px(8.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(name),
                ),
        );
    if selected {
        card = card.child(
            div()
                .absolute()
                .top(px(6.0))
                .right(px(6.0))
                .size(px(16.0))
                .rounded(px(99.0))
                .bg(rgb(p.accent))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path("icons/check.svg")
                        .size(px(10.0))
                        .text_color(rgb(p.accent_text)),
                ),
        );
    }
    card.on_click(cx.listener(move |this, _, _, cx| {
        let theme = normalize_theme(&pref);
        this.set_setting("theme", Value::String(theme.to_owned()), cx);
        cx.notify();
    }))
    .pad_focus_ring(10.0)
}

fn page_general(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let settings = &app.snapshot.settings;
    let local_root = &app.snapshot.local_root;
    let game = settings.game_folder().unwrap_or("未设置").to_owned();
    let ports = app.ports.workspace.display().to_string();
    let output = settings
        .string("outputFolder")
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| local_root.join("output").display().to_string());
    let cache = settings
        .string("cacheFolder")
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or("使用移植版默认位置")
        .to_owned();
    let start_ports = settings
        .string("startTab")
        .is_some_and(|tab| tab.eq_ignore_ascii_case("ports"));
    let share = settings.raw("shareData").and_then(|value| value.as_bool()) == Some(true);

    let folders = card(p)
        .child(card_title("文件夹", p))
        .child(div().h(px(10.0)))
        .child(folder_row(
            "游戏文件夹",
            game,
            "启动器仅读取 GTA VI 文件夹，不会修改游戏文件。",
            Some(
                div()
                    .child(
                        widgets::secondary_button_sized(
                            "set-game-folder",
                            "更改",
                            p,
                            11.5,
                            12.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let start = this.snapshot.settings.game_folder().map(str::to_owned);
                            this.pick_folder_then(
                                "选择 GTA VI 游戏文件夹",
                                start,
                                cx,
                                move |this, folder, cx| {
                            if !folder.is_dir() {
                                this.show_info("请选择游戏文件夹", "该文件夹不存在。");
                                cx.notify();
                                return;
                            }
                            if is_drive_root(&folder) {
                                this.show_info(
                                    "请选择游戏文件夹",
                                    "请选择包含游戏文件的文件夹，不能直接选择驱动器根目录。",
                                );
                                cx.notify();
                                return;
                            }
                            let folder_text = folder
                                .to_string_lossy()
                                .trim_end_matches(['\\', '/'])
                                .to_owned();
                            let root = this.snapshot.local_root.clone();
                            let old_settings = this.snapshot.settings.clone();
                            let _ = vl_services::store::set_setting(
                                &root,
                                "gameFolder",
                                Value::String(folder_text.clone()),
                            );
                            let _ = vl_services::store::set_setting(
                                &root,
                                "workspaceRoot",
                                Value::Null,
                            );
                            // Every stored state holds absolute paths from the old folder: an install no longer matches.
                            let row_ids: Vec<String> = this
                                .ports
                                .rows
                                .iter()
                                .map(|row| row.id.clone())
                                .collect();
                            for id in row_ids {
                                let state_path = vl_services::store::state_path(
                                    &root,
                                    &old_settings,
                                    &id,
                                );
                                if !state_path.is_file()
                                    || vl_services::store::own_copy(&old_settings, &id).is_some()
                                {
                                    continue;
                                }
                                let state =
                                    vl_services::store::load_state(&root, &old_settings, &id);
                                let same = state
                                    .get("gameRoot")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .map(|text| text.trim_end_matches(['\\', '/']))
                                    .is_some_and(|text| {
                                        text.eq_ignore_ascii_case(&folder_text)
                                    });
                                if !same {
                                    let _ = vl_services::store::update_state(
                                        &root,
                                        &old_settings,
                                        &id,
                                        &[
                                            ("phase", Value::String("NotInstalled".to_owned())),
                                            ("lastError", Value::Null),
                                            ("exe", Value::Null),
                                            ("workDir", Value::Null),
                                            ("gameRoot", Value::Null),
                                            ("snapshot", serde_json::json!([])),
                                        ],
                                    );
                                }
                            }
                            this.snapshot.settings = vl_services::store::load_settings(&root);
                            vl_services::own_ports::restore(
                                &root,
                                &this.snapshot.settings,
                                &this.snapshot.catalog,
                            );
                            this.reload_ports();
                            this.set_status(format!("游戏文件夹已设为 {}", folder.display()), true, cx);
                                },
                            );
                        })).pad_focus(),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(folder_row(
            "移植版文件夹",
            ports,
            "移植版将安装在此处。该文件夹须与游戏位于同一驱动器。启动器仅读取游戏文件。",
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        widgets::secondary_button_sized(
                            "set-ports-folder",
                            "更改",
                            p,
                            11.5,
                            12.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let start = Some(this.ports.workspace.to_string_lossy().to_string());
                            this.pick_folder_then(
                                "选择移植版文件夹",
                                start,
                                cx,
                                move |this, folder, cx| {
                            let game_folder: Option<std::path::PathBuf> = this
                                .snapshot
                                .settings
                                .game_folder()
                                .map(vl_services::store::expand_env)
                                .map(std::path::PathBuf::from);
                            if let Some(game) = game_folder.as_deref()
                                && !same_volume(&folder, game)
                            {
                                this.show_info(
                                    "移植版文件夹",
                                    "移植版文件通过硬链接关联游戏文件，因此两个文件夹须在同一驱动器上。",
                                );
                                cx.notify();
                                return;
                            }
                            let volume_root = volume_root_of(&folder);
                            match vl_core::paths::validate_workspace(
                                &folder,
                                game_folder.as_deref(),
                                &volume_root,
                            ) {
                                Ok(()) => {
                                    this.set_setting(
                                        "workspaceRoot",
                                        Value::String(folder.to_string_lossy().to_string()),
                                        cx,
                                    );
                                    this.reload_ports();
                                    this.set_status(format!("移植版文件夹已设为 {}", folder.display()), true, cx);
                                }
                                Err(error) => {
                                    this.show_info("该文件夹无法用于安装移植版", error.to_string());
                                    cx.notify();
                                }
                            }
                                },
                            );
                        })).pad_focus(),
                    )
                    .child(
                        widgets::ghost_button_sized(
                            "open-ports-folder",
                            "打开",
                            p,
                            11.5,
                            10.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let dir = this.ports.workspace.clone();
                            let _ = std::fs::create_dir_all(&dir);
                            match vl_platform::open_path(&dir) {
                                Ok(()) => this.set_status(format!("已打开 {}", dir.display()), true, cx),
                                Err(error) => {
                                    this.show_info("无法打开移植版文件夹", error);
                                    cx.notify();
                                }
                            }
                        })).pad_focus(),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(folder_row(
            "输出文件夹",
            output,
            "运行报告、导出的存档和共享存档会保存在这里。",
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        widgets::secondary_button_sized(
                            "set-output-folder",
                            "更改",
                            p,
                            11.5,
                            12.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let start = Some(vl_services::store::output_root(
                                &this.snapshot.local_root,
                                &this.snapshot.settings,
                            )
                            .to_string_lossy()
                            .to_string());
                            this.pick_folder_then(
                                "选择输出文件夹",
                                start,
                                cx,
                                move |this, folder, cx| {
                            let old_root = vl_services::store::output_root(
                                &this.snapshot.local_root,
                                &this.snapshot.settings,
                            );
                            if let Err(error) = vl_services::saves_ops::move_shared(&old_root, &folder) {
                                this.show_info("已保留原输出文件夹", format!("无法移动共享存档。{error}"));
                                cx.notify();
                                return;
                            }
                            this.set_setting(
                                "outputFolder",
                                Value::String(folder.to_string_lossy().to_string()),
                                cx,
                            );
                            this.set_status(format!("输出文件夹已设为 {}", folder.display()), true, cx);
                                },
                            );
                        })).pad_focus(),
                    )
                    .child(
                        widgets::ghost_button_sized(
                            "open-output-folder",
                            "打开",
                            p,
                            11.5,
                            10.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let dir = vl_services::store::output_root(
                                &this.snapshot.local_root,
                                &this.snapshot.settings,
                            );
                            let _ = std::fs::create_dir_all(&dir);
                            match vl_platform::open_path(&dir) {
                                Ok(()) => this.set_status(format!("已打开 {}", dir.display()), true, cx),
                                Err(error) => {
                                    this.show_info("无法打开输出文件夹", error);
                                    cx.notify();
                                }
                            }
                        })).pad_focus(),
                    )
                    .into_any_element(),
            ),
            p,
        ))
        .child(folder_row(
            "缓存文件夹",
            cache,
            "存放移植版的着色器、管线和图像缓存。留空可使用各移植版的默认位置。",
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        widgets::secondary_button_sized(
                            "set-cache-folder",
                            "更改",
                            p,
                            11.5,
                            12.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let start = this
                                .snapshot
                                .settings
                                .string("cacheFolder")
                                .map(str::to_owned);
                            this.pick_folder_then(
                                "选择移植版缓存文件夹",
                                start,
                                cx,
                                move |this, folder, cx| {
                            this.set_setting(
                                "cacheFolder",
                                Value::String(folder.to_string_lossy().to_string()),
                                cx,
                            );
                            this.set_status(format!("缓存文件夹已设为 {}", folder.display()), true, cx);
                                },
                            );
                        })).pad_focus(),
                    )
                    .child(
                        widgets::ghost_button_sized(
                            "reset-cache-folder",
                            "默认",
                            p,
                            11.5,
                            10.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_setting("cacheFolder", Value::Null, cx);
                            this.set_status("缓存文件夹已恢复为移植版默认位置", true, cx);
                        })).pad_focus(),
                    )
                    .child(
                        widgets::ghost_button_sized(
                            "open-cache-folder",
                            "打开",
                            p,
                            11.5,
                            10.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let dir = this
                                .snapshot
                                .settings
                                .string("cacheFolder")
                                .map(str::trim)
                                .filter(|text| !text.is_empty())
                                .map(std::path::PathBuf::from);
                            match dir {
                                Some(dir) => {
                                    let _ = std::fs::create_dir_all(&dir);
                                    match vl_platform::open_path(&dir) {
                                        Ok(()) => this.set_status(format!("已打开 {}", dir.display()), true, cx),
                                        Err(error) => {
                                            this.show_info("无法打开缓存文件夹", error);
                                            cx.notify();
                                        }
                                    }
                                }
                                None => {
                                    this.show_info("当前使用移植版默认缓存位置", "如需将着色器和管线缓存集中存放，请先设置缓存文件夹。");
                                    cx.notify();
                                }
                            }
                        })).pad_focus(),
                    )
                    .into_any_element(),
            ),
            p,
        ));

    let opens_on = card(p)
        .child(card_title("启动时打开", p))
        .child(div().h(px(10.0)))
        .child(
            super::segments(
                "start-tab",
                &[("开始游戏", !start_ports), ("移植版", start_ports)],
                p,
                cx,
                |this, index, cx| {
                    this.set_setting("startTab", json!(["play", "ports"][index.min(1)]), cx)
                },
            )
            .self_start(),
        )
        .child(div().mt(px(8.0)).child(help(
            "“开始游戏”显示上次使用或推荐的移植版。“移植版”直接打开版本列表。",
            p,
        )));

    let port_starts = card(p)
        .child(card_title("移植版启动时", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "minimiseOnLaunch",
            "移植版启动后最小化启动器",
            "启动器会让游戏保持在前台，控制台和手柄仍可正常使用。",
            settings.boolean("minimiseOnLaunch", true),
            p,
            cx,
        ))
        .child(toggle_row(
            "homeReturns",
            "长按 HOME 键 5 秒，从游戏切换回启动器",
            "使用 Switch 手柄的 HOME 键、Xbox 键或 PS 键。长按后，游戏将最小化并在后台运行，ViceLauncher 回到前台。再次长按可返回游戏。Steam 游戏模式下不可用。",
            settings.boolean("homeReturns", true),
            p,
            cx,
        ))
        .child(toggle_row(
            "showConsole",
            "启用控制台窗口",
            "运行移植版时打开实时输出和性能窗口。关闭后将完全停用控制台，“工具”中的控制台按钮也会停用。",
            settings.boolean("showConsole", true),
            p,
            cx,
        ))
        .child(toggle_row(
            "notifyNewPorts",
            "有新移植版时通知我",
            "每个新移植版都会在窗口角落显示提示。遇到适合这台电脑的版本时，还会发送桌面通知。",
            settings.boolean("notifyNewPorts", true),
            p,
            cx,
        ))
        .when(vl_platform::desktop::SUPPORTS_TRAY, |this| {
            this.child(toggle_row(
                "keepInTray",
                "关闭窗口后仍在系统托盘运行",
                "关闭窗口后仍会检查更新。可通过托盘图标重新打开或退出启动器。",
                settings.boolean("keepInTray", false),
                p,
                cx,
            ))
        });

    let controller = card(p)
        .child(card_title("手柄", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "controllerUiNavigation",
            "允许使用手柄操作启动器",
            "关闭后仍可用手柄玩游戏并在“手柄”页查看实时反馈，但按键、摇杆和扳机不再控制启动器的焦点和点击操作。",
            settings.boolean("controllerUiNavigation", true),
            p,
            cx,
        ));

    let screen = match settings.string("bigScreen") {
        Some("on") => "on",
        Some("off") => "off",
        _ => "auto",
    };
    let screens = super::segments(
        "big-screen",
        &[
            ("仅 Steam 游戏模式", screen == "auto"),
            ("始终", screen == "on"),
            ("从不", screen == "off"),
        ],
        p,
        cx,
        |this, index, cx| this.choose_big_screen(["auto", "on", "off"][index.min(2)], cx),
    )
    .self_start();
    let in_steam = app.steam.has(None);
    let steam = card(p)
        .child(card_title("Steam 和 Steam Deck", p))
        .child(
            div()
                .mt(px(8.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    widgets::secondary_icon_button_sized(
                        "settings-steam",
                        if in_steam {
                            "icons/check.svg"
                        } else {
                            "icons/plus.svg"
                        },
                        if in_steam {
                            "从 Steam 移除 ViceLauncher"
                        } else {
                            "将 ViceLauncher 添加到 Steam"
                        },
                        p,
                        12.5,
                        12.0,
                        6.0,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_steam(None, cx)))
                    .pad_focus(),
                )
                .child(div().flex_1().min_w(px(0.0)).child(help(
                    "可从 Steam 库或游戏模式启动。每个已安装的移植版在“移植版”页面都有独立按钮。",
                    p,
                ))),
        )
        .child(
            div()
                .mt(px(16.0))
                .mb(px(4.0))
                .text_size(px(13.0))
                .text_color(rgb(p.text))
                .child("全屏"),
        )
        .child(screens)
        .child(div().mt(px(8.0)).child(help(
            if cfg!(target_os = "linux") {
                "全屏时会放大文字和按钮，下次启动生效。"
            } else {
                "游戏模式是 Steam 自带的全屏界面，也称为“大屏幕模式”。"
            },
            p,
        )));

    let privacy = card(p)
        .child(card_title("隐私", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "shareData",
                    "与 Vice Board 分享匿名统计数据和评价",
            "分享 CPU、内存、显卡、移植版、运行表现及已启用的目录内模组。不含姓名、账号或地址。详情见 Vice Board 隐私页面。",
            share,
            p, cx,
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(folders)
        .child(opens_on)
        .child(port_starts)
        .child(steam)
        .child(controller)
        .child(privacy)
}

fn page_appearance(
    app: &LauncherApp,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
    system_dark: bool,
) -> Div {
    let current = normalize_theme(&app.shell.theme_pref);
    let mut cards = div().flex().flex_wrap().gap(px(8.0)).pt(px(4.0));
    for (id, name) in THEME_OPTIONS {
        let selected = current == id;
        cards = cards.child(theme_card(id, name, selected, system_dark, 190.0, p, cx));
    }
    let theme = card(p)
        .child(card_title("主题", p))
        .child(cards)
        .child(div().mt(px(8.0)).child(help(
            "选择“跟随系统”后，主题会随桌面切换深色和浅色。",
            p,
        )));

    let in_season = vl_services::festive::in_season_today();
    let winter = card(p)
        .child(card_title("冬季装饰", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "christmasDecorations",
                    "圣诞装饰",
            "显示圣诞帽、彩灯和雪花。1 月 2 日自动关闭，11 月 15 日重新显示此选项。",
            app.snapshot.settings.christmas_decorations(),
            p, cx,
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(theme)
        .when(in_season, |this| this.child(winter))
}

fn page_accessibility(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let settings = &app.snapshot.settings;
    let motion = card(p)
        .child(card_title("动效", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "reduceMotion",
            "减少动态效果",
            "关闭整个启动器的过渡动画、回弹效果和装饰性动效。",
            settings.reduce_motion(),
            p,
            cx,
        ));
    let vision = card(p)
        .child(card_title("视觉", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "highContrast",
            "高对比度",
            "增强边框和辅助文字的对比度，隐藏页面背景的彩色光晕。",
            settings.boolean("highContrast", false),
            p,
            cx,
        ))
        .child(toggle_row(
            "colorBlindStatus",
            "色觉障碍友好配色",
            "用蓝绿色、橙色和黄色分别表示成功、错误和警告，方便区分状态。",
            settings.boolean("colorBlindStatus", false),
            p,
            cx,
        ))
        .child(toggle_row(
            "reduceEffects",
            "减少背景效果",
            "关闭内容背后的彩色光晕和渐变卡片边框。",
            settings.boolean("reduceEffects", false),
            p,
            cx,
        ));
    let text = card(p)
        .child(card_title("文字", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "boldText",
            "粗体文字",
            "加粗正文和标签文字。",
            settings.boolean("boldText", false),
            p,
            cx,
        ));
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(motion)
        .child(vision)
        .child(text)
}

fn page_updates(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let settings = &app.snapshot.settings;
    let interval = settings.integer("checkIntervalMinutes", 60);
    const INTERVALS: [(&str, i64); 6] = [
        ("从不", 0),
        ("15 分钟", 15),
        ("30 分钟", 30),
        ("1 小时", 60),
        ("3 小时", 180),
        ("6 小时", 360),
    ];
    let interval_row = super::segments(
        "updates-interval",
        &INTERVALS.map(|(label, minutes)| (label, minutes == interval)),
        p,
        cx,
        |this, index, cx| {
            if let Some((label, minutes)) = INTERVALS.get(index) {
                this.set_setting("checkIntervalMinutes", json!(minutes), cx);
                this.set_status(format!("更新检查间隔已设为“{label}”"), true, cx);
            }
        },
    )
    .self_start();
    let checking = app.tasks.contains_key("bg:ports-refresh") || app.tasks.contains_key("updates");
    let last_checked = if checking {
        "正在检查…".to_owned()
    } else {
        settings
            .string("lastCheckUtc")
            .map(vl_services::ports::ago_text)
            .filter(|text| !text.is_empty())
            .map_or_else(
                || "尚未检查。".to_owned(),
                |ago| format!("上次检查时间为 {ago}。"),
            )
    };

    card(p)
        .child(
            card_title("检查更新", p).mb(px(8.0)),
        )
        .child(interval_row)
        .child(div().h(px(10.0)))
        .child(toggle_row(
            "checkOnStart",
                    "启动时检查更新",
            "",
            settings.boolean("checkOnStart", true),
            p, cx,
        ))
        .child(toggle_row(
            "autoUpdatePorts",
                    "自动更新已安装的移植版",
            "",
            settings.boolean("autoUpdatePorts", false),
            p, cx,
        ))
        .child(toggle_row(
            "autoUpdateApp",
                    "自动安装 ViceLauncher 更新",
            "自动下载、安装并重启启动器。",
            settings.boolean("autoUpdateApp", false),
            p, cx,
        ))
        .child(toggle_row(
            "virusCheck",
            "对每个下载文件进行病毒扫描",
            if cfg!(target_os = "windows") {
                "安装移植版和模组前，使用 Microsoft Defender 扫描文件。"
            } else {
                "安装移植版和模组前，使用 ClamAV 扫描文件。需先在本机安装 ClamAV。"
            },
            settings.boolean("virusCheck", true),
            p,
            cx,
        ))
        .child(toggle_row(
            "useMirrors",
            "当 GitHub 不再提供移植版时使用镜像",
            "改用 GTA HUB 的镜像安装和更新。镜像由第三方维护，未提供可供核对的校验和。",
            settings.boolean("useMirrors", true),
            p,
            cx,
        ))
        .child(
            div()
                .mt(px(8.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    widgets::secondary_icon_button_sized(
                        "updates-check-now",
                        "icons/refresh.svg",
                        "立即检查",
                        p,
                        12.5,
                        12.0,
                        6.0,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.check_updates_action(cx);
                    })).pad_focus(),
                )
                .child(help(last_checked, p)),
        )
}

const AUTOMATIC_GPU: &str = "自动 · 本机最适合的显卡";

fn page_runtime(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let settings = &app.snapshot.settings;
    let gpu_choice = settings
        .string("gpuAdapter")
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or(AUTOMATIC_GPU)
        .to_owned();
    let rig = &app.ports.rig;
    let gpu_name = if rig.gpu_name.trim().is_empty() {
        "未检测到".to_owned()
    } else if rig.gpu_vendor.trim().is_empty() {
        rig.gpu_name.clone()
    } else {
        format!("{} ({})", rig.gpu_name, rig.gpu_vendor)
    };
    let vram = if rig.vram_gb > 0 {
        format!("{} GB", rig.vram_gb)
    } else {
        "未知".to_owned()
    };
    let ram = if rig.ram_gb > 0 {
        format!("{} GB", rig.ram_gb)
    } else {
        "未知".to_owned()
    };

    let this_pc = card(p)
        .child(card_title("这台电脑", p))
        .child(div().h(px(10.0)))
        .child(
            div()
                .mb(px(4.0))
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.muted))
                .child("显卡"),
        )
        .child(dropdown::choice(
            app,
            "runtime-gpu",
            420.0,
            gpu_choice.clone(),
            "显卡",
            std::iter::once((AUTOMATIC_GPU.to_owned(), gpu_choice == AUTOMATIC_GPU))
                .chain(app.gpu_adapters.iter().map(|(name, memory)| {
                    (
                        if *memory > 0 {
                            format!("{name} · {memory} GB")
                        } else {
                            name.clone()
                        },
                        gpu_choice.eq_ignore_ascii_case(name),
                    )
                }))
                .collect(),
            p,
            cx,
            |this, index, cx| {
                let value = index
                    .checked_sub(1)
                    .and_then(|index| this.gpu_adapters.get(index))
                    .map_or(Value::Null, |(name, _)| Value::String(name.clone()));
                this.set_setting("gpuAdapter", value, cx);
                this.reload_ports();
                this.set_status("已保存显卡偏好", true, cx);
            },
        ))
        .child(
            div().mt(px(8.0)).child(help(
                "适配评分会以所选显卡为准。支持选择显卡的移植版也会优先使用它。选择“自动”时，启动器会选取这台电脑最可能用于游戏的显卡。",
                p,
            )),
        )
        .child(div().mt(px(12.0)).child(hw_row("显卡", gpu_name, p)))
        .child(hw_row("显存", vram, p))
        .child(hw_row("系统内存", ram, p))
        .child(
            div().mt(px(8.0)).child(help(
                "各移植版的适配评分根据本机硬件、该版本的目标显卡和实测帧率计算。",
                p,
            )),
        );

    let mut deps_card = card(p)
        .child(card_title("依赖组件", p))
        .child(div().h(px(8.0)))
        .child(help(
            if cfg!(target_os = "windows") {
            "安装时可能需要 Git、Rust、Microsoft Visual C++ 运行库或 DXC。可在这里一键安装缺少的组件，或在安装移植版时按需自动下载。若你的 Windows 账号是管理员，启动器还会在获得一次授权后于启动时修复 NVIDIA 着色器堆设置，以免 LARP 系列移植版崩溃。"
        } else {
            "安装时可能需要 Git、Rust 或其他工具。可在这里安装缺少的组件，或在安装移植版时按需自动下载。"
        },
            p,
        ));
    for dep in &app.deps {
        let tone = if dep.ok {
            widgets::Tone::Success
        } else {
            widgets::Tone::Danger
        };
        let mut row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .py(px(4.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_none()
                            .w(px(76.0))
                            .flex()
                            .child(widgets::status_chip(
                                if dep.ok { "已就绪" } else { "缺失" },
                                tone,
                                p,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(p.text))
                                    .child(dep.name.clone()),
                            )
                            .child(help(dep.detail.clone(), p)),
                    ),
            );
        if !dep.ok && dep.installable {
            let id = dep.id.clone();
            let name = dep.name.clone();
            row = row.child(
                widgets::secondary_button_sized(
                    SharedString::from(format!("runtime-install-{}", dep.id)),
                    if dep.id == vl_services::deps::NV_HEAP {
                        "修复"
                    } else {
                        "安装"
                    },
                    p,
                    11.5,
                    10.0,
                    5.0,
                )
                .flex_none()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.install_dep(&id, &name, cx);
                }))
                .pad_focus(),
            );
        }
        deps_card = deps_card.child(row);
    }
    let dependencies = deps_card.child(
        div()
            .mt(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                widgets::secondary_icon_button_sized(
                    "runtime-check-again",
                    "icons/refresh.svg",
                    "重新检查",
                    p,
                    12.5,
                    12.0,
                    6.0,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.refresh_deps(cx);
                }))
                .pad_focus(),
            )
            .child(
                widgets::ghost_icon_button(
                    "runtime-packs",
                    "icons/package.svg",
                    "运行组件",
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.refresh_deps(cx);
                    // Three programs run for this, so not on the UI thread.
                    cx.spawn(async move |this, cx| {
                        let report = cx
                            .background_executor()
                            .spawn(async { dependency_report() })
                            .await;
                        let _ = this.update(cx, |this, cx| {
                            this.show_info("运行组件", report);
                            cx.notify();
                        });
                    })
                    .detach();
                }))
                .pad_focus(),
            ),
    );

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(this_pc)
        .child(dependencies)
}

fn page_cache(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let loading = app.cache_loading || app.cache_report.is_none();
    let report = app.cache_report.as_ref();
    let human = vl_services::cache::human_bytes;
    let running = app.running_port_id();
    let total = report.map(|report| report.total_bytes).unwrap_or(0);
    let count = report.map(|report| report.entries.len()).unwrap_or(0);

    let refresh =
        widgets::secondary_icon_button("cache-refresh", "icons/refresh.svg", "刷新", p);
    let refresh = if loading {
        widgets::disabled(refresh)
    } else {
        refresh
            .on_click(cx.listener(|this, _, _, cx| this.refresh_cache_report(cx)))
            .pad_focus()
    };

    let reset = widgets::danger_icon_button("cache-reset-all", "icons/trash.svg", "全部清除", p);
    let reset = if !loading && total > 0 && count > 0 {
        reset
            .on_click(cx.listener(|this, _, window, cx| {
                if let Some(running) = this.running_port_id() {
                    this.show_info(
                        "有移植版正在运行",
                        format!("清除移植版缓存前，请先停止 {}。", super::super::port_screen::port_name(this, &running)),
                    );
                    cx.notify();
                    return;
                }
                let Some(report) = this.cache_report.as_ref() else {
                    return;
                };
                let folders: usize = report.entries.iter().map(|entry| entry.dirs.len()).sum();
                let body = format!(
                    "将清除共计 {} 的下载、着色器和管线缓存，涉及 {}。存档、设置、已安装的移植版和游戏文件都会保留。移植版会在需要时重建或重新下载缓存。",
vl_services::cache::human_bytes(report.total_bytes),
vl_core::count_text(folders, "location"));
                this.open_dialog(
                    DialogState::confirm(
                        "清除所有移植版缓存？",
                        body,
                        "全部清除",
                        true,
                        DialogAction::ResetCaches,
                    ),
                    window,
                    cx,
                );
            }))
            .pad_focus()
    } else {
        widgets::disabled(reset)
    };

    let total_label = if loading {
        "…".to_owned()
    } else {
        human(total)
    };
    let summary = card(p).child(
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(card_title("移植版缓存", p))
                    .child(
                        div().mt(px(4.0)).child(help(
                            "查看各移植版的下载、着色器和管线缓存。清除缓存会保留存档、设置、已安装的移植版和游戏文件。",
                            p,
                        )),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family(super::super::fonts::mono())
                                    .text_size(px(24.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if loading { p.muted } else { p.text }))
                                    .child(total_label),
                            )
                            .child(help(
                                if loading { "正在扫描" } else { "磁盘占用" },
                                p,
                            )),
                    )
                    .child(div().flex().items_center().gap(px(8.0)).child(refresh).child(reset)),
            ),
    );

    let list: Div = if loading {
        card(p).child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .py(px(24.0))
                .child(widgets::skeleton_rows("cache-loading", 4, 30.0, p)),
        )
    } else if let Some(report) = report {
        let mut list = card(p)
            .child(card_title("按移植版查看", p))
            .child(div().h(px(8.0)));
        if report.entries.is_empty() {
            list = list.child(widgets::empty_state(
                "icons/trash.svg",
                "暂无移植版缓存",
                "下载或运行移植版后，这里会显示相应的着色器、管线和下载缓存。",
                p,
            ));
        } else {
            for entry in &report.entries {
                let blocked = running
                    .as_deref()
                    .is_some_and(|id| entry.shared || entry.id.eq_ignore_ascii_case(id));
                let can_clear = entry.bytes > 0;
                let id = entry.id.clone();
                let name = entry.name.clone();
                let is_shared = entry.shared;
                let bytes = entry.bytes;

                let mut badges = div().flex().items_center().gap(px(4.0)).flex_none();
                if entry.shared {
                    badges = badges.child(widgets::status_chip("共享", Tone::Neutral, p));
                }
                if entry.installed {
                    badges = badges.child(widgets::status_chip("已安装", Tone::Info, p));
                }
                if blocked {
                    badges = badges.child(widgets::status_chip("运行中", Tone::Warning, p));
                }

                let mut details: Vec<String> = entry
                    .dirs
                    .iter()
                    .filter(|dir| dir.bytes > 0)
                    .map(|dir| format!("{} ({})", dir.label, human(dir.bytes)))
                    .collect();
                if details.is_empty() && !entry.dirs.is_empty() {
                    details.push("缓存文件夹为空".to_owned());
                }
                let has_details = !details.is_empty();
                let details = details.join("  ·  ");
                let detail_text = if !details.is_empty() {
                    details
                } else if entry.shared {
                    entry.note.clone()
                } else {
                    "暂无下载缓存或运行缓存。".to_owned()
                };
                let paths = entry
                    .dirs
                    .iter()
                    .map(|dir| dir.path.display().to_string())
                    .collect::<Vec<_>>()
                    .join("  ·  ");

                let mut info = div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text))
                                    .child(name.clone()),
                            )
                            .child(badges),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(15.0))
                            .text_color(rgb(p.muted))
                            .whitespace_normal()
                            .child(detail_text),
                    );
                if !entry.note.is_empty() && has_details && is_shared {
                    info = info.child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(14.5))
                            .text_color(rgb(p.muted))
                            .whitespace_normal()
                            .child(entry.note.clone()),
                    );
                }
                if !paths.is_empty() {
                    info = info.child(
                        div()
                            .mt(px(1.0))
                            .font_family(super::super::fonts::mono())
                            .text_size(px(11.0))
                            .text_color(rgb(p.muted))
                            .truncate()
                            .child(paths),
                    );
                }

                let action: AnyElement = if can_clear && !blocked {
                    let button_id = SharedString::from(format!("cache-delete-{}", entry.id));
                    div()
                        .id(button_id)
                        .role(Role::Button)
                        .aria_label(format!("删除 {name} 缓存"))
                        .cursor_pointer()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .px(px(12.0))
                        .py(px(4.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(rgb(p.danger))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.danger))
                        .hover(|style| style.bg(widgets::with_alpha(p.danger, 0x18)))
                        .active(|style| style.opacity(0.75))
                        .child(
                            svg()
                                .path("icons/trash.svg")
                                .size(px(12.0))
                                .text_color(rgb(p.danger)),
                        )
                        .child("删除")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(running) = this.running_port_id()
                                && (is_shared || id.eq_ignore_ascii_case(&running))
                            {
                                this.show_info(
                                    "有移植版正在运行",
                                    format!("清除此缓存前，请先停止 {}。", super::super::port_screen::port_name(this, &running)),
                                );
                                cx.notify();
                                return;
                            }
                            let title = if name.ends_with("缓存") || name.to_ascii_lowercase().ends_with("cache") {
                                format!("清除 {name}？")
                            } else {
                                format!("清除 {name} 的缓存？")
                            };
                            let body = format!(
                                "将清除 {} 的缓存文件。存档、设置、已安装的移植版和游戏文件都会保留。移植版会按需重建或重新下载缓存。",
                                vl_services::cache::human_bytes(bytes)
                            );
                            this.open_dialog(
                                DialogState::confirm(
                                    title,
                                    body,
                                    "删除缓存",
                                    true,
                                    DialogAction::ClearPortCache { port_id: id.clone() },
                                ),
                                window,
                                cx,
                            );
                        }))
                        .pad_focus()
                        .into_any_element()
                } else {
                    div()
                        .flex_none()
                        .px(px(12.0))
                        .py(px(4.0))
                        .text_size(px(11.0))
                        .text_color(rgb(p.muted))
                        .opacity(0.7)
                        .child(if blocked {
                            "停止移植版"
                        } else if entry.shared {
                            ""
                        } else {
                            "无缓存"
                        })
                        .into_any_element()
                };

                list = list.child(
                    div()
                        .w_full()
                        .mt(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(10.0))
                        .bg(rgb(p.play_card))
                        .border_1()
                        .border_color(rgb(p.line))
                        .child(
                            div()
                                .flex_none()
                                .size(px(30.0))
                                .rounded(px(10.0))
                                .bg(widgets::with_alpha(widgets::chart_ink(p), 0x22))
                                .border_1()
                                .border_color(widgets::with_alpha(widgets::chart_ink(p), 0x55))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path(if entry.shared {
                                            "icons/wrench.svg"
                                        } else {
                                            "icons/package.svg"
                                        })
                                        .size(px(14.0))
                                        .text_color(rgb(widgets::chart_ink(p))),
                                ),
                        )
                        .child(info)
                        .child(
                            div()
                                .flex_none()
                                .font_family(super::super::fonts::mono())
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if bytes > 0 { p.text } else { p.muted }))
                                .child(human(bytes)),
                        )
                        .child(action),
                );
            }
        }
        list
    } else {
        card(p)
    };

    let note = card(p)
        .child(card_title("统计范围", p))
        .child(div().h(px(6.0)))
        .child(help(
            "包括各移植版工作目录中的下载压缩包、Local AppData 或 AppData 下的 cache、cache-* 和 *-cache 等缓存文件夹，以及 LARP 和 VIctory 引擎的共享缓存。存档、设置、已安装的应用和游戏文件都会保留。",
            p,
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(summary)
        .child(list)
        .child(note)
}

const KEEP_CHOICES: [i64; 4] = [3, 5, 10, 20];

fn page_saves(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let settings = &app.snapshot.settings;
    let keep = settings.integer("autoSaveKeep", 5);
    let backups = settings.boolean("autoSaveBackups", true);

    card(p)
        .child(card_title("自动备份", p))
        .child(div().h(px(6.0)))
        .child(toggle_row(
            "autoSaveBackups",
                    "自动备份存档",
            "自动将移植版的存档文件夹压缩为 ZIP 文件。可在该移植版的存档管理器中还原、导出或删除备份。",
            settings.boolean("autoSaveBackups", true),
            p, cx,
        ))
        .child(
            div().ml(px(24.0)).when(!backups, |this| this.opacity(0.45)).child(toggle_row(
                "autoSaveBefore",
                    "每次开始游戏前",
                "备份开始游戏前的存档，防止崩溃或存档损坏导致进度丢失。",
                settings.boolean("autoSaveBefore", true),
                p, cx,
            )),
        )
        .child(
            div().ml(px(24.0)).when(!backups, |this| this.opacity(0.45)).child(toggle_row(
                "autoSaveAfter",
                    "每次结束游戏后",
                "备份结束游戏时的存档。默认关闭，以免损坏的存档在多次备份后覆盖正常备份。",
                settings.boolean("autoSaveAfter", false),
                p, cx,
            )),
        )
        .child(
            div()
                .ml(px(24.0))
                .mt(px(4.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .mb(px(4.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.muted))
                        .child("保留最近"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(dropdown::choice(
                            app,
                            "saves-keep",
                            90.0,
                            keep.to_string(),
                            "自动备份保留数量",
                            KEEP_CHOICES
                                .iter()
                                .map(|count| (count.to_string(), *count == keep))
                                .collect(),
                            p,
                            cx,
                            |this, index, cx| {
                                if let Some(count) = KEEP_CHOICES.get(index) {
                                    this.set_setting("autoSaveKeep", json!(count), cx);
                                    this.set_status("已保存备份数量上限", true, cx);
                                }
                            },
                        ))
                        .child(help("份备份（每个移植版）", p)),
                ),
        )
        .child(
            div().ml(px(24.0)).mt(px(12.0)).child(help(
                "无论开关如何设置，更新或重新安装移植版之前，都会额外自动备份一次该移植版的存档。",
                p,
            )),
        )
}

fn page_statistics(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let settings = &app.snapshot.settings;
    let minutes = settings
        .raw("sessionShotMinutes")
        .and_then(|value| {
            value
                .as_f64()
                .or_else(|| value.as_i64().map(|number| number as f64))
        })
        .unwrap_or(12.0);
    let minutes_text = if (minutes - minutes.round()).abs() < 0.001 {
        format!("{minutes:.0}")
    } else {
        format!("{minutes}")
    };

    const SKIPS: [(&str, i64); 7] = [
        ("不跳过", 0),
        ("2 分钟", 2),
        ("5 分钟", 5),
        ("10 分钟", 10),
        ("15 分钟", 15),
        ("20 分钟", 20),
        ("30 分钟", 30),
    ];
    let skip = settings.integer(
        vl_services::console::SKIP_SETTING,
        vl_services::console::SKIP_MINUTES,
    );
    let start = card(p)
        .child(card_title("帧率统计跳过开头时段", p))
        .child(div().h(px(10.0)))
        .child(
            super::segments(
                "stats-skip",
                &SKIPS.map(|(label, minutes)| (label, minutes == skip)),
                p,
                cx,
                |this, index, cx| {
                    if let Some((_, minutes)) = SKIPS.get(index) {
                        this.set_setting(
                            vl_services::console::SKIP_SETTING,
                            json!(minutes),
                            cx,
                        );
                    }
                },
            )
            .self_start(),
        )
        .child(div().mt(px(8.0)).child(help(
            "加载、菜单和新着色器会拉低帧率，因此可跳过开头几分钟。如游戏时长短于所选时段，则统计全程。修改从下次游戏起生效，游戏时长始终完整记录。",
            p,
        )));

    let recording = card(p)
        .child(card_title("记录内容", p))
        .child(div().h(px(6.0)))
        .child(toggle_row(
            "sessionReports",
                    "保留每次游戏的运行报告",
            "记录平均帧率、中位帧率、5% Low 和 1% Low 帧率、各帧率区间的时长、内存峰值及移植版本身的报告。本机会保留每个移植版最近 20 次游戏记录。",
            settings.boolean("sessionReports", true),
            p, cx,
        ))
        .child(toggle_row(
            "sessionSystem",
                    "游戏期间采集 CPU、内存和显存使用情况",
            "每 5 秒采集一次。报告会记录各项峰值及 CPU 平均占用率。",
            settings.boolean("sessionSystem", true),
            p, cx,
        ))
        .child(toggle_row(
            "sessionScreenshots",
                    "移植版运行期间自动截图",
            "截图宽度为 960 像素，随报告保存在本机。分享报告时可自行选择最多 5 张截图。",
            settings.boolean("sessionScreenshots", true),
            p, cx,
        ))
        .child(
            div()
                .mt(px(4.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(help("每隔", p))
                .child(clickable(
                    "stats-shot-minutes",
                    widgets::field_box(minutes_text.clone(), 70.0, false, p),
                    cx,
                    move |this, window, cx| {
                        this.open_dialog(
                            DialogState::prompt(
                                "截图间隔",
                                "设置移植版运行时的截图间隔，单位为分钟。支持小数，填 0.5 表示每 30 秒截图一次。",
                                &["分钟"],
                                &[&minutes_text],
                                "保存",
                                DialogAction::ShotMinutes,
                            ),
                            window,
                            cx,
                        );
                    },
                ))
                .child(help("分钟截图一次", p)),
        )
        .child(
            div().mt(px(4.0)).child(help(
                format!(
                    "每小时约 {} 张。支持小数，填 0.5 表示每 30 秒截图一次。每次游戏最多保留 60 张，达到上限后停止截图。",
                    (60.0 / vl_services::session_shots::interval_minutes(settings)).floor().min(60.0)
                ),
                p,
            )),
        );

    let sharing = card(p)
        .child(card_title("分享", p))
        .child(div().h(px(8.0)))
        .child(help(
            "“游戏记录”页的每份报告都有“分享”按钮。移植版报告仅支持匿名分享，请先在“设置 → 常规”中开启匿名分享。分享窗口会列出随报告发送的版本、显卡、CPU、内存和游戏时长，并允许勾选本次游戏的最多 5 张截图。其余截图只保留在本机。点击“分享”后才会发送报告。",
            p,
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(recording)
        .child(start)
        .child(sharing)
}

fn page_advanced(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let settings = &app.snapshot.settings;
    let local_root = &app.snapshot.local_root;
    let proxy_on = settings.boolean("proxyEnabled", false);
    let proxy_url = settings
        .string("proxyUrl")
        .map(str::trim)
        .unwrap_or("")
        .to_owned();
    let proxy_valid =
        proxy_url.starts_with("http://") && proxy_url.len() > 7 && !proxy_url[7..].starts_with('/');
    let proxy_hint = if !proxy_on {
        "已关闭。如系统已设置代理，启动器将使用系统代理。"
    } else if proxy_valid {
        "已开启。启动器及其安装工具都会使用此代理。"
    } else if proxy_url.starts_with("https://") {
        "不支持以 https:// 开头的代理地址。请使用 http://host:port，HTTP 代理也可访问 HTTPS 网站。"
    } else {
        "请输入代理地址，例如 http://127.0.0.1:8080。"
    };
    let proxy_field = if proxy_url.is_empty() {
        "系统代理".to_owned()
    } else {
        proxy_url.clone()
    };
    let mcp_on = settings.boolean("mcpEnabled", false);
    let mcp_url = vl_services::mcp::url(vl_services::mcp::configured_port(settings));
    let mcp_hint = app.mcp_status();
    let logs = local_root.join("logs").display().to_string();

    let proxy = card(p)
        .child(card_title("网络代理", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "proxyEnabled",
                    "为启动器的 HTTP 和 HTTPS 流量使用代理",
            "",
            proxy_on,
            p, cx,
        ))
        .child(
            div()
                .ml(px(24.0))
                .mt(px(4.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(help("地址", p))
                .child(clickable(
                    "proxy-address",
                    widgets::field_box(proxy_field.clone(), 320.0, false, p),
                    cx,
                    move |this, window, cx| {
                        this.open_dialog(
                            DialogState::prompt(
                                "代理地址",
                                "请使用 http://host:port，HTTP 代理也可访问 HTTPS 网站。地址中可以包含账号和密码，例如 http://user:pass@host:port。",
                                &["地址"],
                                &[&proxy_url],
                                "保存",
                                DialogAction::ProxyAddress,
                            ),
                            window,
                            cx,
                        );
                    },
                )),
        )
        .child(div().ml(px(24.0)).mt(px(4.0)).child(help(proxy_hint, p)))
        .child(
            div().ml(px(24.0)).mt(px(4.0)).child(help(
                "请使用 http://host:port，HTTP 代理也可访问 HTTPS 网站。地址中可以包含账号和密码，例如 http://user:pass@host:port。关闭此选项时使用系统代理。",
                p,
            )),
        );

    let mcp = card(p)
        .child(card_title("MCP 控制（Claude、OpenCode）", p))
        .child(div().h(px(4.0)))
        .child(toggle_row(
            "mcpEnabled",
                    "允许 Claude / OpenCode 通过本地 MCP 服务器控制 ViceLauncher",
            "",
            mcp_on,
            p, cx,
        ))
        .child(
            div()
                .ml(px(24.0))
                .mt(px(4.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(path_box(mcp_url, p)),
                )
                .child(
                    widgets::ghost_icon_button(
                        "mcp-copy-prompt",
                        "icons/star.svg",
                        "复制提示词",
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let port = vl_services::mcp::configured_port(&this.snapshot.settings);
                        let prompt = vl_services::mcp::prompt(port);
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(prompt));
                        this.set_status(format!("已复制 MCP 提示词（http://127.0.0.1:{port}/mcp）"), true, cx);
                    })).pad_focus(),
                ),
        )
        .child(div().ml(px(24.0)).mt(px(4.0)).child(help(mcp_hint, p)))
        .child(
            div().ml(px(24.0)).mt(px(4.0)).child(help(
                "服务器仅监听 127.0.0.1，关闭此选项或退出启动器时停止运行。点击“复制提示词”可获取用于 Claude Code 和 OpenCode 的配置，以及移植版、控制台、日志、安装、修复和设置工具的使用说明。",
                p,
            )),
        );

    let sources = card(p)
        .child(card_title("移植版来源", p))
        .child(div().h(px(8.0)))
        .child(help(
            "移植版列表来自 PortWatch（portwatch-vi.xyz）。启动器会直接读取并自动刷新跟踪器和 Lab 数据文件。已安装的移植版会一直保留在列表中。",
            p,
        ))
;

    let logs_card = card(p)
        .child(card_title("调试日志", p))
        .child(div().h(px(8.0)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(path_box(logs.clone(), p))
                .child(
                    widgets::ghost_icon_button("open-logs-folder", "icons/folder.svg", "打开", p)
                        .on_click(cx.listener({
                            let dir = local_root.join("logs");
                            move |this, _, _, cx| {
                                let _ = std::fs::create_dir_all(&dir);
                                match vl_platform::open_path(&dir) {
                                    Ok(()) => this.set_status(
                                        format!("已打开 {}", dir.display()),
                                        true,
                                        cx,
                                    ),
                                    Err(error) => {
                                        this.show_info("无法打开日志文件夹", error);
                                        cx.notify();
                                    }
                                }
                            }
                        }))
                        .pad_focus(),
                ),
        )
        .child(div().mt(px(4.0)).child(help(
            "每次启动生成一份日志，包含应用、系统、移植版及错误输出。保留最近 5 份。",
            p,
        )));

    let about = card(p)
        .child(card_title("关于", p))
        .child(div().h(px(6.0)))
        .child(help(
            format!(
                "ViceLauncher {}  \u{00b7}  {}",
                env!("CARGO_PKG_VERSION"),
                local_root.display()
            ),
            p,
        ))
        .child(
            div().mt(px(4.0)).child(help(
                "共有六个标签页，分别是开始游戏、移植版、模组、手柄、游戏记录和设置。在“模组”页可以浏览 PortWatch 目录，为各移植版添加、更新、修复或移除模组，导入本地模组文件，并选择是否启用模组启动游戏。",
                p,
            )),
        );

    let going_back = app.tasks.get(crate::ui::update_screen::LEGACY_TASK);
    let revert = widgets::danger_button_filled("revert-to-legacy", "回退到旧版", p);
    let legacy = card(p)
        .child(card_title("旧版启动器", p))
        .child(div().h(px(8.0)))
        .child(help(
            format!(
                "如果当前版本在你的电脑上无法正常运行，可以回退到使用 Rust 重写前的最后一版 ViceLauncher {}。将保留你的移植版、存档和模组。",
                vl_services::updater::LEGACY_VERSION
            ),
            p,
        ))
        .child(
            div()
                .mt(px(12.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(if going_back.is_some() {
                    widgets::disabled(revert)
                } else {
                    revert
                        .on_click(cx.listener(|this, _, _, cx| this.ask_revert_to_legacy(cx)))
                        .pad_focus()
                })
                .children(going_back.map(|task| help(task.detail.clone(), p))),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(proxy)
        .child(mcp)
        .child(sources)
        .child(logs_card)
        .child(about)
        .child(legacy)
}

fn page_heading(page: SettingsPage) -> (&'static str, &'static str) {
    match page {
        SettingsPage::Home => ("设置", "集中管理启动器的各项设置。"),
        SettingsPage::General => (
            "常规",
            "设置文件夹和开始游戏时的行为。",
        ),
        SettingsPage::Appearance => ("外观", "主题和节日装饰。"),
        SettingsPage::Accessibility => (
            "辅助功能",
            "动效、对比度、状态配色、文字粗细和背景效果。",
        ),
        SettingsPage::Updates => (
            "更新",
            "设置检查新版本的时间及是否自动安装。",
        ),
        SettingsPage::Runtime => (
            "运行环境",
            "选择适配评分所用的显卡，管理安装所需的工具。",
        ),
        SettingsPage::Cache => (
            "缓存",
            "查看各移植版的着色器、管线和下载缓存及磁盘占用。",
        ),
        SettingsPage::Saves => (
            "存档",
            "自动备份各移植版的存档文件夹，并由启动器保存。",
        ),
        SettingsPage::Statistics => (
            "统计",
            "设置游戏期间要记录的数据和分享报告时可包含的内容。",
        ),
        SettingsPage::Advanced => ("高级", "其他不常用的设置。"),
    }
}

const GROUPS: [(&str, &[SettingsPage]); 3] = [
    (
        "启动器",
        &[
            SettingsPage::General,
            SettingsPage::Appearance,
            SettingsPage::Accessibility,
        ],
    ),
    (
        "移植版",
        &[
            SettingsPage::Updates,
            SettingsPage::Runtime,
            SettingsPage::Saves,
            SettingsPage::Statistics,
        ],
    ),
    ("系统", &[SettingsPage::Cache, SettingsPage::Advanced]),
];

/// What a page is set to right now, for its tile on the overview.
fn page_state(app: &LauncherApp, page: SettingsPage) -> String {
    let settings = &app.snapshot.settings;
    let on = |key, default, yes: &str, no: &str| {
        if settings.boolean(key, default) {
            yes.to_owned()
        } else {
            no.to_owned()
        }
    };
    match page {
        SettingsPage::Home => String::new(),
        SettingsPage::General => match settings.game_folder() {
            Some(folder) => format!("游戏位置：{folder}"),
            None => "未设置游戏文件夹".to_owned(),
        },
        SettingsPage::Appearance => {
            let current = normalize_theme(&app.shell.theme_pref);
            THEME_OPTIONS
                .iter()
                .find(|(id, _)| *id == current)
                .map_or_else(String::new, |(_, name)| format!("{name}主题"))
        }
        SettingsPage::Accessibility => {
            let count = [
                "reduceMotion",
                "highContrast",
                "colorBlindStatus",
                "reduceEffects",
                "boldText",
            ]
            .iter()
            .filter(|key| settings.boolean(key, false))
            .count();
            match count {
                0 => "标准".to_owned(),
                count => format!("已开启 {count}/5 项辅助功能"),
            }
        }
        SettingsPage::Updates => on(
            "autoUpdatePorts",
            false,
            "自动更新移植版",
            "手动更新移植版",
        ),
        SettingsPage::Runtime => {
            let card = app.ports.rig.gpu_name.trim();
            if card.is_empty() {
                "显卡和工具".to_owned()
            } else {
                card.to_owned()
            }
        }
        SettingsPage::Cache => app.cache_report.as_ref().map_or_else(
            || "着色器和下载缓存".to_owned(),
            |report| {
                format!(
                    "已占用 {}",
                    vl_services::cache::human_bytes(report.total_bytes)
                )
            },
        ),
        SettingsPage::Saves => {
            if settings.boolean("autoSaveBackups", true) {
                format!("保留最近 {} 份", settings.integer("autoSaveKeep", 5))
            } else {
                "备份已关闭".to_owned()
            }
        }
        SettingsPage::Statistics => on(
            "sessionReports",
            true,
            "正在记录游戏数据",
            "未记录游戏数据",
        ),
        SettingsPage::Advanced => on(
            "mcpEnabled",
            false,
            "已开启助手控制",
            "代理、助手、来源和日志",
        ),
    }
}

fn search_box(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Stateful<Div> {
    let active = app.search_target == Some(SearchTarget::Settings);
    let text = if active {
        widgets::single_line_with_caret(
            "settings-search-text",
            &app.settings_search,
            app.settings_search.chars().count(),
            true,
            12.5,
            20,
            p,
            app.snapshot.settings.reduce_motion(),
        )
    } else if app.settings_search.is_empty() {
        div().child("搜索设置")
    } else {
        div().child(app.settings_search.clone())
    };
    div()
        .id("settings-search")
        .role(Role::Button)
        .aria_label("搜索设置")
        .cursor_text()
        .h(px(34.0))
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .overflow_hidden()
        .rounded(px(10.0))
        .bg(rgb(p.panel2))
        .border_1()
        .border_color(rgb(if active { p.accent } else { p.line }))
        .text_size(px(13.0))
        .text_color(rgb(if app.settings_search.is_empty() {
            p.muted
        } else {
            p.text
        }))
        .child(
            svg()
                .flex_none()
                .path("icons/search.svg")
                .size(px(14.0))
                .text_color(rgb(p.muted)),
        )
        .child(text)
        .on_click(cx.listener(|this, _, window, cx| {
            this.search_target = Some(SearchTarget::Settings);
            window.focus(&this.input_focus, cx);
            cx.notify();
        }))
        .pad_focus_ring(10.0)
}

fn nav_item(
    page: SettingsPage,
    active: bool,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Stateful<Div> {
    let label = if page == SettingsPage::Home {
        "概览"
    } else {
        page.label()
    };
    div()
        .id(SharedString::from(format!("settings-nav-{}", page.id())))
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .px(px(12.0))
        .py(px(8.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .rounded(px(10.0))
        .when(active, |this| this.bg(widgets::with_alpha(p.accent, 0x22)))
        .when(!active, |this| this.hover(|style| style.bg(rgb(p.panel2))))
        .text_size(px(13.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(if active { p.text } else { p.tab }))
        .child(
            svg()
                .flex_none()
                .path(page.icon())
                .size(px(16.0))
                .text_color(rgb(if active { p.accent } else { p.muted })),
        )
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| this.open_settings_page(page, cx)))
        .pad_focus_ring(10.0)
}

/// The overview: a banner, one tile per page with what it is set to, and the themes.
fn page_home(
    app: &LauncherApp,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
    system_dark: bool,
) -> Div {
    let installed = app.ports.rows.iter().filter(|row| row.installed).count();
    // Window less the menu, the padding and the edges.
    let width = (app.window_width.get() - 228.0 - 48.0 - 2.0).min(1080.0);
    let banner = div()
        .relative()
        .h(px(150.0))
        .rounded(px(16.0))
        .map(|card| widgets::raised(card, p))
        .child(art::card_backdrop("settings", 17.0, width, 150.0, p))
        .child(
            div()
                .relative()
                .size_full()
                .px(px(24.0))
                .flex()
                .flex_col()
                .justify_center()
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child("个性化设置"),
                )
                .child(
                    div()
                        .mt(px(4.0))
                        .text_size(px(13.0))
                        .text_color(rgb(p.tab))
                        .child(format!(
                            "ViceLauncher {}  ·  已安装 {}",
                            env!("CARGO_PKG_VERSION"),
                            vl_core::count_text(installed, "port")
                        )),
                ),
        );

    let columns = if width >= 780.0 { 3 } else { 2 };
    let tile_width = ((width - 12.0 * (columns - 1) as f32) / columns as f32 - 1.0).floor();
    let mut tiles = div().mt(px(16.0)).flex().flex_wrap().gap(px(12.0));
    for (index, page) in SettingsPage::ALL.into_iter().enumerate() {
        tiles = tiles.child(
            div()
                .id(SharedString::from(format!("settings-tile-{}", page.id())))
                .role(Role::Button)
                .aria_label(page.label())
                .cursor_pointer()
                .relative()
                .w(px(tile_width))
                .p(px(16.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(16.0))
                .bg(rgb(p.panel))
                .map(|tile| widgets::raised(tile, p))
                .hover(|style| style.border_color(rgb(p.muted)).bg(rgb(p.panel2)))
                .active(|style| style.opacity(0.85))
                .child(icon_tile(page.icon(), 42.0, p))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text))
                                .child(page.label()),
                        )
                        .child(
                            div()
                                .mt(px(4.0))
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(rgb(p.muted))
                                .child(page_state(app, page)),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.open_settings_page(page, cx)))
                .pad_focus_ring(16.0)
                .with_animation(
                    SharedString::from(format!(
                        "settings-tile-in-{}-{}",
                        page.id(),
                        app.page_anim_seq.get()
                    )),
                    widgets::stagger_animation(index),
                    |el, t| el.opacity(t).top(px(12.0 * (1.0 - t))),
                ),
        );
    }

    let current = normalize_theme(&app.shell.theme_pref);
    let mut themes = div().mt(px(12.0)).flex().flex_wrap().gap(px(8.0));
    let across = (width / 180.0).floor().max(1.0);
    let card_width = ((width - 8.0 * (across - 1.0)) / across - 1.0).floor();
    for (id, name) in THEME_OPTIONS {
        themes = themes.child(theme_card(
            id,
            name,
            current == id,
            system_dark,
            card_width,
            p,
            cx,
        ));
    }
    div().flex().flex_col().child(banner).child(tiles).child(
        div()
            .mt(px(24.0))
            .child(widgets::eyebrow("选择主题", p))
            .child(themes),
    )
}

fn search_results(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let found = find_settings(&app.settings_search);
    if found.is_empty() {
        return widgets::empty_state(
            "icons/search.svg",
            "未找到匹配的设置",
            "换个关键词试试，例如“文件夹”“主题”或“备份”。",
            p,
        );
    }
    let mut list = div().flex().flex_col().gap(px(8.0));
    for (index, (title, page)) in found.into_iter().enumerate() {
        list = list.child(
            div()
                .id(SharedString::from(format!("settings-found-{index}")))
                .role(Role::Button)
                .aria_label(title)
                .cursor_pointer()
                .px(px(16.0))
                .py(px(8.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(16.0))
                .bg(rgb(p.panel))
                .map(|tile| widgets::raised(tile, p))
                .hover(|style| style.border_color(rgb(p.muted)))
                .child(icon_tile(page.icon(), 32.0, p))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(title),
                )
                .child(widgets::meta_text(page.label(), p))
                .on_click(cx.listener(move |this, _, _, cx| this.open_settings_page(page, cx)))
                .pad_focus_ring(16.0),
        );
    }
    list
}

pub fn render(
    app: &LauncherApp,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
    system_dark: bool,
) -> AnyElement {
    let current = app.shell.settings_page;
    let searching = !app.settings_search.trim().is_empty();

    let mut nav = div()
        .id("settings-menu")
        .flex_none()
        .w(px(228.0))
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .border_r_1()
        .border_color(rgb(p.line))
        .p(px(16.0))
        .child(search_box(app, p, cx).mb(px(8.0)))
        .child(nav_item(
            SettingsPage::Home,
            !searching && current == SettingsPage::Home,
            p,
            cx,
        ));
    for (heading, pages) in GROUPS {
        nav = nav.child(
            div()
                .mt(px(12.0))
                .mb(px(4.0))
                .px(px(12.0))
                .child(widgets::eyebrow(heading, p)),
        );
        for page in pages {
            nav = nav.child(nav_item(*page, !searching && *page == current, p, cx));
        }
    }

    let body = if searching {
        search_results(app, p, cx)
    } else {
        match current {
            SettingsPage::Home => page_home(app, p, cx, system_dark),
            SettingsPage::General => page_general(app, p, cx),
            SettingsPage::Appearance => page_appearance(app, p, cx, system_dark),
            SettingsPage::Accessibility => page_accessibility(app, p, cx),
            SettingsPage::Updates => page_updates(app, p, cx),
            SettingsPage::Runtime => page_runtime(app, p, cx),
            SettingsPage::Cache => page_cache(app, p, cx),
            SettingsPage::Saves => page_saves(app, p, cx),
            SettingsPage::Statistics => page_statistics(app, p, cx),
            SettingsPage::Advanced => page_advanced(app, p, cx),
        }
    };
    let home = !searching && current == SettingsPage::Home;
    let (title, subtitle) = if searching {
        ("搜索", "与搜索内容匹配的设置项。")
    } else {
        page_heading(current)
    };
    let heading = div()
        .mb(px(16.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(icon_tile(
            if searching {
                "icons/search.svg"
            } else {
                current.icon()
            },
            46.0,
            p,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(title),
                )
                .child(help(subtitle, p)),
        );
    let view = if searching { "search" } else { current.id() };
    let content = div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .id(SharedString::from(format!("settings-scroll-{view}")))
        .overflow_y_scroll()
        .px(px(24.0))
        .py(px(24.0))
        .child(
            div()
                .max_w(px(if home { 1080.0 } else { 820.0 }))
                .flex()
                .flex_col()
                .when(!home, |this| this.child(heading))
                .child(body)
                .with_animation(
                    SharedString::from(format!("settings-in-{view}")),
                    widgets::stagger_animation(0),
                    move |el, t| {
                        // The first page moves its tiles one by one, so it only fades.
                        let way = if home { 0.0 } else { 12.0 };
                        el.opacity(t).top(px(way * (1.0 - t)))
                    },
                ),
        );

    div()
        .size_full()
        .flex()
        .child(nav)
        .child(content)
        .into_any_element()
}

fn is_drive_root(path: &std::path::Path) -> bool {
    !path
        .components()
        .any(|component| matches!(component, std::path::Component::Normal(_)))
}

fn volume_root_of(path: &std::path::Path) -> std::path::PathBuf {
    #[cfg(windows)]
    {
        use std::path::{Component, PathBuf};
        let mut root = PathBuf::new();
        for component in path.components() {
            match component {
                Component::Prefix(prefix) => root.push(prefix.as_os_str()),
                Component::RootDir => {
                    root.push("\\");
                    break;
                }
                _ => break,
            }
        }
        if root.as_os_str().is_empty() {
            PathBuf::from("\\")
        } else {
            root
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        std::path::PathBuf::from("/")
    }
}

#[cfg(unix)]
fn nearest_existing(path: &std::path::Path) -> std::path::PathBuf {
    let mut current = path.to_path_buf();
    loop {
        if std::fs::metadata(&current).is_ok() {
            return current;
        }
        match current.parent() {
            Some(parent) if parent != current && !parent.as_os_str().is_empty() => {
                current = parent.to_path_buf();
            }
            _ => return current,
        }
    }
}

#[cfg(unix)]
fn same_volume(first: &std::path::Path, second: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (
        std::fs::metadata(nearest_existing(first)),
        std::fs::metadata(nearest_existing(second)),
    ) {
        (Ok(a), Ok(b)) => a.dev() == b.dev(),
        _ => true,
    }
}

#[cfg(windows)]
fn same_volume(first: &std::path::Path, second: &std::path::Path) -> bool {
    let root = |path: &std::path::Path| {
        path.components()
            .next()
            .map(|part| part.as_os_str().to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    };
    let left = root(first);
    !left.is_empty() && left == root(second)
}

#[cfg(not(any(unix, windows)))]
fn same_volume(_first: &std::path::Path, _second: &std::path::Path) -> bool {
    true
}
