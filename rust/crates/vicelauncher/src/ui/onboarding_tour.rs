//! The page of first-run setup that shows what the launcher can do: one card for each feature, with
//! a small working picture of it drawn from the same parts as the real pages.

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, SharedString, div, px, relative, rgb, svg};
use vl_core::controller::{ControllerKind, InputId, PadState};

use super::palette::Palette;
use super::palette_extra::extra;
use super::widgets::{self, chart_ink, gradient_bar, with_alpha};

const STAGE: f32 = 112.0;

pub(super) fn render(updated: bool, p: &Palette) -> AnyElement {
    let new = vec![
        card(
            "自动连接手柄",
            "自动发现并配对 PS5、Xbox 和 Switch 2 手柄，连接后即可使用。",
            pad(p),
            p,
        ),
        card(
            "自定义按键",
            "手柄按键可映射为其他按键、键盘或鼠标操作。每个移植版可使用独立配置。",
            remap(p),
            p,
        ),
        card(
            "存档跨版本通用",
            "换个移植版也能接着玩。迁移前会先备份存档。",
            sync(p),
            p,
        ),
        card(
            "查看剧情进度",
            "直接从存档读取剧情进度。",
            story(p),
            p,
        ),
        card(
            "一键开关模组",
            "可为各移植版单独启用或停用模组，更新后自动恢复。",
            mods(p),
            p,
        ),
        card(
            "对比两个移植版",
            "对比评分、进度和玩家评价，再决定用哪个版本。",
            compare(p),
            p,
        ),
        card(
            "快速查找",
            "按 Ctrl+K 可直接跳转到移植版、页面或设置项。",
            find(p),
            p,
        ),
        card(
            "个性化外观",
            "提供 14 款主题，支持大号文字、高对比度和减少动态效果。",
            look(p),
            p,
        ),
    ];
    let known = vec![
        card(
            "找到最适合这台电脑的移植版",
            "根据显卡、处理器和内存，为每个移植版计算适配评分。",
            fit(p),
            p,
        ),
        card(
            "一键安装和更新",
            "自动下载、构建并保留设置。每次更新后都能查看变更内容。",
            install(p),
            p,
        ),
        card(
            "跟踪开发进度",
            "PortWatch 每天检查各移植版，用箭头标出有改进的项目。",
            watch(p),
            p,
        ),
        card(
            "查看实际运行表现",
            "每次游戏都会记录帧率、时长和内存占用。",
            stats(p),
            p,
        ),
        card(
            "排查运行问题",
            "移植版意外退出时，显示可能的原因和解决方法。",
            failure(p),
            p,
        ),
        card(
            "查看玩家反馈",
            "查看实时在线人数和配置相近的玩家评价。",
            players(p),
            p,
        ),
    ];
    // Someone new sees the basics first; someone who updated sees what they do not know yet.
    let groups = if updated {
        [("本版新增", new), ("原有功能", known)]
    } else {
        [("选择、安装和启动游戏", known), ("个性化设置", new)]
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(24.0))
        .children(
            groups
                .into_iter()
                .map(|(heading, cards)| group(heading, cards, p)),
        )
        .into_any_element()
}

fn group(heading: &'static str, cards: Vec<Div>, p: &Palette) -> Div {
    let mut list = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(widgets::eyebrow(heading, p));
    let mut cards = cards.into_iter();
    while let Some(left) = cards.next() {
        list = list.child(
            div()
                .w_full()
                .flex()
                .items_stretch()
                .gap(px(16.0))
                .child(left)
                .children(cards.next()),
        );
    }
    list
}

fn card(title: &'static str, line: &'static str, stage: Div, p: &Palette) -> Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .rounded(px(16.0))
        .overflow_hidden()
        .bg(rgb(p.play_card))
        .map(|card| widgets::raised(card, p))
        .child(gradient_bar(extra(p.id).rail, p).w_full().h(px(3.0)))
        .child(
            div()
                .w_full()
                .h(px(STAGE))
                .px(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .bg(with_alpha(p.panel2, 0x90))
                .child(stage),
        )
        .child(
            div()
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(18.0))
                        .text_color(rgb(p.muted))
                        .child(line),
                ),
        )
}

fn text(value: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .flex_none()
        .whitespace_nowrap()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(value.into())
}

