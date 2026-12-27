//! The error screen: what happened, newer versions to try first, fixes, and only then a report.
use super::pad::PadFocusExt;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px, rgb, svg};
use vl_services::failure as svc;

use super::app::LauncherApp;
use super::palette::Palette;
use super::widgets;

const CHECK_PORT: &str = "bg:update-check-failed-port";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureFix {
    RetryInstall,
    TryAgain,
    TurnOffMod,
    PlayWithoutMods,
    OpenPortFolder,
    OpenLatestLog,
    CheckTools,
    InstallVcRuntime,
}

impl FailureFix {
    fn label(self) -> &'static str {
        match self {
            Self::RetryInstall => "重试安装",
            Self::TryAgain => "重试",
            Self::TurnOffMod => "停用此模组",
            Self::PlayWithoutMods => "禁用模组启动",
            Self::OpenPortFolder => "打开移植版文件夹",
            Self::OpenLatestLog => "打开最新日志",
            Self::CheckTools => "检查工具",
            Self::InstallVcRuntime => "安装 VC++ 运行库",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::RetryInstall => "重新下载并安装此移植版。",
            Self::TryAgain => "再次启动此移植版。",
            Self::TurnOffMod => "停用提示中提到的模组，同时保留其文件。",
            Self::PlayWithoutMods => "临时停用所有模组并启动一次游戏，确认问题是否由模组引起。",
            Self::OpenPortFolder => "查看此移植版的文件。",
            Self::OpenLatestLog => "查看移植版最后写入的日志。",
            Self::CheckTools => "检查运行库和工具是否齐全。",
            Self::InstallVcRuntime => "安装移植版所需的 Microsoft 运行库。",
        }
    }

    fn primary(self) -> bool {
        matches!(
            self,
            Self::RetryInstall | Self::TryAgain | Self::TurnOffMod | Self::InstallVcRuntime
        )
    }
}

#[derive(Debug, Clone)]
pub struct FailureView {
    pub port_id: String,
    pub title: String,
    pub header: String,
    pub subtitle: String,
    pub details: String,
    pub status: String,
    pub offer_issue: bool,
    pub external_url: String,
    pub port_report_url: String,
    pub fixes: Vec<FailureFix>,
    /// The mod that the port's last output blames.
    pub mod_id: Option<String>,
}

fn repo_web_url(repo: &str, homepage: &str) -> Option<String> {
    let trimmed = repo.trim();
    let url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_owned()
    } else if let Some(rest) = trimmed.strip_prefix("rad:") {
        let (id, host) = rest
            .split_once('@')
            .map(|(id, host)| (id.trim(), host.trim()))
            .unwrap_or((rest.trim(), "iris.radicle.network"));
        if id.is_empty() {
            homepage.trim().to_owned()
        } else {
            format!("https://{host}/rad:{id}")
        }
    } else if !trimmed.is_empty() {
        super::actions::repo_web(trimmed)
    } else {
        homepage.trim().to_owned()
    };
    (!url.is_empty()).then_some(url)
}

impl LauncherApp {
    pub fn show_failure_view(&mut self, view: FailureView, cx: &mut Context<Self>) {
        self.look_for_newer(&view.port_id, cx);
        self.failure_view = Some(view);
        self.dialog_needs_focus = true;
        self.review_view = None;
        self.search_target = None;
        self.launch_menu = None;
    }

    /// An error that a newer version fixes is not worth a report, so both are looked up now.
    fn look_for_newer(&mut self, port_id: &str, cx: &mut Context<Self>) {
        self.start_app_update_check(cx);
        let Some(row) = self.ports.find(port_id).filter(|row| row.installed) else {
            return;
        };
        let (id, installed) = (row.id.clone(), row.installed_ref.clone());
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let results = self.port_update_results.clone();
        self.start_task(
            CHECK_PORT,
            "正在检查移植版是否有更新",
            None,
            vl_services::progress::RefreshKind::None,
            cx,
            move |_| {
                if let Ok(info) = vl_services::updater::check_port_update(
                    &local_root,
                    &settings,
                    &catalog,
                    &id,
                    &installed,
                ) && let Ok(mut map) = results.lock()
                {
                    map.insert(id, info);
                }
                Ok(String::new())
            },
        );
    }

