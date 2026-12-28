//! Finding things by typing: the Ctrl+K window, and the list of settings it shares with Settings.

use super::pad::PadFocusExt;
use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, KeyDownEvent, Role, SharedString, div, px, rgb, svg};

use super::actions::PrimaryDoes;
use super::app::LauncherApp;
use super::palette::{Palette, THEME_OPTIONS};
use super::state::{SettingsPage, Tab};
use super::widgets;

const MOST: usize = 9;

/// Every setting by the words on its row, the page it is on, and other words people try.
pub const SETTINGS: [(&str, SettingsPage, &str); 35] = [
    (
        "游戏文件夹",
        SettingsPage::General,
        "game folder gta vi path location 路径 位置",
    ),
    (
        "移植版文件夹",
        SettingsPage::General,
        "ports folder workspace install path location 工作区 安装 路径 位置",
    ),
    (
        "输出文件夹",
        SettingsPage::General,
        "output folder reports exports path 报告 导出 路径",
    ),
    (
        "缓存文件夹",
        SettingsPage::General,
        "cache folder shader pipeline path 着色器 管线 路径",
    ),
    (
        "启动时打开的页面",
        SettingsPage::General,
        "opens on start tab play ports 首页 开始游戏 移植版",
    ),
    (
        "启动移植版时最小化",
        SettingsPage::General,
        "minimise when a port starts launch window focus 窗口 焦点",
    ),
    (
        "控制台窗口",
        SettingsPage::General,
        "console window output performance live 输出 性能 实时",
    ),
    (
        "新移植版通知",
        SettingsPage::General,
        "new port notifications notify alert 提醒",
    ),
    (
        "在系统托盘中继续运行",
        SettingsPage::General,
        "keep running in the tray close background 关闭 后台",
    ),
    (
        "使用手柄操作启动器",
        SettingsPage::General,
        "controller moves the launcher gamepad navigation 导航",
    ),
    (
        "匿名共享",
        SettingsPage::General,
        "anonymous sharing privacy vice board reviews data 隐私 评价 数据 分享",
    ),
    (
        "主题",
        SettingsPage::Appearance,
        "theme colour color dark light nord dracula look 配色 深色 浅色 外观",
    ),
    (
        "圣诞装饰",
        SettingsPage::Appearance,
        "christmas decorations winter snow lights festive 冬季 雪花 灯光 节日",
    ),
    (
        "减少动态效果",
        SettingsPage::Accessibility,
        "reduce motion animation transitions 动画 过渡",
    ),
    (
        "高对比度",
        SettingsPage::Accessibility,
        "high contrast borders vision 边框 视力",
    ),
    (
        "色盲友好状态配色",
        SettingsPage::Accessibility,
        "colour-blind status colours color vision 色觉 色弱",
    ),
    (
        "减少背景效果",
        SettingsPage::Accessibility,
        "reduce background effects glow banner gradient 光晕 横幅 渐变",
    ),
    (
        "粗体文本",
        SettingsPage::Accessibility,
        "bold text font weight 字体 字重 加粗",
    ),
    (
        "启动时检查更新",
        SettingsPage::Updates,
        "check for updates on start refresh interval 刷新 间隔",
    ),
    (
        "自动安装移植版更新",
        SettingsPage::Updates,
        "install port updates by itself automatic auto update 升级",
    ),
    (
        "启动器更新",
        SettingsPage::Updates,
        "launcher updates app version 应用 版本 升级",
    ),
    (
        "显卡",
        SettingsPage::Runtime,
        "graphics card gpu adapter fit nvidia amd intel 适配度 显示适配器",
    ),
    (
        "运行库",
        SettingsPage::Runtime,
        "runtime packs git python visual c++ dependencies install nvidia shader heap crash 依赖 安装 着色器 内存 崩溃",
    ),
    (
        "清理缓存",
        SettingsPage::Cache,
        "clear caches shader disk space delete reset 着色器 磁盘 空间 删除 重置",
    ),
    (
        "自动备份存档",
        SettingsPage::Saves,
        "automatic save backups before after 启动前 退出后",
    ),
    (
        "保留的备份数量",
        SettingsPage::Saves,
        "how many backups to keep limit 限制 存档",
    ),
    (
        "游戏报告",
        SettingsPage::Statistics,
        "session reports fps record stats 帧率 游戏记录 统计",
    ),
    (
        "游戏截图",
        SettingsPage::Statistics,
        "session screenshots pictures interval 图片 间隔",
    ),
    (
        "CPU、内存和显存采样",
        SettingsPage::Statistics,
        "cpu ram and vram sampling system hardware 系统 硬件 处理器",
    ),
    (
        "网络代理",
        SettingsPage::Advanced,
        "network proxy http address 地址",
    ),
    (
        "MCP 控制",
        SettingsPage::Advanced,
        "mcp control claude opencode assistant server 助手 服务",
    ),
    (
        "移植版来源",
        SettingsPage::Advanced,
        "port source portwatch source 数据源",
    ),
    (
        "日志",
        SettingsPage::Advanced,
        "logs debug trace level 调试 跟踪 级别",
    ),
    (
        "关于",
        SettingsPage::Advanced,
        "about version licence 版本 许可",
    ),
    (
        "回退到旧版",
        SettingsPage::Advanced,
        "revert to legacy old version downgrade go back 2.6.5 降级 旧版本",
    ),
];