fn row() -> Div {
    div().flex().items_center().gap(px(8.0))
}

fn column() -> Div {
    div().w_full().flex().flex_col().gap(px(8.0))
}

fn icon(path: &'static str, size: f32, color: u32) -> gpui::Svg {
    svg()
        .flex_none()
        .path(path)
        .size(px(size))
        .text_color(rgb(color))
}

fn bar(share: f32, height: f32, p: &Palette) -> Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .h(px(height))
        .rounded(px(height / 2.0))
        .overflow_hidden()
        .bg(rgb(p.line))
        .child(
            div()
                .h_full()
                .w(relative(share))
                .rounded(px(height / 2.0))
                .overflow_hidden()
                .child(gradient_bar(extra(p.id).progress, p).size_full()),
        )
}

fn key(label: &'static str, p: &Palette) -> Div {
    text(label, 13.0, p.text)
        .px(px(12.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(rgb(p.panel))
        .border_1()
        .border_color(rgb(p.line))
        .font_weight(FontWeight::SEMIBOLD)
}

fn fit(p: &Palette) -> Div {
    let line = |name: &'static str, share: f32| {
        row()
            .child(text(name, 11.0, p.muted).w(px(64.0)))
            .child(bar(share, 6.0, p))
    };
    row()
        .w_full()
        .gap(px(24.0))
        .child(
            div()
                .flex_none()
                .child(super::art::fit_gauge(Some(93), 84.0, p)),
        )
        .child(
            column()
                .child(line("显卡", 0.94))
                .child(line("处理器", 0.86))
                .child(line("内存", 0.72)),
        )
}

fn pad(p: &Palette) -> Div {
    let state = PadState {
        left_x: 0.7,
        left_y: 0.5,
        ..PadState::default()
            .press(InputId::South)
            .press(InputId::DpadUp)
    };
    div().child(super::controller_diagram::controller_diagram_sized(
        ControllerKind::Ps5,
        &state,
        170.0,
        p,
    ))
}

fn install(p: &Palette) -> Div {
    column()
        .child(
            row()
                .child(icon("icons/download.svg", 16.0, chart_ink(p)))
                .child(text("正在安装", 13.0, p.text).font_weight(FontWeight::SEMIBOLD))
                .child(div().flex_1())
                .child(text("64%", 13.0, p.text)),
        )
        .child(row().child(bar(0.64, 8.0, p)))
        .child(text(
            "仅读取游戏文件，不会修改。",
            11.0,
            p.muted,
        ))
}

fn sync(p: &Palette) -> Div {
    let port = |name: &'static str| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.0))
            .child(icon("icons/save.svg", 24.0, chart_ink(p)))
            .child(text(name, 13.0, p.text).font_weight(FontWeight::SEMIBOLD))
            .child(text("任务 14", 11.0, p.muted))
    };
    row()
        .gap(px(16.0))
        .child(port("移植版 A"))
        .child(gradient_bar(extra(p.id).rail, p).w(px(56.0)).h(px(3.0)))
        .child(icon("icons/refresh.svg", 16.0, p.success))
        .child(gradient_bar(extra(p.id).rail, p).w(px(56.0)).h(px(3.0)))
        .child(port("移植版 B"))
}

fn story(p: &Palette) -> Div {
    column()
        .child(
            row()
                .items_end()
                .child(text("38%", 32.0, p.text).font_weight(FontWeight::BOLD))
                .child(text("剧情进度", 13.0, p.muted).pb(px(4.0))),
        )
        .child(row().child(bar(0.38, 8.0, p)))
}

fn watch(p: &Palette) -> Div {
    let line = |name: &'static str, share: f32, better: bool| {
        row()
            .child(text(name, 13.0, p.text).w(px(72.0)))
            .child(bar(share, 6.0, p))
            .child(text(if better { "▲" } else { "" }, 11.0, p.success).w(px(12.0)))
    };
    column()
        .child(line("显卡", 0.82, true))
        .child(line("任务", 0.55, true))
        .child(line("声音", 0.68, false))
}

fn mods(p: &Palette) -> Div {
    let line = |id: &'static str, name: &'static str, on: bool| {
        row()
            .child(icon("icons/mods.svg", 16.0, p.muted))
            .child(text(name, 13.0, p.text))
            .child(div().flex_1())
            .child(widgets::switch(id, on, p))
    };
    column()
        .child(line("tour-mod-one", "高清路面", true))
        .child(line("tour-mod-two", "增加车流量", false))
}