    fn set_failure_status(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        if let Some(view) = self.failure_view.as_mut() {
            view.status = text.into();
        }
        cx.notify();
    }

    pub fn handle_task_failure(
        &mut self,
        task: &str,
        port: Option<&str>,
        message: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let prefix = task.split(':').next().unwrap_or("");
        let port_id = port
            .map(str::to_owned)
            .or_else(|| {
                task.split_once(':')
                    .map(|(_, rest)| rest.split(':').next().unwrap_or("").to_owned())
            })
            .unwrap_or_default();
        if port_id.is_empty() {
            return false;
        }
        let is_launch = prefix == "launch";
        let is_install = matches!(prefix, "install" | "update");
        if !is_launch && !is_install {
            return false;
        }
        let row = self.ports.find(&port_id).cloned();
        let name = row
            .as_ref()
            .map(|row| row.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| port_id.clone());
        let repo = row
            .as_ref()
            .map(|row| row.repo.trim().to_owned())
            .unwrap_or_default();
        let homepage = row
            .as_ref()
            .and_then(|row| row.recipe.as_ref())
            .map(|recipe| recipe.homepage.trim().to_owned())
            .unwrap_or_default();
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let rig = self.ports.rig.clone();
        let mut log_tail = svc::task_log_tail(&self.log_lines, task, 80);
        if log_tail.trim().is_empty() {
            log_tail = svc::port_log_fallback_tail(&local_root, &settings, &port_id, 80);
        }
        let log_tail_for_body = if log_tail.trim().is_empty() {
            String::new()
        } else {
            log_tail.clone()
        };
        if is_install {
            let info = svc::classify_install(message);
            if info.offer_issue() {
                let stage = "Install failed";
                let title = svc::issue_title(stage, &name);
                let body = svc::issue_body(
                    stage,
                    &port_id,
                    &name,
                    &repo,
                    message,
                    &svc::tail(&log_tail_for_body, 40),
                    &settings,
                    &rig,
                    &local_root,
                );
                self.show_failure_view(
FailureView {
                    port_id,
                    title,
                    header: "出现问题".to_owned(),
                    subtitle: format!(
                        "{name} 安装失败。请先尝试以下步骤。如果问题仍然存在，可以提交已生成的报告。"
                    ),
                    details: body,
                    status: String::new(),
                    offer_issue: true,
                    external_url: String::new(),
                    port_report_url: String::new(),
                    fixes: Vec::new(),
                    mod_id: None,
                },
cx,
);
                return true;
            }
            let stripped = svc::strip(message);
            let mut details = format!(
                "{name}（{repo}）安装失败。\n\n{}。\n\n{}\n\n{}\n\n错误信息：\n{}",
                info.display_reason,
                info.explanation,
                info.advice,
                stripped.trim()
            );
            if !log_tail_for_body.trim().is_empty() {
                details.push_str(&format!(
                    "\n\n日志末尾（已移除颜色代码）：\n{}",
                    svc::tail(&log_tail_for_body, 80)
                ));
            }
            let header = if info.kind == svc::FailureKind::Port {
                "问题出在移植版项目中"
            } else {
                "请检查本机环境或网络连接"
            };
            let mut fixes = vec![
                FailureFix::RetryInstall,
                FailureFix::OpenPortFolder,
                FailureFix::OpenLatestLog,
                FailureFix::CheckTools,
            ];
            if info.needs_vc_runtime {
                fixes.insert(0, FailureFix::InstallVcRuntime);
            }
            self.show_failure_view(
                FailureView {
                    port_id,
                    title: format!("{name} 安装失败"),
                    header: header.to_owned(),
                    subtitle: format!("{} {}", info.explanation, info.advice),
                    details,
                    status: String::new(),
                    offer_issue: false,
                    external_url: repo_web_url(&repo, &homepage).unwrap_or_default(),
                    port_report_url: String::new(),
                    fixes,
                    mod_id: None,
                },
                cx,
            );
            return true;
        }
        // Launch failed before the process could run.
        let stage = "Launch failed";
        let title = svc::issue_title(stage, &name);
        let body = svc::issue_body(
            stage,
            &port_id,
            &name,
            &repo,
            message,
            &svc::tail(&log_tail_for_body, 40),
            &settings,
            &rig,
            &local_root,
        );
        let mut details = body.clone();
        if !log_tail_for_body.trim().is_empty() {
            details.push_str(&format!(
                "\nLast output, colour codes removed:\n{}",
                svc::tail(&log_tail_for_body, 80)
            ));
        }
        let installed = row.as_ref().is_some_and(|row| row.installed);
        let mut fixes = Vec::new();
        if installed {
            fixes.push(FailureFix::TryAgain);
        }
        fixes.push(FailureFix::OpenPortFolder);
        fixes.push(FailureFix::OpenLatestLog);
        self.show_failure_view(
FailureView {
            port_id,
            title,
            header: "出现问题".to_owned(),
            subtitle: format!(
                "{name} 启动失败。请先尝试以下步骤。如果问题仍然存在，可以提交已生成的报告。"
            ),
            details,
            status: String::new(),
            offer_issue: true,
            external_url: String::new(),
            port_report_url: String::new(),
            fixes,
            mod_id: None,
        },
cx,
);
        true
    }

