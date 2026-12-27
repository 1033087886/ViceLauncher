//! The public review form, ported from the WPF ReviewWindow: verdict, progress stage,
//! optional fps/resolution, fixed issue checkboxes and the machine note.
use super::pad::PadFocusExt;

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, KeyDownEvent, Role, SharedString, div, px, rgb, rgba};

use vl_services::progress::RefreshKind;

use super::app::LauncherApp;
use super::palette::Palette;
use super::widgets;

pub const VERDICTS: [(i64, &str); 5] = [
    (1, "无法运行"),
    (2, "体验较差"),
    (3, "可以游玩"),
    (4, "体验良好"),
    (5, "体验出色"),
];

pub const STAGES: [(&str, &str); 4] = [
    ("menu", "仅到菜单"),
    ("prologue", "序章"),
    ("ingame", "进入游戏"),
    ("mission", "进行任务"),
];

pub const ISSUES: [(&str, &str); 10] = [
    ("crash", "崩溃"),
    ("fps", "帧率极低"),
    ("stutter", "卡顿"),
    ("black", "黑屏"),
    ("missing", "面部缺失"),
    ("stretched", "模型拉伸"),
    ("lighting", "光照异常"),
    ("audio", "音频异常"),
    ("controller", "手柄异常"),
    ("loading", "加载卡住"),
];

#[derive(Debug, Clone, Default)]
pub struct ReviewView {
    pub port_id: String,
    pub port_name: String,
    pub build: String,
    pub verdict: i64,
    pub stage: Option<&'static str>,
    pub fps: String,
    pub resolution: String,
    pub issues: Vec<&'static str>,
    pub error: Option<String>,
    pub sending: bool,
    pub active_field: Option<usize>,
}

impl LauncherApp {
    pub fn open_review_view(
        &mut self,
        port_id: &str,
        port_name: &str,
        build: &str,
        cx: &mut Context<Self>,
    ) {
        self.review_view = Some(ReviewView {
            port_id: port_id.to_owned(),
            port_name: port_name.to_owned(),
            build: build.to_owned(),
            ..Default::default()
        });
        self.failure_view = None;
        self.dialog = None;
        self.dialog_needs_focus = true;
        self.search_target = None;
        self.launch_menu = None;
        cx.notify();
    }

    pub fn close_review_view(&mut self, cx: &mut Context<Self>) {
        if self.review_view.as_ref().is_some_and(|view| view.sending) {
            return;
        }
        self.review_view = None;
        cx.notify();
    }

    pub fn review_set_verdict(&mut self, score: i64, cx: &mut Context<Self>) {
        if let Some(view) = self.review_view.as_mut() {
            view.verdict = score;
            view.error = None;
        }
        cx.notify();
    }

    pub fn review_set_stage(&mut self, stage: &'static str, cx: &mut Context<Self>) {
        if let Some(view) = self.review_view.as_mut() {
            view.stage = Some(stage);
            view.error = None;
        }
        cx.notify();
    }

    pub fn review_toggle_issue(&mut self, issue: &'static str, cx: &mut Context<Self>) {
        if let Some(view) = self.review_view.as_mut() {
            if let Some(index) = view.issues.iter().position(|known| *known == issue) {
                view.issues.remove(index);
            } else {
                view.issues.push(issue);
            }
            view.error = None;
        }
        cx.notify();
    }

    pub fn review_focus_field(&mut self, field: usize, cx: &mut Context<Self>) {
        if let Some(view) = self.review_view.as_mut() {
            view.active_field = Some(field);
        }
        cx.notify();
    }