fn stats(p: &Palette) -> Div {
    const BARS: [f32; 14] = [
        0.42, 0.55, 0.5, 0.63, 0.7, 0.66, 0.78, 0.6, 0.74, 0.86, 0.8, 0.92, 0.84, 0.95,
    ];
    row()
        .w_full()
        .gap(px(24.0))
        .child(
            div()
                .child(text("58", 32.0, p.text).font_weight(FontWeight::BOLD))
                .child(text("帧/秒", 11.0, p.muted)),
        )
        .child(
            div()
                .flex_1()
                .h(px(72.0))
                .flex()
                .items_end()
                .gap(px(4.0))
                .children(BARS.into_iter().map(|share| {
                    div()
                        .flex_1()
                        .h(relative(share))
                        .rounded_t(px(2.0))
                        .bg(rgb(chart_ink(p)))
                })),
        )
}

fn remap(p: &Palette) -> Div {
    let line = |from: &'static str, to: &'static str| {
        row()
            .gap(px(12.0))
            .child(key(from, p))
            .child(icon("icons/chevron-right.svg", 13.0, p.muted))
            .child(key(to, p))
    };
    row()
        .gap(px(24.0))
        .child(line("L3", "Shift"))
        .child(line("R1", "鼠标"))
}

fn compare(p: &Palette) -> Div {
    let line = |name: &'static str, left: f32, right: f32| {
        row()
            .child(
                div().flex_1().flex().justify_end().child(
                    div()
                        .h(px(8.0))
                        .w(relative(left))
                        .rounded(px(4.0))
                        .bg(rgb(chart_ink(p))),
                ),
            )
            .child(
                text(name, 11.0, p.muted)
                    .w(px(64.0))
                    .text_align(gpui::TextAlign::Center),
            )
            .child(
                div().flex_1().child(
                    div()
                        .h(px(8.0))
                        .w(relative(right))
                        .rounded(px(4.0))
                        .bg(rgb(p.muted)),
                ),
            )
    };
    column()
        .child(line("评分", 0.92, 0.7))
        .child(line("进度", 0.6, 0.85))
        .child(line("玩家", 0.75, 0.4))
}

fn failure(p: &Palette) -> Div {
    column()
        .child(
            row().child(icon("icons/alert.svg", 16.0, p.warn)).child(
                text("缺少游戏文件", 13.0, p.text).font_weight(FontWeight::SEMIBOLD),
            ),
        )
        .child(
            row()
                .child(icon("icons/wrench.svg", 16.0, chart_ink(p)))
                .child(text(
                    "请检查游戏文件夹后重试。",
                    13.0,
                    p.muted,
                )),
        )
}

fn players(p: &Palette) -> Div {
    let star = |on: bool| icon("icons/star.svg", 20.0, if on { p.warn } else { p.line });
    column()
        .items_center()
        .child(
            row()
                .gap(px(4.0))
                .children([true, true, true, true, false].map(star)),
        )
        .child(text("使用相同显卡的玩家给出 4/5 分", 13.0, p.text))
        .child(
            row()
                .child(div().size(px(8.0)).rounded(px(4.0)).bg(rgb(p.success)))
                .child(text("当前在线人数", 11.0, p.muted)),
        )
}

fn find(p: &Palette) -> Div {
    column()
        .child(
            row()
                .w_full()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(rgb(p.panel))
                .border_1()
                .border_color(rgb(p.line))
                .child(icon("icons/search.svg", 16.0, p.muted))
                .child(text("存档", 13.0, p.text)),
        )
        .child(row().child(key("Ctrl", p)).child(key("K", p)).child(text(
            "在任意页面打开搜索",
            11.0,
            p.muted,
        )))
}

fn look(p: &Palette) -> Div {
    row()
        .gap(px(12.0))
        .children(super::palette::PALETTES.iter().take(6).map(|theme| {
            div()
                .size(px(44.0))
                .rounded(px(10.0))
                .overflow_hidden()
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(theme.panel))
                .flex()
                .flex_col()
                .justify_end()
                .child(div().h(px(14.0)).w_full().bg(rgb(theme.accent)))
        }))
}