    pub fn show_launch_failure(
        &mut self,
        port_id: &str,
        exit_code: i32,
        elapsed_secs: u64,
        output: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.ports.find(port_id).cloned() else {
            return;
        };
        let name = if row.name.trim().is_empty() {
            port_id.to_owned()
        } else {
            row.name.clone()
        };
        let repo = row.repo.trim().to_owned();
        let homepage = row
            .recipe
            .as_ref()
            .map(|recipe| recipe.homepage.trim().to_owned())
            .unwrap_or_default();
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let rig = self.ports.rig.clone();
        let mut info = svc::classify(exit_code, output);
        let mods_on = self.mods.on_port(port_id).any(|item| !item.off);
        let suspect = vl_services::mod_sets::suspect(&local_root, port_id, output);
        if let Some(suspect) = &suspect {
            info.explanation = format!(
                "移植版最后的输出提到了模组 {}：“{}”",
                suspect.name, suspect.line
            );
            info.advice =
                "请停用该模组后重试。模组文件会保留，可在“模组”的“已安装”页面重新启用。"
                    .to_owned();
        }
        if info.offer_issue() && suspect.is_none() {
            let cleaned_output = svc::strip(output);
            let last_line = cleaned_output
                .split('\n')
                .rev()
                .map(|line| line.trim())
                .find(|line| !line.is_empty())
                .unwrap_or("no output")
                .to_owned();
            let stage = "Launch failed";
            let title = svc::issue_title(stage, &name);
            let error = format!("Exit code {exit_code}: {last_line}");
            let body = svc::issue_body(
                stage,
                port_id,
                &name,
                &repo,
                &error,
                &svc::tail(output, 40),
                &settings,
                &rig,
                &local_root,
            );
            self.show_failure_view(
FailureView {
                port_id: port_id.to_owned(),
                title,
                header: "出现问题".to_owned(),
                subtitle: format!(
                    "{name} 启动失败。请先尝试以下步骤。如果问题仍然存在，可以提交已生成的报告。"
                ),
                details: body,
                status: String::new(),
                offer_issue: true,
                external_url: String::new(),
                port_report_url: String::new(),
                fixes: if mods_on {
                    vec![FailureFix::PlayWithoutMods]
                } else {
                    Vec::new()
                },
                mod_id: None,
            },
cx,
);
            self.dialog_needs_focus = true;
            cx.notify();
            return;
        }
        let code = exit_code as u32;
        let history = svc::history_note(&local_root, exit_code, output);
        let mut details = format!(
            "{name}（{repo}）启动失败。\n退出代码 {exit_code}（0x{code:08X}）- {}。\n已运行 {elapsed_secs} 秒。\n\n{}\n\n{}",
            info.display_reason, info.explanation, info.advice
        );
        if let Some(history) = history {
            details.push_str(&format!("\n\n{history}\n"));
        }
        let tail = svc::tail(output, 300);
        details.push_str("\n\n最后的输出（已移除颜色代码）：\n");
        details.push_str(if tail.trim().is_empty() {
            "（无输出）"
        } else {
            &tail
        });
        let header = if suspect.is_some() {
            "游戏可能因模组而停止运行"
        } else if info.kind == svc::FailureKind::Port {
            "问题出在移植版中"
        } else {
            "缺少运行所需的依赖项"
        };
        let mut fixes = Vec::new();
        if info.needs_vc_runtime {
            fixes.push(FailureFix::InstallVcRuntime);
        }
        if suspect.is_some() {
            fixes.push(FailureFix::TurnOffMod);
        }
        fixes.push(FailureFix::TryAgain);
        if mods_on {
            fixes.push(FailureFix::PlayWithoutMods);
        }
        fixes.push(FailureFix::OpenPortFolder);
        fixes.push(FailureFix::OpenLatestLog);
        let port_report_url = svc::port_crash_url(
            port_id,
            &name,
            exit_code,
            output,
            &settings,
            &rig,
            &local_root,
        );
        self.show_failure_view(
            FailureView {
                port_id: port_id.to_owned(),
                title: format!("{name} 启动失败"),
                header: header.to_owned(),
                subtitle: format!("{} {}", info.explanation, info.advice),
                details,
                status: String::new(),
                offer_issue: false,
                external_url: repo_web_url(&repo, &homepage).unwrap_or_default(),
                port_report_url,
                fixes,
                mod_id: suspect.map(|suspect| suspect.mod_id),
            },
            cx,
        );
        self.dialog_needs_focus = true;
        cx.notify();
    }