/// How well `text` answers `query`; every word has to be somewhere in it.
pub fn rank(query: &str, title: &str, extra: &str) -> Option<u32> {
    let title = title.to_lowercase();
    let extra = extra.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .try_fold(0, |sum, word| {
            let points = if title.starts_with(word) {
                0
            } else if title.split_whitespace().any(|part| part.starts_with(word)) {
                1
            } else if title.contains(word) {
                2
            } else if extra.contains(word) {
                4
            } else {
                return None;
            };
            Some(sum + points)
        })
}

pub fn find_settings(query: &str) -> Vec<(&'static str, SettingsPage)> {
    let mut found: Vec<_> = SETTINGS
        .iter()
        .filter_map(|(title, page, extra)| {
            let words = format!("{extra} {}", page.label());
            Some((rank(query, title, &words)?, *title, *page))
        })
        .collect();
    found.sort_by_key(|(points, _, _)| *points);
    found
        .into_iter()
        .map(|(_, title, page)| (title, page))
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
enum Go {
    Port(String),
    Launch(String),
    Tab(Tab),
    Setting(SettingsPage),
    Theme(&'static str),
    Refresh,
    UpdateAll,
}

#[derive(Debug, Clone)]
struct Hit {
    title: String,
    detail: String,
    icon: &'static str,
    go: Go,
}

#[derive(Debug, Clone, Default)]
pub struct QuickFind {
    query: String,
    selected: usize,
}

impl LauncherApp {
    pub(super) fn toggle_quick_find(&mut self, cx: &mut Context<Self>) {
        self.quick_find = match self.quick_find {
            Some(_) => None,
            None => Some(QuickFind::default()),
        };
        self.open_dropdown = None;
        self.launch_menu = None;
        self.dialog_needs_focus = true;
        super::pad::reset_focus();
        cx.notify();
    }

    fn quick_hits(&self) -> Vec<Hit> {
        let query = self
            .quick_find
            .as_ref()
            .map_or("", |find| find.query.trim());
        let mut hits: Vec<(u32, Hit)> = Vec::new();
        let mut add = |bias: u32, extra: &str, hit: Hit| {
            if let Some(points) = rank(query, &hit.title, extra) {
                hits.push((points * 10 + bias, hit));
            }
        };
        let hit = |title: &str, detail: &str, icon, go| Hit {
            title: title.to_owned(),
            detail: detail.to_owned(),
            icon,
            go,
        };
        for row in &self.ports.rows {
            if row.installed && self.port_primary_state(row).does == PrimaryDoes::Launch {
                add(
                    0,
                    &format!("{} play launch start 开始游戏 启动 运行", row.id),
                    hit(
                        &format!("启动 {}", row.name),
                        "启动此移植版",
                        "icons/play.svg",
                        Go::Launch(row.id.clone()),
                    ),
                );
            }
            // An empty search is a short menu, not the whole list.
            if !query.is_empty() {
                add(
                    1,
                    &row.id,
                    hit(
                        &row.name,
                        if row.installed {
                            "移植版 · 已安装"
                        } else {
                            "移植版"
                        },
                        "icons/ports.svg",
                        Go::Port(row.id.clone()),
                    ),
                );
            }
        }
        for (title, alias, icon, tab) in [
            ("开始游戏", "Play", "icons/play.svg", Tab::Play),
            ("移植版", "Ports", "icons/ports.svg", Tab::Ports),
            ("模组", "Mods", "icons/mods.svg", Tab::Mods),
            (
                "手柄",
                "Controllers",
                "icons/controller.svg",
                Tab::Controllers,
            ),
            ("统计", "Statistics", "icons/chart.svg", Tab::Statistics),
            ("设置", "Settings", "icons/sliders.svg", Tab::Settings),
        ] {
            add(
                2,
                &format!("{alias} page tab open go 页面 标签页 打开 前往"),
                hit(title, "页面", icon, Go::Tab(tab)),
            );
        }
        add(
            2,
            "refresh the port list reload trackers check 重新加载 检查",
            hit("刷新移植版列表", "操作", "icons/refresh.svg", Go::Refresh),
        );
        add(
            2,
            "update all ports upgrade newest 升级 最新版本",
            hit(
                "更新所有移植版",
                "操作",
                "icons/download.svg",
                Go::UpdateAll,
            ),
        );
        if !query.is_empty() {
            for (title, page, extra) in SETTINGS {
                add(
                    3,
                    extra,
                    hit(
                        title,
                        &format!("设置 · {}", page.label()),
                        page.icon(),
                        Go::Setting(page),
                    ),
                );
            }
            for (id, name) in THEME_OPTIONS {
                add(
                    4,
                    "theme colour color look 主题 颜色 外观",
                    hit(
                        &format!("{name} 主题"),
                        "切换主题",
                        "icons/palette.svg",
                        Go::Theme(id),
                    ),
                );
            }
        }
        hits.sort_by_key(|(points, _)| *points);
        hits.into_iter().take(MOST).map(|(_, hit)| hit).collect()
    }

    pub(super) fn quick_find_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let count = self.quick_hits().len();
        let paste = event.keystroke.modifiers.control && event.keystroke.key == "v";
        let pasted = paste
            .then(|| cx.read_from_clipboard().and_then(|item| item.text()))
            .flatten();
        let Some(find) = self.quick_find.as_mut() else {
            return;
        };
        let modified = event.keystroke.modifiers.control != event.keystroke.modifiers.alt;
        match event.keystroke.key.as_str() {
            "escape" => self.quick_find = None,
            "up" => find.selected = find.selected.checked_sub(1).unwrap_or(count.max(1) - 1),
            "down" | "tab" => find.selected = (find.selected + 1) % count.max(1),
            "enter" => {
                let index = find.selected;
                self.quick_go(index, cx);
            }
            "backspace" => {
                find.query.pop();
                find.selected = 0;
            }
            "space" => find.query.push(' '),
            key => {
                let typed = event
                    .keystroke
                    .key_char
                    .clone()
                    .or_else(|| (key.chars().count() == 1).then(|| key.to_owned()))
                    .filter(|_| !modified);
                if let Some(text) = pasted.or(typed) {
                    find.query.push_str(text.lines().next().unwrap_or_default());
                    find.selected = 0;
                }
            }
        }
        cx.notify();
    }

    fn quick_go(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(hit) = self.quick_hits().into_iter().nth(index) else {
            return;
        };
        self.quick_find = None;
        self.save_manager = None;
        match hit.go {
            Go::Port(id) => {
                self.select_app_tab(Tab::Ports, cx);
                self.shell.select_port(&id);
                self.remember_selected_port(&id, cx);
            }
            Go::Launch(id) => self.launch_port(&id, false, cx),
            Go::Tab(tab) => self.select_app_tab(tab, cx),
            Go::Setting(page) => self.open_settings_page(page, cx),
            Go::Theme(id) => self.set_setting("theme", serde_json::json!(id), cx),
            Go::Refresh => self.refresh_ports_live(true, cx),
            Go::UpdateAll => {
                if let Some(reason) = self.install_all_blocked() {
                    self.set_status(reason, true, cx);
                } else {
                    self.install_all_ports(true, cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn open_settings_page(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        if self.shell.active_tab != Tab::Settings {
            self.select_app_tab(Tab::Settings, cx);
        }
        self.settings_search.clear();
        self.search_target = None;
        if page == SettingsPage::Cache {
            self.open_cache_page(cx);
        } else {
            self.shell.select_settings_page(page);
        }
        super::pad::reset_focus();
        cx.notify();
    }
}

pub fn render(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(find) = &app.quick_find else {
        return div().into_any_element();
    };
    let hits = app.quick_hits();
    let field = div()
        .h(px(54.0))
        .px(px(16.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .border_b_1()
        .border_color(rgb(p.line))
        .child(
            svg()
                .flex_none()
                .path("icons/search.svg")
                .size(px(18.0))
                .text_color(rgb(p.muted)),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(16.0))
                .text_color(rgb(p.text))
                .child(widgets::single_line_with_caret(
                    "quick-find-text",
                    &find.query,
                    find.query.chars().count(),
                    true,
                    15.0,
                    50,
                    p,
                    app.snapshot.settings.reduce_motion(),
                )),
        )
        .when(find.query.is_empty(), |this| {
            this.child(widgets::meta_text("搜索移植版、设置、主题和操作", p))
        });
    let mut list = div().p(px(8.0)).flex().flex_col().gap(px(2.0));
    if hits.is_empty() {
        list = list.child(
            div()
                .p(px(16.0))
                .text_color(rgb(p.muted))
                .child("未找到匹配项，请尝试移植版名称或“主题”“文件夹”等关键词。"),
        );
    }
    for (index, hit) in hits.into_iter().enumerate() {
        let active = index == find.selected;
        let picture = icon_tile(hit.icon, 34.0, p);
        list = list.child(
            div()
                .id(SharedString::from(format!("quick-hit-{index}")))
                .role(Role::Button)
                .aria_label(hit.title.clone())
                .cursor_pointer()
                .px(px(12.0))
                .py(px(8.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(10.0))
                .when(active, |this| this.bg(rgb(p.panel2)))
                .hover(|style| style.bg(rgb(p.panel2)))
                .child(picture)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(hit.title),
                )
                .child(widgets::meta_text(hit.detail, p))
                .on_click(cx.listener(move |this, _, _, cx| this.quick_go(index, cx)))
                .pad_focus(),
        );
    }
    let hint = div()
        .px(px(16.0))
        .py(px(8.0))
        .border_t_1()
        .border_color(rgb(p.line))
        .child(widgets::meta_text(
            "↑ ↓ 选择  ·  Enter 打开  ·  Esc 关闭",
            p,
        ));
    div()
        .id("quick-find")
        .occlude()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(90.0))
        .bg(gpui::rgba(0x00000088))
        .on_click(cx.listener(|this, _, _, cx| {
            this.quick_find = None;
            cx.notify();
        }))
        .child(
            widgets::panel_card(p, 16.0)
                .id("quick-find-card")
                .occlude()
                .w(px(620.0))
                .map(|card| widgets::floating(card, p))
                .flex()
                .flex_col()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(field)
                .child(list)
                .child(hint),
        )
        .into_any_element()
}

/// An icon on a soft square in the theme's colour.
pub fn icon_tile(icon: &'static str, side: f32, p: &Palette) -> gpui::Div {
    div()
        .flex_none()
        .size(px(side))
        .rounded(px(side * 0.27))
        .bg(widgets::with_alpha(widgets::chart_ink(p), 0x26))
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(icon)
                .size(px(side * 0.52))
                .text_color(rgb(widgets::chart_ink(p))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_found_by_their_words_and_by_other_words() {
        let first = |query| find_settings(query).first().copied();
        assert_eq!(first("theme"), Some(("主题", SettingsPage::Appearance)));
        assert_eq!(first("gpu"), Some(("显卡", SettingsPage::Runtime)));
        assert_eq!(first("claude"), Some(("MCP 控制", SettingsPage::Advanced)));
        assert!(find_settings("zebra").is_empty());
        assert_eq!(find_settings("").len(), SETTINGS.len());
    }

    #[test]
    fn a_title_that_starts_with_the_word_comes_first() {
        assert!(rank("lar", "LARP", "") < rank("lar", "Play LARP", ""));
        assert_eq!(rank("play zebra", "Play LARP", ""), None);
    }
}