    pub fn review_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control;
        let Some(view) = self.review_view.as_mut() else {
            return;
        };
        match key {
            "escape" => {
                if !view.sending {
                    self.review_view = None;
                    cx.notify();
                }
            }
            "tab" => {
                view.active_field = Some(match view.active_field {
                    Some(0) => 1,
                    _ => 0,
                });
                cx.notify();
            }
            "backspace" => {
                if let Some(field) = view.active_field {
                    let text = if field == 0 {
                        &mut view.fps
                    } else {
                        &mut view.resolution
                    };
                    text.pop();
                    cx.notify();
                }
            }
            "v" if ctrl => {
                if let Some(field) = view.active_field
                    && let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
                {
                    let target = if field == 0 {
                        &mut view.fps
                    } else {
                        &mut view.resolution
                    };
                    for c in text.chars() {
                        if field == 0 {
                            if c.is_ascii_digit() && target.chars().count() < 4 {
                                target.push(c);
                            }
                        } else if !c.is_control() && target.chars().count() < 20 {
                            target.push(c);
                        }
                    }
                    cx.notify();
                }
            }
            _ => {
                let typed = event
                    .keystroke
                    .key_char
                    .as_deref()
                    .or_else(|| (key.chars().count() == 1).then_some(key));
                if let Some(text) = typed
                    && !ctrl
                    && !event.keystroke.modifiers.alt
                    && let Some(field) = view.active_field
                {
                    let target = if field == 0 {
                        &mut view.fps
                    } else {
                        &mut view.resolution
                    };
                    match text.chars().next() {
                        Some(c) if field == 0 => {
                            if c.is_ascii_digit() && target.chars().count() < 4 {
                                target.push(c);
                            }
                        }
                        Some(c) if !c.is_control() && target.chars().count() < 20 => target.push(c),
                        _ => {}
                    }
                    cx.notify();
                }
            }
        }
    }

    pub fn review_send(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.review_view.clone() else {
            return;
        };
        if view.sending {
            return;
        }
        let fail = |this: &mut Self, message: &str, cx: &mut Context<Self>| {
            if let Some(view) = this.review_view.as_mut() {
                view.error = Some(message.to_owned());
            }
            cx.notify();
        };
        if view.verdict == 0 {
            fail(self, "请先评价运行表现。", cx);
            return;
        }
        let fps = if view.fps.trim().is_empty() {
            None
        } else {
            match view.fps.trim().parse::<i64>() {
                Ok(value) if (1..=2000).contains(&value) => Some(value),
                _ => {
                    fail(
                        self,
                        "帧率请填写 1 到 2000 之间的整数，也可留空。",
                        cx,
                    );
                    return;
                }
            }
        };
        let share_on = self
            .snapshot
            .settings
            .raw("shareData")
            .and_then(|value| value.as_bool())
            == Some(true);
        if !share_on {
            fail(
                self,
                "请先在“设置”→“常规”中开启分享，再向 Vice Board 提交评价。",
                cx,
            );
            return;
        }
        if let Some(view) = self.review_view.as_mut() {
            view.sending = true;
            view.error = None;
            view.active_field = None;
        }
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let request = vl_services::board::ReviewRequest {
            port: view.port_id.clone(),
            verdict: view.verdict,
            reached: view.stage.map(str::to_owned),
            fps,
            resolution: (!view.resolution.trim().is_empty())
                .then(|| view.resolution.trim().to_owned()),
            issues: view
                .issues
                .iter()
                .map(|issue| (*issue).to_owned())
                .collect(),
            build: (!view.build.trim().is_empty()).then(|| view.build.trim().to_owned()),
        };
        let port_id = view.port_id.clone();
        let task = format!("review:{port_id}");
        self.start_task(
            &task,
            format!("正在提交对 {} 的评价", view.port_name),
            None,
            RefreshKind::None,
            cx,
            move |reporter| {
                reporter.progress(None, "正在提交评价");
                vl_services::board::submit_review(&local_root, &settings, &request)
            },
        );
        cx.notify();
    }
}

fn choice_button(
    id: SharedString,
    label: &'static str,
    selected: bool,
    min_width: f32,
    p: &Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(min_width))
        .min_h(px(32.0))
        .px(px(12.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(rgb(if selected { p.accent } else { p.panel }))
        .border_1()
        .border_color(rgb(if selected { p.accent } else { p.line }))
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if selected { p.accent_text } else { p.text }))
        .hover(|style| style.opacity(0.86))
        .active(|style| style.opacity(0.72))
        .child(label)
}