    pub fn run_failure_fix(&mut self, fix: FailureFix, cx: &mut Context<Self>) {
        let Some(view) = self.failure_view.take() else {
            return;
        };
        let port_id = view.port_id;
        match fix {
            FailureFix::RetryInstall => {
                if let Some(recipe) =
                    vl_services::store::recipe_for_id(&self.snapshot.catalog, &port_id)
                {
                    self.install_port(&port_id, &recipe, cx);
                } else {
                    self.show_info("缺少安装配置", "此移植版没有安装配置。");
                }
            }
            FailureFix::TryAgain => {
                self.launch_port(&port_id, false, cx);
            }
            FailureFix::TurnOffMod => {
                if let Some(mod_id) = view.mod_id {
                    self.switch_mod_action(&mod_id, &port_id, false, cx);
                }
            }
            FailureFix::PlayWithoutMods => {
                self.launch_port(&port_id, true, cx);
            }
            FailureFix::OpenPortFolder => {
                self.open_port_folder(&port_id, cx);
            }
            FailureFix::OpenLatestLog => {
                let local_root = self.snapshot.local_root.clone();
                let settings = self.snapshot.settings.clone();
                match svc::latest_port_log(&local_root, &settings, &port_id) {
                    Some(path) => {
                        if let Err(error) = vl_platform::open_path(&path) {
                            self.show_info("无法打开日志", error);
                        }
                    }
                    None => self.show_info("暂无日志", "此移植版尚未生成日志文件。"),
                }
            }
            FailureFix::CheckTools => {
                self.options_view = None;
                self.tools = None;
                self.select_app_tab(super::state::Tab::Settings, cx);
            }
            FailureFix::InstallVcRuntime => {
                self.install_dep("vcredist", "Visual C++ 运行库", cx);
            }
        }
        cx.notify();
    }

    pub fn failure_action_open_issue(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.failure_view.clone() else {
            return;
        };
        let result = if !view.external_url.is_empty() {
            vl_platform::open_url(&view.external_url)
        } else {
            svc::open_issue(&view.title, &view.details)
        };
        match result {
            Ok(()) => {
                let message = if view.external_url.is_empty() {
                    "已在浏览器中打开，请检查内容后再提交。"
                } else {
                    "已在浏览器中打开移植版项目页面。"
                };
                self.set_failure_status(message, cx);
            }
            Err(error) => {
                self.set_failure_status(format!("无法打开浏览器：{error}"), cx)
            }
        }
    }

    pub fn failure_action_search(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.failure_view.clone() else {
            return;
        };
        let url = svc::search_issues_url(&view.details, &view.title);
        match vl_platform::open_url(&url) {
            Ok(()) => self.set_failure_status(
                "已打开问题搜索页。提交新问题前请先查看已有问题。",
                cx,
            ),
            Err(error) => {
                self.set_failure_status(format!("无法打开浏览器：{error}"), cx)
            }
        }
    }

