//! One port's tools as plain lines: what each one does, and a button. Lines sit in cards named
//! after what the person wants to get done.
use super::pad::PadFocusExt;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, px, rgb, svg};

use super::actions::{DialogAction, DialogState};
use super::app::LauncherApp;
use super::options::Page;
use super::palette::Palette;
use super::palette_extra::extra;
use super::port_screen::{self, Part, card, line};
use super::widgets;
use vl_services::progress::{RefreshKind, Reporter};

/// Two columns from this window width on.
const WIDE: f32 = 1040.0;

fn group(icon: &'static str, color: u32, title: &'static str, lines: Vec<Div>, p: &Palette) -> Div {
    card(p)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(16.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(rgb(p.line))
                .child(
                    svg()
                        .flex_none()
                        .path(icon)
                        .size(px(16.0))
                        .text_color(rgb(color)),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(title),
                ),
        )
        .children(lines)
}

type Click = Box<dyn Fn(&mut LauncherApp, &mut gpui::Window, &mut Context<LauncherApp>)>;

/// The button at the end of a line; without `on_click` it is greyed out.
fn button(
    id: &'static str,
    label: impl Into<SharedString>,
    on_click: Option<Click>,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Stateful<Div> {
    let button = widgets::secondary_button_sized(id, label, p, 13.0, 12.0, 4.0)
        .min_w(px(88.0))
        .flex_none();
    match on_click {
        Some(click) => button
            .on_click(cx.listener(move |this, _, window, cx| click(this, window, cx)))
            .pad_focus(),
        None => widgets::disabled(button),
    }
}

fn when(on: bool, click: Click) -> Option<Click> {
    on.then_some(click)
}

impl LauncherApp {
    /// Opens a folder in the file manager, making it first when it is not there yet.
    fn open_tool_folder(&mut self, dir: &std::path::Path, cx: &mut Context<Self>) {
        let _ = std::fs::create_dir_all(dir);
        self.open_tool_path(dir, cx);
    }

    fn open_tool_path(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        match vl_platform::open_path(path) {
            Ok(()) => self.set_status(format!("已打开 {}", path.display()), true, cx),
            Err(error) => {
                self.show_info("无法打开", error);
                cx.notify();
            }
        }
    }

    fn open_latest_log(&mut self, port_id: &str, cx: &mut Context<Self>) {
        let dir = vl_services::store::logs_dir(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            port_id,
        );
        let latest = std::fs::read_dir(&dir).ok().and_then(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_file())
                .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
                .max_by_key(|(time, _)| *time)
                .map(|(_, path)| path)
        });
        match latest {
            Some(path) => self.open_tool_path(&path, cx),
            None => {
                self.show_info("暂无日志", "此移植版尚未写入日志。");
                cx.notify();
            }
        }
    }

    fn import_saves_from(
        &mut self,
        port_id: &str,
        source: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) {
        let root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let id = port_id.to_owned();
        self.start_task(
            "tools",
            "正在导入存档",
            None,
            RefreshKind::Saves,
            cx,
            move |reporter| {
                vl_services::saves_ops::import_saves(
                    &root, &settings, &catalog, &id, &source, reporter,
                )
            },
        );
    }

    /// Runs one of the installer's jobs on this port, off the UI thread.
    fn recipe_task(
        &mut self,
        label: &'static str,
        port_id: &str,
        cx: &mut Context<Self>,
        job: fn(
            &std::path::Path,
            &vl_core::settings::Settings,
            &str,
            &vl_core::recipe::Recipe,
            &Reporter,
        ) -> Result<String, String>,
    ) {
        let Some(recipe) = vl_services::store::recipe_for_id(&self.snapshot.catalog, port_id)
        else {
            self.show_info(
                "此移植版暂无可用工具",
                "ViceLauncher 尚未收录此移植版的配置信息。",
            );
            cx.notify();
            return;
        };
        let root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let id = port_id.to_owned();
        self.start_task(
            "tools",
            label,
            None,
            RefreshKind::Ports,
            cx,
            move |reporter| job(&root, &settings, &id, &recipe, reporter),
        );
    }

    fn freeze_port(&mut self, port_id: &str, freeze: bool, cx: &mut Context<Self>) {
        let state = vl_services::store::load_state(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            port_id,
        );
        let Some(pid) = state.get("pid").and_then(|value| value.as_u64()) else {
            self.show_info("此移植版未运行", "请先启动移植版。");
            cx.notify();
            return;
        };
        let done = if freeze {
            vl_platform::suspend_process(pid as u32)
        } else {
            vl_platform::resume_process(pid as u32)
        };
        match done {
            Ok(()) => self.set_status(
                if freeze {
                    "游戏已暂停。点击“继续”即可恢复。"
                } else {
                    "游戏已恢复运行。"
                },
                true,
                cx,
            ),
            Err(error) => {
                self.show_info(
                    if freeze {
                        "无法暂停游戏"
                    } else {
                        "无法继续游戏"
                    },
                    error,
                );
                cx.notify();
            }
        }
    }

    fn open_console_or_explain(&mut self, cx: &mut Context<Self>) {
        if !self.snapshot.settings.boolean("showConsole", true) {
            self.show_info("控制台已关闭", "请在“设置”中的“常规”页面开启控制台窗口。");
        } else if vl_services::console::snapshot().is_some() {
            self.open_console(true, cx);
        } else {
            self.show_info(
                "暂无内容",
                "控制台用于显示移植版运行时的输出。请先启动一个移植版。",
            );
        }
        cx.notify();
    }

    fn clear_repo_override(&mut self, port_id: &str, cx: &mut Context<Self>) {
        let mut map = self
            .snapshot
            .settings
            .raw("repoOverrides")
            .and_then(|value| value.as_object())
            .cloned()
            .unwrap_or_default();
        map.retain(|key, _| !key.eq_ignore_ascii_case(port_id));
        match vl_services::store::set_setting(
            &self.snapshot.local_root,
            "repoOverrides",
            serde_json::Value::Object(map),
        ) {
            Ok(settings) => {
                self.snapshot.settings = settings;
                self.reload_tools();
                self.reload_ports();
                self.set_status("已恢复原始链接", true, cx);
            }
            Err(error) => {
                self.show_info("无法保存", error.to_string());
                cx.notify();
            }
        }
    }
}