fn input_box(
    id: SharedString,
    value: &str,
    active: bool,
    p: &Palette,
    reduce_motion: bool,
) -> gpui::Stateful<gpui::Div> {
    let content = if active {
        widgets::single_line_with_caret(
            SharedString::from(format!("{id}-text")),
            value,
            value.chars().count(),
            true,
            12.5,
            32,
            p,
            reduce_motion,
        )
    } else if value.is_empty() {
        div().text_color(rgb(p.muted)).child("选填")
    } else {
        div().child(value.to_owned())
    };
    div()
        .id(id)
        .role(Role::Button)
        .cursor_text()
        .w_full()
        .h(px(32.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .overflow_hidden()
        .rounded(px(6.0))
        .bg(rgb(p.panel))
        .border_1()
        .border_color(rgb(if active { p.accent } else { p.line }))
        .text_size(px(13.0))
        .text_color(rgb(p.text))
        .child(content)
}

pub fn render(app: &mut LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(view) = app.review_view.clone() else {
        return div().into_any_element();
    };
    let reduce_motion = cx.reduce_motion();
    let machine = vl_services::board::review_machine_line(&app.snapshot.settings);
    let public_line = format!(
        "这条评价将公开显示，并附上你的硬件信息（{machine}）。评价不包含姓名和地址。明天你可以再次评价此移植版。"
    );
    let mut card = div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child("运行体验如何？"),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(11.0))
                .text_color(rgb(p.muted))
                .child(format!("{} · {}", view.port_name, view.port_id)),
        )
        .child(
            div()
                .mt(px(16.0))
                .mb(px(8.0))
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child("运行表现"),
        );

    let mut verdict_row = div().flex().items_center().gap(px(8.0));
    for (score, label) in VERDICTS {
        let selected = view.verdict == score;
        let disabled = view.sending;
        verdict_row = verdict_row.child(
            choice_button(
                SharedString::from(format!("review-verdict-{score}")),
                label,
                selected,
                92.0,
                p,
            )
            .when(disabled, |this| this.opacity(0.55))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.review_view.as_ref().is_some_and(|view| view.sending) {
                    this.review_set_verdict(score, cx);
                }
            }))
            .pad_focus(),
        );
    }
    card = card.child(verdict_row);

    card = card.child(
        div()
            .mt(px(16.0))
            .mb(px(8.0))
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text))
            .child("游戏进度"),
    );
    let mut stage_row = div().flex().items_center().gap(px(8.0));
    for (id, label) in STAGES {
        let selected = view.stage == Some(id);
        let disabled = view.sending;
        stage_row = stage_row.child(
            choice_button(
                SharedString::from(format!("review-stage-{id}")),
                label,
                selected,
                100.0,
                p,
            )
            .when(disabled, |this| this.opacity(0.55))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.review_view.as_ref().is_some_and(|view| view.sending) {
                    this.review_set_stage(id, cx);
                }
            }))
            .pad_focus(),
        );
    }
    card = card.child(stage_row);

    let fields = div()
        .mt(px(16.0))
        .flex()
        .items_start()
        .gap(px(12.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .mb(px(4.0))
                        .text_size(px(11.0))
                        .text_color(rgb(p.muted))
                        .child("帧率（选填）"),
                )
                .child(
                    input_box(
                        SharedString::from("review-fps"),
                        &view.fps,
                        view.active_field == Some(0),
                        p,
                        reduce_motion,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.review_focus_field(0, cx);
                    }))
                    .pad_focus(),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .mb(px(4.0))
                        .text_size(px(11.0))
                        .text_color(rgb(p.muted))
                        .child("分辨率（选填）"),
                )
                .child(
                    input_box(
                        SharedString::from("review-resolution"),
                        &view.resolution,
                        view.active_field == Some(1),
                        p,
                        reduce_motion,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.review_focus_field(1, cx);
                    }))
                    .pad_focus(),
                ),
        );
    card = card.child(fields);

    card = card.child(
        div()
            .mt(px(16.0))
            .mb(px(4.0))
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text))
            .child("遇到的问题（选填）"),
    );
    let mut issues = div()
        .mt(px(8.0))
        .flex()
        .flex_wrap()
        .gap_x(px(12.0))
        .gap_y(px(8.0));
    for (id, label) in ISSUES {
        let on = view.issues.contains(&id);
        let disabled = view.sending;
        issues = issues.child(
            div()
                .id(SharedString::from(format!("review-issue-{id}")))
                .role(Role::Button)
                .aria_label(label)
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when(disabled, |this| this.opacity(0.55))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.review_view.as_ref().is_some_and(|view| view.sending) {
                        this.review_toggle_issue(id, cx);
                    }
                }))
                .child(
                    div()
                        .flex_none()
                        .size(px(14.0))
                        .rounded(px(3.0))
                        .bg(rgb(if on { p.accent } else { p.panel }))
                        .border_1()
                        .border_color(rgb(if on { p.accent } else { p.line }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.0))
                        .text_color(rgb(p.accent_text))
                        .when(on, |this| this.child("✓")),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgb(p.text))
                        .child(label),
                )
                .pad_focus(),
        );
    }
    card = card.child(issues);

    card = card.child(
        div()
            .mt(px(16.0))
            .rounded(px(10.0))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.line))
            .px(px(12.0))
            .py(px(8.0))
            .text_size(px(11.0))
            .line_height(px(17.0))
            .text_color(rgb(p.muted))
            .child(public_line),
    );

    if let Some(error) = &view.error {
        card = card.child(
            div()
                .mt(px(8.0))
                .text_size(px(13.0))
                .text_color(rgb(p.warn))
                .child(error.clone()),
        );
    }

    let mut buttons = div()
        .mt(px(16.0))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0));
    buttons = buttons.child(
        widgets::action_button("review-cancel", None, "取消", false, p)
            .when(view.sending, |this| this.opacity(0.5))
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_review_view(cx);
            }))
            .pad_focus(),
    );
    buttons = buttons.child(
        widgets::action_button(
            "review-send",
            None,
            if view.sending {
                "正在提交…"
            } else {
                "提交评价"
            },
            true,
            p,
        )
        .min_w(px(150.0))
        .when(view.sending, |this| this.opacity(0.6))
        .on_click(cx.listener(|this, _, _, cx| {
            this.review_send(cx);
        }))
        .pad_focus(),
    );
    card = card.child(buttons);

    div()
        .id("review-backdrop")
        .occlude()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x00000080))
        .child(
            div()
                .w(px(620.0))
                .max_w(gpui::relative(0.94))
                .max_h(gpui::relative(0.94))
                .id("review-scroll")
                .overflow_y_scroll()
                .rounded(px(16.0))
                .bg(rgb(p.window))
                .map(|card| widgets::floating(card, p))
                .p(px(24.0))
                .child(card),
        )
        .into_any_element()
}