    pub fn failure_action_port_report(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.failure_view.clone() else {
            return;
        };
        if view.port_report_url.is_empty() {
            return;
        }
        match vl_platform::open_url(&view.port_report_url) {
            Ok(()) => self.set_failure_status(
                "已打开移植版崩溃报告表单，退出代码和日志已填好。",
                cx,
            ),
            Err(error) => {
                self.set_failure_status(format!("无法打开浏览器：{error}"), cx)
            }
        }
    }

    pub fn failure_action_copy(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.failure_view.clone() else {
            return;
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(view.details));
        self.set_failure_status("已复制详细信息。", cx);
    }

    pub fn failure_action_diagnostics(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.failure_view.clone() else {
            return;
        };
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let message =
            match svc::save_diagnostics(&local_root, &settings, &view.port_id, &view.details) {
                Some(path) => format!("已保存至 {}", path.display()),
                None => "无法写入诊断文件。".to_owned(),
            };
        self.set_failure_status(message, cx);
    }

    pub fn close_failure_view(&mut self, cx: &mut Context<Self>) {
        self.failure_view = None;
        cx.notify();
    }
}

/// What to update before a report is worth sending.
struct Newer {
    text: String,
    /// The port to update; `None` is the launcher itself.
    port: Option<String>,
}

fn newer_versions(app: &LauncherApp, port_id: &str) -> Vec<Newer> {
    let mut found = Vec::new();
    if let Some(info) = &app.app_update {
        found.push(Newer {
            text: format!(
                "ViceLauncher {} 已发布，当前版本为 {}。",
                info.version.trim_start_matches(['v', 'V']),
                env!("CARGO_PKG_VERSION")
            ),
            port: None,
        });
    }
    if let Some(row) = app.ports.find(port_id).filter(|row| row.installed)
        && let Some(info) = app
            .port_update_info(port_id)
            .filter(|info| info.update_available)
    {
        found.push(Newer {
            text: format!(
                "{} {} 已发布，当前版本为 {}。",
                row.name,
                vl_services::updater::short(&info.latest),
                vl_services::updater::short(row.installed_ref.trim())
            ),
            port: Some(port_id.to_owned()),
        });
    }
    found
}

fn section(title: &'static str, p: &Palette) -> Div {
    div().flex().flex_col().gap(px(8.0)).child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text))
            .child(title),
    )
}