pub fn render(app: &mut LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(tools) = app.tools.clone() else {
        return div().into_any_element();
    };
    let id = tools.port_id.clone();
    let (root, settings) = (&app.snapshot.local_root, &app.snapshot.settings);
    let state = vl_services::store::load_state(root, settings, &id);
    let phase = state
        .get("phase")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let installed = ["ready", "running", "stopped", "installed"]
        .iter()
        .any(|known| phase.eq_ignore_ascii_case(known));
    // Another ViceLauncher, or this one before a restart, may have started it.
    let running = vl_services::install::is_running(&id)
        || (tools.running && phase.eq_ignore_ascii_case("running"));
    let save_dir = vl_services::saves_ops::save_dir(root, settings, &app.snapshot.catalog, &id);
    let logs_dir = vl_services::store::logs_dir(root, settings, &id);
    let reports_dir = vl_services::store::reports_dir(root, settings);
    let exports_dir = vl_services::store::save_exports_dir(root, settings);
    let build = tools.installed_ref.trim().to_owned();
    let in_steam = app.steam.has(Some(&id));
    let ink = widgets::chart_ink(p);
    let ex = extra(p.id);
    const FIRST: &str = "请先安装此移植版。";
    let need = |text: &str| -> String {
        if installed {
            text.to_owned()
        } else {
            FIRST.to_owned()
        }
    };

    // ---- while it runs ----
    let live = running.then(|| {
        let (freeze, go_on, stop) = (id.clone(), id.clone(), id.clone());
        group(
            "icons/play.svg",
            p.success,
            "正在运行",
            vec![
                line(
                    "暂停游戏",
                    "暂停在当前进度，为其他程序腾出系统资源。",
                    true,
                    p,
                )
                .child(button(
                    "tools-pause",
                    "暂停",
                    Some(Box::new(move |this, _, cx| {
                        this.freeze_port(&freeze, true, cx);
                    })),
                    p,
                    cx,
                ))
                .child(button(
                    "tools-resume",
                    "继续",
                    Some(Box::new(move |this, _, cx| {
                        this.freeze_port(&go_on, false, cx);
                    })),
                    p,
                    cx,
                )),
                line(
                    "关闭游戏",
                    "立即结束游戏，所有未保存的游戏进度都会丢失。",
                    false,
                    p,
                )
                .child(
                    widgets::danger_icon_button("tools-stop", "icons/stop.svg", "立即关闭", p)
                        .flex_none()
                        .on_click(cx.listener(move |this, _, _, cx| this.stop_port(&stop, cx)))
                        .pad_focus(),
                ),
            ],
            p,
        )
    });

    // ---- fix and update ----
    let (check, update) = (id.clone(), id.clone());
    let mut version = line(
        "版本",
        if !installed {
            FIRST.to_owned()
        } else {
            let have = if build.is_empty() {
                "已安装".to_owned()
            } else {
                format!("已安装 {}", vl_services::updater::short(&build))
            };
            if tools.update_available {
                format!("{have}，新版本 {} 已发布。", tools.latest)
            } else if tools.latest.trim().is_empty() {
                format!("{have}，尚未检查更新。")
            } else {
                format!("{have}，已是最新版本。")
            }
        },
        true,
        p,
    );
    version = if tools.update_available && installed {
        version.child(button(
            "tools-update",
            "更新",
            Some(Box::new(move |this, _, cx| this.update_now(&update, cx))),
            p,
            cx,
        ))
    } else {
        version.child(button(
            "tools-check",
            "检查",
            when(
                installed,
                Box::new(move |this, _, cx| this.check_port_update_action(&check, cx)),
            ),
            p,
            cx,
        ))
    };
    let (repair, shaders, log) = (id.clone(), id.clone(), id.clone());
    let missing: Vec<&str> = tools
        .runtimes
        .iter()
        .filter(|(_, there)| !there)
        .map(|(path, _)| path.as_str())
        .collect();
    let runtimes = match (tools.runtimes.len(), missing.len()) {
        (0, _) => "此移植版自带运行所需的文件，或会自行获取。".to_owned(),
        (all, 0) => format!("DLSS、FSR、Direct3D 等共 {all} 个文件均已就绪。"),
        (_, few @ 1..=3) => format!(
            "缺少{}：{}",
            vl_core::count_text(few, "file"),
            missing.join(", ")
        ),
        (_, many) => format!(
            "缺少 {many} 个文件：{}，另有 {} 个",
            missing[..2].join(", "),
            many - 2
        ),
    };
    let check_runtimes = id.clone();
    let fix = group(
        "icons/wrench.svg",
        ink,
        "修复与更新",
        vec![
            version,
            line(
                "修复游戏文件",
                need("恢复指向游戏文件的缺失链接。移植版无法启动时可以尝试此操作。"),
                false,
                p,
            )
            .child(button(
                "tools-repair",
                "修复",
                when(
                    installed,
                    Box::new(move |this, _, cx| {
                        this.recipe_task(
                            "正在修复链接",
                            &repair,
                            cx,
                            vl_services::install::repair_links,
                        );
                    }),
                ),
                p,
                cx,
            )),
            line("运行库文件", need(&runtimes), false, p).child(button(
                "tools-runtimes",
                if missing.is_empty() {
                    "检查"
                } else {
                    "下载缺失文件"
                },
                when(
                    installed && !tools.runtimes.is_empty(),
                    Box::new(move |this, _, cx| {
                        this.recipe_task(
                            "正在检查运行库文件",
                            &check_runtimes,
                            cx,
                            vl_services::install::check_runtimes,
                        );
                    }),
                ),
                p,
                cx,
            )),
            line(
                "准备着色器",
                need(if tools.shaders_prepared {
                    "当前版本的着色器已准备好。更换显卡驱动后请重新运行。"
                } else {
                    "当前版本的着色器尚未准备好。准备过程需要一些时间，完成后可减少游戏卡顿。"
                }),
                false,
                p,
            )
            .child(button(
                "tools-shaders",
                if tools.shaders_prepared {
                    "重新运行"
                } else {
                    "准备"
                },
                when(
                    installed,
                    Box::new(move |this, _, cx| {
                        this.recipe_task(
                            "正在准备着色器",
                            &shaders,
                            cx,
                            vl_services::install::prepare_shaders,
                        );
                    }),
                ),
                p,
                cx,
            )),
            line(
                "排查问题",
                if tools.logs.is_empty() {
                    "首次启动后可在此查看最新日志。"
                } else {
                    "查看最新日志，或打开控制台查看移植版的实时输出。"
                },
                false,
                p,
            )
            .child(button(
                "tools-open-latest-log",
                "最新日志",
                when(
                    !tools.logs.is_empty(),
                    Box::new(move |this, _, cx| this.open_latest_log(&log, cx)),
                ),
                p,
                cx,
            ))
            .child(button(
                "tools-console",
                "控制台",
                Some(Box::new(|this, _, cx| this.open_console_or_explain(cx))),
                p,
                cx,
            )),
        ],
        p,
    );

    // ---- saves ----
    let (manager, export, zip, folder) = (id.clone(), id.clone(), id.clone(), id.clone());
    let saves = group(
        "icons/save.svg",
        ex.chart2,
        "存档",
        vec![
            line(
                "存档管理",
                need("保存多个存档、恢复旧存档并查看剧情进度。"),
                true,
                p,
            )
            .child(button(
                "tools-save-manager",
                "打开",
                when(
                    installed,
                    Box::new(move |this, _, _| this.open_save_manager(&manager)),
                ),
                p,
                cx,
            )),
            line(
                "导出存档",
                "将此移植版的存档打包到一个 ZIP 文件中。",
                false,
                p,
            )
            .child(button(
                "tools-export-saves",
                "导出 ZIP",
                Some(Box::new(move |this, _, cx| {
                    let root = this.snapshot.local_root.clone();
                    let settings = this.snapshot.settings.clone();
                    let catalog = this.snapshot.catalog.clone();
                    let id = export.clone();
                    this.start_task(
                        "tools",
                        "正在导出存档",
                        None,
                        RefreshKind::None,
                        cx,
                        move |_| {
                            vl_services::saves_ops::export_saves_zip(
                                &root, &settings, &catalog, &id,
                            )
                        },
                    );
                })),
                p,
                cx,
            )),
            line(
                "导入存档",
                "导入前会自动备份当前存档。也可以将 ZIP 文件拖到此窗口。",
                false,
                p,
            )
            .child(button(
                "tools-import-saves-zip",
                "从 ZIP 导入",
                Some(Box::new(move |this, _, cx| {
                    let id = zip.clone();
                    this.pick_file_then(
                        "从 ZIP 文件导入存档",
                        &[("存档压缩包", &["zip"])],
                        cx,
                        move |this, source, cx| this.import_saves_from(&id, source, cx),
                    );
                })),
                p,
                cx,
            ))
            .child(button(
                "tools-import-saves-folder",
                "从文件夹导入",
                Some(Box::new(move |this, _, cx| {
                    let id = folder.clone();
                    this.pick_folder_then(
                        "从文件夹导入存档",
                        None,
                        cx,
                        move |this, source, cx| this.import_saves_from(&id, source, cx),
                    );
                })),
                p,
                cx,
            )),
        ],
        p,
    );

    // ---- how it starts ----
    let args = tools.prefs.args.trim().to_owned();
    let env_text = tools
        .prefs
        .env
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (args_id, env_id, shader_id, presets_id) = (id.clone(), id.clone(), id.clone(), id.clone());
    let (shader_exe, shader_args) = (
        tools.prefs.shader_exe.clone(),
        tools.prefs.shader_args.clone(),
    );
    let start = group(
        "icons/sliders.svg",
        ex.chart3,
        "启动设置",
        vec![
            line(
                "预设",
                match tools.prefs.active_preset.trim() {
                    "" => "为一组选项、启动参数和环境变量命名并保存。".to_owned(),
                    name => format!("正在使用 {name}。"),
                },
                true,
                p,
            )
            .child(button(
                "tools-presets",
                "打开",
                Some(Box::new(move |this, _, cx| {
                    this.open_options(&presets_id, cx);
                    if let Some(view) = this.options_view.as_mut() {
                        view.page = Some(Page::Presets);
                    }
                })),
                p,
                cx,
            )),
            line(
                "启动参数",
                if args.is_empty() {
                    "启动时传递给移植版的附加参数。当前未设置。".to_owned()
                } else {
                    format!("当前：{args}")
                },
                false,
                p,
            )
            .child(button(
                "tools-edit-args",
                "修改",
                Some(Box::new(move |this, window, cx| {
                    this.open_dialog(
                        DialogState::prompt(
                            "启动参数",
                            "这些参数会附加到移植版自带的参数之后，除非预设将其替换。",
                            &["参数"],
                            &[&args],
                            "保存",
                            DialogAction::LaunchArgs {
                                port_id: args_id.clone(),
                            },
                        ),
                        window,
                        cx,
                    );
                })),
                p,
                cx,
            )),
            line(
                "环境变量",
                match tools.prefs.env.len() {
                    0 => "部分指南会要求设置环境变量，格式为 NAME=value。当前未设置。".to_owned(),
                    1 => "此移植版已设置 1 个环境变量。".to_owned(),
                    count => format!("此移植版已设置 {count} 个环境变量。"),
                },
                false,
                p,
            )
            .child(button(
                "tools-edit-env",
                "修改",
                Some(Box::new(move |this, window, cx| {
                    let mut dialog = DialogState::prompt(
                        "环境变量",
                        "每行填写一个 NAME=value。按 Enter 换行，按 Ctrl+Enter 保存。",
                        &["变量"],
                        &[&env_text],
                        "保存",
                        DialogAction::EnvVars {
                            port_id: env_id.clone(),
                        },
                    )
                    .with_multiline(&[0]);
                    if let Some(field) = dialog.fields.first_mut() {
                        field.value = env_text.clone();
                    }
                    this.open_dialog(dialog, window, cx);
                })),
                p,
                cx,
            )),
            line(
                "着色器命令",
                if shader_exe.trim().is_empty() {
                    "仅适用于无法自行准备着色器的移植版。".to_owned()
                } else {
                    format!("当前：{} {}", shader_exe.trim(), shader_args.trim())
                },
                false,
                p,
            )
            .child(button(
                "tools-edit-shader",
                "修改",
                Some(Box::new(move |this, window, cx| {
                    this.open_dialog(
                        DialogState::prompt(
                            "着色器命令",
                            "移植版没有内置准备方式时，点击“准备着色器”将运行此程序。",
                            &["程序", "参数"],
                            &[&shader_exe, &shader_args],
                            "保存",
                            DialogAction::ShaderCommand {
                                port_id: shader_id.clone(),
                            },
                        ),
                        window,
                        cx,
                    );
                })),
                p,
                cx,
            )),
        ],
        p,
    );

    // ---- shortcuts ----
    let (shortcut, steam) = (id.clone(), id.clone());
    let shortcuts = group(
        "icons/arrow-up-right.svg",
        ex.chart1,
        "其他启动方式",
        vec![
            line(
                "桌面快捷方式",
                need("可以直接启动此移植版，无需先打开 ViceLauncher。"),
                true,
                p,
            )
            .child(button(
                "tools-shortcut",
                "创建",
                when(
                    installed,
                    Box::new(move |this, _, cx| this.open_desktop_shortcut(&shortcut, cx)),
                ),
                p,
                cx,
            )),
            line(
                "Steam 库",
                if in_steam {
                    "此移植版已加入 Steam 库。".to_owned()
                } else {
                    need("将移植版及其封面添加到 Steam，重启 Steam 后即可查看。")
                },
                false,
                p,
            )
            .child(button(
                "tools-steam",
                if in_steam { "移除" } else { "添加" },
                when(
                    installed || in_steam,
                    Box::new(move |this, _, cx| this.toggle_steam(Some(&steam), cx)),
                ),
                p,
                cx,
            )),
        ],
        p,
    );

    // ---- folders ----
    let port_folder = id.clone();
    let change_folder = id.clone();
    let own = vl_services::store::own_copy(settings, &id);
    let place = match &own {
        Some(own) => format!("本地副本：{}", own.folder.display()),
        None => need("此移植版的安装位置。"),
    };
    let can_move = vl_services::store::recipe_for_id(&app.snapshot.catalog, &id)
        .is_some_and(|recipe| vl_services::own_ports::supported(&recipe));
    let mut folders = vec![
        line("移植版文件", place, true, p)
            .children(can_move.then(|| {
                button(
                    "tools-own-folder",
                    if own.is_some() {
                        "修改"
                    } else {
                        "使用本地副本"
                    },
                    Some(Box::new(move |this, _, cx| {
                        this.pick_port_folder(&change_folder, cx);
                    })),
                    p,
                    cx,
                )
            }))
            .child(button(
                "tools-open-port",
                "打开",
                when(
                    installed || own.is_some(),
                    Box::new(move |this, _, cx| this.open_port_folder(&port_folder, cx)),
                ),
                p,
                cx,
            )),
    ];
    for (button_id, title, dir) in [
        ("tools-open-saves", "存档", save_dir),
        ("tools-open-logs", "日志", logs_dir),
        ("tools-open-reports", "游戏报告", reports_dir),
        ("tools-open-exports", "已导出的存档", exports_dir),
    ] {
        folders.push(
            line(title, dir.display().to_string(), false, p).child(button(
                button_id,
                "打开",
                Some(Box::new(move |this, _, cx| this.open_tool_folder(&dir, cx))),
                p,
                cx,
            )),
        );
    }
    let folders = group("icons/folder.svg", p.warn, "文件夹", folders, p);

    // ---- where it comes from ----
    let custom = tools.repo_override.trim().to_owned();
    let (change, original) = (id.clone(), id.clone());
    let mut link = line(
        "下载链接",
        if custom.is_empty() {
            "默认使用移植版的项目主页。项目迁移后可在这里修改链接。".to_owned()
        } else {
            format!("当前：{custom}")
        },
        true,
        p,
    );
    if !custom.is_empty() {
        link = link.child(button(
            "tools-repo-clear",
            "恢复原链接",
            Some(Box::new(move |this, _, cx| {
                this.clear_repo_override(&original, cx);
            })),
            p,
            cx,
        ));
    }
    let source = group(
        "icons/github.svg",
        ink,
        "下载来源",
        vec![link.child(button(
            "tools-repo-change",
            "修改",
            Some(Box::new(move |this, window, cx| {
                this.open_dialog(
                    DialogState::prompt(
                        "下载链接",
                        "填写“所有者/仓库名”或完整网址，留空则使用原始链接。",
                        &["项目"],
                        &[&custom],
                        "保存",
                        DialogAction::RepoOverride {
                            port_id: change.clone(),
                        },
                    ),
                    window,
                    cx,
                );
            })),
            p,
            cx,
        ))],
        p,
    );

    let column = |side: usize, cards: Vec<Div>| {
        div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .children(cards.into_iter().enumerate().map(move |(at, card)| {
                widgets::rise(card, format!("tools-in-{side}-{at}"), at * 2 + side)
            }))
    };
    let content = if app.window_width.get() >= WIDE {
        let mut left: Vec<Div> = live.into_iter().collect();
        left.extend([fix, saves, shortcuts]);
        div()
            .flex()
            .items_start()
            .gap(px(16.0))
            .child(column(0, left))
            .child(column(1, vec![start, folders, source]))
    } else {
        let mut all: Vec<Div> = live.into_iter().collect();
        all.extend([fix, saves, start, shortcuts, folders, source]);
        div().flex().child(column(0, all))
    };
    let body = div()
        .id("tools-scroll")
        .size_full()
        .overflow_y_scroll()
        .px(px(24.0))
        .py(px(20.0))
        .flex()
        .justify_center()
        .items_start()
        .child(content.w_full().max_w(px(1240.0)));

    let chip = if running {
        widgets::status_chip("运行中", widgets::Tone::Success, p)
    } else if installed {
        widgets::status_chip("已安装", widgets::Tone::Success, p)
    } else {
        widgets::status_chip("未安装", widgets::Tone::Neutral, p)
    };
    port_screen::frame(app, Part::Tools, &id, vec![chip], body, p, cx)
}