/// One line of advice with its button.
fn advice(text: impl Into<SharedString>, button: impl IntoElement, p: &Palette) -> Div {
    widgets::panel_card(p, 10.0)
        .p(px(12.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(rgb(p.text))
                .child(text.into()),
        )
        .child(div().flex_none().child(button))
}

pub fn render(app: &mut LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(view) = app.failure_view.clone() else {
        return div().into_any_element();
    };
    let small = |text: String| {
        div()
            .text_size(px(11.0))
            .line_height(px(16.0))
            .text_color(rgb(p.muted))
            .child(text)
    };
    let newer = newer_versions(app, &view.port_id);
    let checking = ["bg:app-update", CHECK_PORT]
        .iter()
        .any(|task| app.tasks.contains_key(*task));
    let update_first = !newer.is_empty();

    let mut steps = section("先检查更新", p);
    for (index, item) in newer.iter().enumerate() {
        let port = item.port.clone();
        steps = steps.child(advice(
            item.text.clone(),
            widgets::action_button(
                SharedString::from(format!("failure-update-{index}")),
                Some("icons/download.svg"),
                "更新",
                true,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| match &port {
                Some(port) => {
                    this.failure_view = None;
                    this.update_now(port, cx);
                }
                None => {
                    this.offer_app_update();
                    cx.notify();
                }
            }))
            .pad_focus(),
            p,
        ));
    }
    steps = steps.child(small(if update_first {
        "新版本可能已经修复此问题。请先更新并重试，再决定是否提交报告。"
            .to_owned()
    } else if checking {
        "正在检查新版本…".to_owned()
    } else {
        "暂无可用更新。".to_owned()
    }));

    let mut fixes = section("尝试以下方法", p);
    for (index, fix) in view.fixes.iter().enumerate() {
        let fix = *fix;
        fixes = fixes.child(advice(
            fix.about(),
            widgets::action_button(
                SharedString::from(format!("failure-fix-{index}")),
                None,
                fix.label(),
                fix.primary() && !update_first,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| this.run_failure_fix(fix, cx)))
            .pad_focus(),
            p,
        ));
    }

    let mut report = section("问题仍未解决？", p);
    let mut buttons = div().flex().flex_wrap().gap(px(8.0));
    if view.offer_issue {
        report = report.child(small(
            "向 ViceLauncher 提交报告前，请先查看已知问题。GitHub 将在浏览器中打开，只有你在网页上确认提交后才会发送报告。用户名和文件夹路径将替换为占位符。"
                .to_owned(),
        ));
        buttons = buttons
            .child(
                widgets::action_button(
                    "failure-search",
                    Some("icons/search.svg"),
                    "已知问题",
                    false,
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| this.failure_action_search(cx)))
                .pad_focus(),
            )
            .child(
                widgets::action_button(
                    "failure-issue",
                    Some("icons/github.svg"),
                    if update_first {
                        "仍要报告"
                    } else {
                        "报告问题"
                    },
                    !update_first && view.fixes.is_empty(),
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| this.failure_action_open_issue(cx)))
                .pad_focus(),
            );
    } else {
        report = report.child(small(
            "此问题需要移植版开发者修复，请向他们反馈。"
                .to_owned(),
        ));
        if !view.external_url.is_empty() {
            buttons = buttons.child(
                widgets::action_button(
                    "failure-port-page",
                    Some("icons/arrow-up-right.svg"),
                    "打开移植版项目页面",
                    false,
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| this.failure_action_open_issue(cx)))
                .pad_focus(),
            );
        }
        if !view.port_report_url.is_empty() {
            buttons = buttons.child(
                widgets::action_button(
                    "failure-port-report",
                    Some("icons/github.svg"),
                    "提交崩溃报告",
                    false,
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| this.failure_action_port_report(cx)))
                .pad_focus(),
            );
        }
    }
    report = report.child(buttons);

    let header = div()
        .flex_none()
        .px(px(24.0))
        .py(px(24.0))
        .border_b_1()
        .border_color(rgb(p.line))
        .flex()
        .items_start()
        .gap(px(16.0))
        .child(
            svg()
                .path("icons/alert.svg")
                .flex_none()
                .size(px(28.0))
                .text_color(rgb(p.warn)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(view.header.clone()),
                )
                .child(
                    div()
                        .mt(px(4.0))
                        .max_w(px(860.0))
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(rgb(p.muted))
                        .child(view.subtitle.clone()),
                ),
        )
        .child(
            widgets::action_button("failure-close", None, "关闭", false, p)
                .flex_none()
                .on_click(cx.listener(|this, _, _, cx| this.close_failure_view(cx)))
                .pad_focus(),
        );

    let left = div()
        .id("failure-steps")
        .flex_none()
        .w(px(440.0))
        .h_full()
        .overflow_y_scroll()
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(24.0))
        .border_r_1()
        .border_color(rgb(p.line))
        .child(steps)
        .when(!view.fixes.is_empty(), |left| left.child(fixes))
        .child(report);

    let right = div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex_none()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(if view.offer_issue {
                            "报告内容"
                        } else {
                            "详细信息"
                        }),
                )
                .child(
                    widgets::ghost_button("failure-copy", "复制", p)
                        .on_click(cx.listener(|this, _, _, cx| this.failure_action_copy(cx)))
                        .pad_focus(),
                )
                .child(
                    widgets::ghost_button("failure-diagnostics", "保存到文件", p)
                        .on_click(cx.listener(|this, _, _, cx| this.failure_action_diagnostics(cx)))
                        .pad_focus(),
                ),
        )
        .child(
            div()
                .id("failure-details-scroll")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .rounded(px(10.0))
                .bg(rgb(p.panel))
                .border_1()
                .border_color(rgb(p.line))
                .p(px(12.0))
                .font_family(super::fonts::mono())
                .text_size(px(11.0))
                .line_height(px(16.0))
                .text_color(rgb(p.text))
                .whitespace_normal()
                .child(view.details.clone()),
        )
        .when(!view.status.is_empty(), |right| {
            right.child(small(view.status.clone()).flex_none())
        });

    div()
        .id("failure-backdrop")
        .occlude()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(p.window))
        .child(header)
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .flex()
                .child(left)
                .child(right),
        )
        .into_any_element()
}
