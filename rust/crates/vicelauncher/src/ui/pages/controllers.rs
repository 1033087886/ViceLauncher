//! Controllers tab: live tester, buttons, sticks, mouse, profiles and setup.
use super::super::pad::PadFocusExt;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Role, SharedString, div, px, rgb, svg};

use super::super::app::LauncherApp;
use super::super::controller_diagram;
use super::super::controller_model;
use super::super::controllers_mapping;
use super::super::dropdown;
use super::super::palette::Palette;
use super::super::state::ControllersPage;
use super::super::widgets::{self, Tone};
use super::{accent_button, segments, stepper, switch_row};
use vl_core::controller::{
    ControllerKind, ControllerProfile, InputId, MOUSE_SPEED, MouseSource, OutputState, PAD_TARGETS,
    PadState, StickTuning, TILT_RANGE, TiltControl, TiltUse, apply_profile, output_label,
};
use vl_services::controllers::drivers::DriverStatus;
use vl_services::controllers::profiles::{self, DEFAULT_PROFILE};
use vl_services::controllers::{ControllersSnapshot, DeviceSnapshot, PairState};

const MENU_WIDTH: f32 = 236.0;
const PLOT: f32 = 148.0;

fn selected(app: &LauncherApp) -> Option<&DeviceSnapshot> {
    let devices = &app.controllers_view.devices;
    app.controllers_selected
        .as_deref()
        .and_then(|id| devices.iter().find(|device| device.id == id))
        .or_else(|| devices.first())
}

fn dirty(app: &LauncherApp) -> bool {
    !app.controller_draft.same_mappings(&app.controller_loaded)
}

/// What a profile changes, in a few words.
fn profile_summary(profile: &ControllerProfile) -> String {
    let mut parts = Vec::new();
    match profile
        .remap_count()
        .saturating_sub(usize::from(has_mouse(profile)))
    {
        0 => {}
        1 => parts.push("已调整 1 个按键".to_owned()),
        count => parts.push(format!("已调整 {count} 个按键")),
    }
    if !profile.sticks.is_off() {
        parts.push("已调整摇杆".to_owned());
    }
    if has_mouse(profile) {
        parts.push("鼠标控制".to_owned());
    }
    if profile.tilt.is_some() {
        parts.push("体感控制".to_owned());
    }
    if parts.is_empty() {
        "未做更改".to_owned()
    } else {
        parts.join("  \u{00b7}  ")
    }
}

fn has_mouse(profile: &ControllerProfile) -> bool {
    profile.mouse.is_some_and(|mouse| mouse.button.is_some())
}

fn title(text: &'static str, line: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .min_w(px(0.0))
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(text),
        )
        .child(widgets::meta_text(line, p).max_w(px(720.0)))
}

fn panel(p: &Palette) -> Div {
    widgets::panel_card(p, 16.0)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
}

// ------------------------------------------------------------------------------------ side menu

fn side_menu(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let chosen = selected(app).map(|device| device.id.as_str());
    let mut menu = div()
        .id("controllers-menu")
        .flex_none()
        .w(px(MENU_WIDTH))
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(16.0))
        .border_r_1()
        .border_color(rgb(p.line));
    for device in &app.controllers_view.devices {
        let on = chosen == Some(device.id.as_str());
        let id = device.id.clone();
        let line = match device.state.battery {
            _ if device.kind == ControllerKind::Switch2JoyConLeft => {
                "正在搜索右手柄".to_owned()
            }
            _ if device.kind == ControllerKind::Switch2JoyConRight => {
                "正在搜索左手柄".to_owned()
            }
            Some(level) => format!("{}  \u{00b7}  {level}%", device.connection),
            None => device.connection.clone(),
        };
        menu = menu.child(
            div()
                .id(SharedString::from(format!("device-{}", device.id)))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("显示 {}", device.name)))
                .cursor_pointer()
                .p(px(12.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(rgb(if on { p.accent } else { p.line }))
                .hover(|style| style.bg(rgb(p.panel2)))
                .child(
                    svg()
                        .flex_none()
                        .path("icons/controller.svg")
                        .size(px(16.0))
                        .text_color(rgb(if on { p.accent } else { p.muted })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text))
                                .child(device.name.clone()),
                        )
                        .child(widgets::meta_text(line, p).truncate()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.controllers_selected = Some(id.clone());
                    this.controllers_seen = 0;
                    cx.notify();
                }))
                .pad_focus_ring(10.0),
        );
    }
    if app.controllers_view.devices.is_empty() {
        menu = menu.child(widgets::meta_text("未连接手柄", p).p(px(12.0)));
    }
    // With automatic pairing on there is nothing to press.
    if !auto_pair(app) {
        let searching = app.controllers_view.pairing == PairState::Searching;
        let pair = widgets::secondary_icon_button_sized(
            "controllers-pair",
            "icons/plus.svg",
            if searching {
                "等待手柄连接"
            } else {
                "配对 Switch 2 手柄"
            },
            p,
            13.0,
            12.0,
            8.0,
        );
        let pair = pair.mt(px(8.0));
        menu = menu.child(if searching {
            widgets::disabled(pair)
        } else {
            pair.on_click(cx.listener(|this, _, _, cx| this.pair_controller(cx)))
                .pad_focus()
        });
    }
    menu = menu.child(search_line(app, p)).child(div().h(px(8.0)));
    for page in ControllersPage::ALL {
        let icon = match page {
            ControllersPage::Live => "icons/controller.svg",
            ControllersPage::Buttons => "icons/ports.svg",
            ControllersPage::Sticks => "icons/sliders.svg",
            ControllersPage::Mouse => "icons/monitor.svg",
            ControllersPage::Tilt => "icons/refresh.svg",
            ControllersPage::Profiles => "icons/save.svg",
            ControllersPage::Setup => "icons/wrench.svg",
        };
        let on = app.controllers_page == page;
        // The page needs a look when a driver is missing.
        let alert =
            page == ControllersPage::Setup && app.controllers_drivers.iter().any(|item| !item.ok);
        menu = menu.child(
            div()
                .id(SharedString::from(format!(
                    "controllers-page-{}",
                    page.label()
                )))
                .role(Role::Button)
                .aria_label(page.label())
                .cursor_pointer()
                .px(px(12.0))
                .py(px(8.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(10.0))
                .when(on, |this| this.bg(widgets::with_alpha(p.accent, 0x22)))
                .when(!on, |this| this.hover(|style| style.bg(rgb(p.panel2))))
                .text_size(px(13.0))
                .font_weight(if on {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(if on { p.text } else { p.tab }))
                .child(
                    svg()
                        .flex_none()
                        .path(icon)
                        .size(px(16.0))
                        .text_color(rgb(if on { p.accent } else { p.muted })),
                )
                .child(div().flex_1().child(page.label()))
                .when(alert, |this| {
                    this.child(
                        svg()
                            .flex_none()
                            .path("icons/alert.svg")
                            .size(px(12.0))
                            .text_color(rgb(p.warn)),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_controllers_page(page, cx);
                }))
                .pad_focus_ring(10.0),
        );
    }
    menu.child(div().flex_1().min_h(px(16.0)))
        .child(
            div()
                .p(px(12.0))
                .rounded(px(10.0))
                .bg(rgb(p.panel2))
                .child(widgets::eyebrow("当前配置方案", p))
                .child(
                    div()
                        .mt(px(4.0))
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(app.controller_loaded.name.clone()),
                )
                .child(widgets::meta_text(
                    profile_summary(&app.controller_loaded),
                    p,
                )),
        )
        .into_any_element()
}

// ------------------------------------------------------------------------------------ live

/// Where a stick is: the ring is what the controller sends, the dot is what the game gets.
fn stick_plot(raw: (f32, f32), out: (f32, f32), dead: f32, p: &Palette) -> Div {
    let spot = |(x, y): (f32, f32), size: f32| {
        let reach = (PLOT - 16.0) / 2.0;
        div()
            .absolute()
            .left(px(PLOT / 2.0 + x.clamp(-1.0, 1.0) * reach - size / 2.0))
            .top(px(PLOT / 2.0 - y.clamp(-1.0, 1.0) * reach - size / 2.0))
            .size(px(size))
            .rounded_full()
    };
    let edge = dead * (PLOT - 16.0);
    let line = || div().absolute().bg(rgb(p.line));
    div()
        .relative()
        .flex_none()
        .size(px(PLOT))
        .rounded_full()
        .bg(rgb(p.panel2))
        .child(
            line()
                .left(px(PLOT / 2.0))
                .top(px(8.0))
                .w(px(1.0))
                .h(px(PLOT - 16.0)),
        )
        .child(
            line()
                .top(px(PLOT / 2.0))
                .left(px(8.0))
                .h(px(1.0))
                .w(px(PLOT - 16.0)),
        )
        .when(edge > 1.0, |plot| {
            plot.child(
                div()
                    .absolute()
                    .left(px((PLOT - edge) / 2.0))
                    .top(px((PLOT - edge) / 2.0))
                    .size(px(edge))
                    .rounded_full()
                    .bg(widgets::with_alpha(p.warn, 0x28))
                    .border_1()
                    .border_color(rgb(p.warn)),
            )
        })
        .child(spot(raw, 16.0).border_2().border_color(rgb(p.muted)))
        .child(spot(out, 8.0).bg(rgb(widgets::chart_ink(p))))
}

fn number_line(label: &'static str, value: String, p: &Palette) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(px(8.0))
        .child(widgets::meta_text(label, p))
        .child(
            div()
                .font_family(super::super::fonts::mono())
                .text_size(px(11.0))
                .text_color(rgb(p.text))
                .child(value),
        )
}

fn trigger_bar(label: &'static str, value: f32, p: &Palette) -> Div {
    div()
        .child(number_line(label, format!("{:.0}%", value * 100.0), p))
        .child(
            div()
                .mt(px(4.0))
                .h(px(8.0))
                .w_full()
                .rounded(px(4.0))
                .bg(rgb(p.panel2))
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(value.clamp(0.0, 1.0)))
                        .rounded(px(4.0))
                        .bg(rgb(widgets::chart_ink(p))),
                ),
        )
}

/// The controller's input with the lean on top, as the engine sends it on.
fn tilted(device: &DeviceSnapshot, profile: &ControllerProfile) -> PadState {
    let mut state = device.state.clone();
    if let (Some(control), Some(tilt)) = (&profile.tilt, &device.tilt) {
        control.apply(&mut state, tilt);
    }
    state
}

/// What the game sees right now, as a line of button names.
fn game_gets(out: &OutputState) -> String {
    let names: Vec<String> = PAD_TARGETS
        .iter()
        .filter(|button| out.is_down(**button))
        .map(|button| output_label(*button).to_owned())
        .chain(out.keys.iter().map(|key| format!("键盘按键 {}", key.label())))
        .collect();
    if names.is_empty() {
        "未按下任何按键".to_owned()
    } else {
        names.join(" + ")
    }
}

fn live_page(
    app: &LauncherApp,
    device: &DeviceSnapshot,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let state = &device.state;
    let draft = &app.controller_draft;
    let sticks = draft.sticks.clean();
    let out = apply_profile(&tilted(device, draft), draft);
    let id = device.id.clone();
    let hero = panel(p)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text))
                                .child(device.name.clone()),
                        )
                        .child(widgets::meta_text(
                            match state.battery {
                                Some(level) => {
                                    format!("{}  ·  电量 {level}%", device.connection)
                                }
                                None => device.connection.clone(),
                            },
                            p,
                        )),
                )
                .child(
                    widgets::secondary_button("controller-disconnect", "断开连接", p)
                        .flex_none()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.disconnect_controller(&id, cx);
                            cx.notify();
                        }))
                        .pad_focus(),
                ),
        )
        .child(sight_line(device, p, cx))
        .child(div().w_full().flex().justify_center().child(
            controller_diagram::controller_diagram(device.kind, state, p),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(widgets::eyebrow("游戏收到的输入", p))
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(game_gets(&out)),
                ),
        );

    let stick = |label: &'static str, raw: (f32, f32), sent: (f32, f32), dead: f32| {
        panel(p)
            .flex_1()
            .min_w(px(180.0))
            .items_center()
            .child(widgets::eyebrow(label, p))
            .child(stick_plot(raw, sent, dead, p))
            .child(
                div()
                    .w_full()
                    .child(number_line(
                        "手柄",
                        format!("{:+.2}  {:+.2}", raw.0, raw.1),
                        p,
                    ))
                    .child(number_line(
                        "游戏",
                        format!("{:+.2}  {:+.2}", sent.0, sent.1),
                        p,
                    )),
            )
    };
    // Each stick's own output, before a swap moves it to the other side.
    let shaped = StickTuning {
        swap: false,
        ..sticks
    }
    .apply((state.left_x, state.left_y), (state.right_x, state.right_y));
    let mut plots = div().flex().flex_wrap().gap(px(12.0));
    if device.kind != ControllerKind::Switch2JoyConRight {
        plots = plots.child(stick(
            "左摇杆",
            (state.left_x, state.left_y),
            shaped.0,
            sticks.left_dead,
        ));
    }
    if device.kind != ControllerKind::Switch2JoyConLeft {
        plots = plots.child(stick(
            "右摇杆",
            (state.right_x, state.right_y),
            shaped.1,
            sticks.right_dead,
        ));
    }
    let on_pad: Vec<InputId> = InputId::ALL
        .into_iter()
        .filter(|input| input.present_on(device.kind))
        .collect();
    let left_over: Vec<&str> = on_pad
        .iter()
        .filter(|input| app.controllers_seen & input.bit() == 0)
        .map(|input| input.label(device.kind))
        .collect();
    let checked = on_pad.len() - left_over.len();
    let testing = app.controllers_testing.is_some();
    let check = panel(p)
        .flex_1()
        .min_w(px(220.0))
        .child(widgets::eyebrow("扳机", p))
        .child(trigger_bar(InputId::L2.label(device.kind), out.l2, p))
        .child(trigger_bar(InputId::R2.label(device.kind), out.r2, p))
        .child(widgets::divider(p))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(widgets::eyebrow("按键检测", p))
                .child(
                    widgets::secondary_button_sized(
                        "controller-check",
                        if testing {
                            "停止"
                        } else if app.controllers_seen == 0 {
                            "测试按键"
                        } else {
                            "重新测试"
                        },
                        p,
                        13.0,
                        12.0,
                        4.0,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_button_test(cx)))
                    .pad_focus(),
                ),
        )
        .child(widgets::meta_text(
            if !testing && checked == 0 {
                "请依次按下每个按键，检查是否正常。测试期间，手柄不会触发启动器操作。"
                    .to_owned()
            } else if left_over.is_empty() {
                format!("{checked} 个按键均正常。")
            } else {
                format!(
                    "已按下 {checked}/{} 个按键。未测试的按键有 {}。",
                    on_pad.len(),
                    left_over.join(", ")
                )
            },
            p,
        ))
        .when(testing, |card| {
            card.child(widgets::meta_text(
                "最后一次按键 5 秒后自动结束测试。",
                p,
            ))
        });
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(title(
            "实时查看",
            "按下按键即可点亮对应位置。圆环表示摇杆位置，圆点表示游戏实际收到的输入。",
            p,
        ))
        .child(hero)
        .child(plots.child(check))
}

/// Shown on Live view while nothing is connected.
fn searching(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let gone = app.controllers_view.disconnected.len();
    let looking = auto_pair(app);
    panel(p)
        .items_center()
        .p(px(24.0))
        .child(controller_diagram::controller_diagram(
            app.controller_kind(),
            &PadState::default(),
            p,
        ))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(if looking {
                    "正在搜索手柄"
                } else {
                    "未连接手柄"
                }),
        )
        .child(
            widgets::meta_text(
                if looking {
                    "用线缆连接手柄，或让手柄进入配对模式，等待自动连接。"
                } else {
                    "自动配对已关闭。请用线缆连接手柄，或点击左侧按钮进行配对。"
                },
                p,
            )
            .max_w(px(470.0))
            .text_align(gpui::TextAlign::Center),
        )
        .child(div().w_full().max_w(px(520.0)).child(pair_steps(p)))
        .when(looking, |card| {
            card.child(
                div()
                    .w(px(240.0))
                    .h(px(4.0))
                    .rounded(px(2.0))
                    .overflow_hidden()
                    .bg(rgb(p.panel2))
                    .child(widgets::indeterminate_progress_bar(
                        SharedString::from("controllers-searching"),
                        super::super::palette_extra::extra(p.id).progress,
                        p,
                    )),
            )
        })
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .when(gone > 0, |row| {
                    row.child(
                        widgets::secondary_button(
                            "controllers-reconnect-empty",
                            format!("重新连接（{gone}）"),
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.reconnect_controllers(cx)))
                        .pad_focus(),
                    )
                })
                .child(
                    widgets::secondary_button("controllers-demo-empty", "试用模拟手柄", p)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_controller_demo(true, cx);
                            cx.notify();
                        }))
                        .pad_focus(),
                ),
        )
}

// ------------------------------------------------------------------------------------ sticks

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

/// One step of 2%, without the crumbs that adding 0.02 over and over leaves behind.
fn nudge(value: f32, direction: f32) -> f32 {
    (((value * 100.0 + direction * 2.0) / 2.0).round() * 0.02).clamp(0.0, 0.5)
}

fn sticks_page(
    app: &LauncherApp,
    device: Option<&DeviceSnapshot>,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let tuning = app.controller_draft.sticks.clean();
    let state = device
        .map(|device| device.state.clone())
        .unwrap_or_default();
    let raw = ((state.left_x, state.left_y), (state.right_x, state.right_y));
    let shaped = StickTuning {
        swap: false,
        ..tuning
    }
    .apply(raw.0, raw.1);
    let left = panel(p)
        .flex_1()
        .min_w(px(280.0))
        .child(widgets::eyebrow("左摇杆", p))
        .child(div().flex().justify_center().child(stick_plot(
            raw.0,
            shaped.0,
            tuning.left_dead,
            p,
        )))
        .child(stepper(
            "stick-left-dead",
            "死区",
            percent(tuning.left_dead),
            tuning.left_dead * 2.0,
            p,
            cx,
            |this, way| {
                let sticks = &mut this.controller_draft.sticks;
                sticks.left_dead = nudge(sticks.left_dead, way);
            },
        ))
        .child(switch_row(
            "stick-left-flip",
            "反转上下方向",
            tuning.flip_left_y,
            p,
            cx,
            |this, _| this.controller_draft.sticks.flip_left_y ^= true,
        ));
    let right = panel(p)
        .flex_1()
        .min_w(px(280.0))
        .child(widgets::eyebrow("右摇杆", p))
        .child(div().flex().justify_center().child(stick_plot(
            raw.1,
            shaped.1,
            tuning.right_dead,
            p,
        )))
        .child(stepper(
            "stick-right-dead",
            "死区",
            percent(tuning.right_dead),
            tuning.right_dead * 2.0,
            p,
            cx,
            |this, way| {
                let sticks = &mut this.controller_draft.sticks;
                sticks.right_dead = nudge(sticks.right_dead, way);
            },
        ))
        .child(switch_row(
            "stick-right-flip",
            "反转上下方向",
            tuning.flip_right_y,
            p,
            cx,
            |this, _| this.controller_draft.sticks.flip_right_y ^= true,
        ));
    let feel = if tuning.curve > 1.2 {
        0
    } else if tuning.curve < 0.9 {
        2
    } else {
        1
    };
    let drift = {
        let button = widgets::secondary_button("stick-fix-drift", "修复漂移", p).flex_none();
        if device.is_some() {
            button
                .on_click(cx.listener(|this, _, _, cx| this.fix_stick_drift(cx)))
                .pad_focus()
        } else {
            widgets::disabled(button)
        }
    };
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(title(
            "摇杆和扳机",
            "中间的阴影区域为死区，范围内的移动将被忽略。",
            p,
        ))
        .child(
            panel(p).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text))
                                    .child("视角或角色会自行移动？"),
                            )
                            .child(widgets::meta_text(
                                "松开两个摇杆，点击“修复漂移”。启动器会将各自的死区设为略大于摇杆静止时的偏移量。",
                                p,
                            )),
                    )
                    .child(drift),
            ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.0))
                .child(left)
                .child(right),
        )
        .child(
            panel(p)
                .child(widgets::eyebrow("两侧通用", p))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(p.text))
                                        .child("摇杆手感"),
                                )
                                .child(widgets::meta_text(
                                    "“精细”适合瞄准，“快速”方便迅速转向。",
                                    p,
                                )),
                        )
                        .child(segments(
                            "stick-feel",
                            &[("精细", feel == 0), ("均衡", feel == 1), ("快速", feel == 2)],
                            p,
                            cx,
                            |this, index, _| {
                                this.controller_draft.sticks.curve = [1.6, 1.0, 0.7][index.min(2)];
                            },
                        )),
                )
                .child(stepper(
                    "trigger-dead",
                    "扳机死区",
                    percent(tuning.trigger_dead),
                    tuning.trigger_dead * 2.0,
                    p,
                    cx,
                    |this, way| {
                        let sticks = &mut this.controller_draft.sticks;
                        sticks.trigger_dead = nudge(sticks.trigger_dead, way);
                    },
                ))
                .child(switch_row(
                    "stick-swap",
                    "交换左右摇杆",
                    tuning.swap,
                    p,
                    cx,
                    |this, _| this.controller_draft.sticks.swap ^= true,
                )),
        )
}

// ------------------------------------------------------------------------------------ mouse

fn mouse_page(
    app: &LauncherApp,
    kind: ControllerKind,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let mouse = app.controller_draft.mouse;
    let button = mouse.and_then(|mouse| mouse.button);
    let source = mouse.map_or(MouseSource::LeftStick, |mouse| mouse.source);
    let speed = mouse.map_or(1.0, |mouse| mouse.sensitivity());
    let waiting = app.controller_capturing;
    let mut hold = div().flex().flex_none().items_center().gap(px(8.0)).child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(if waiting { p.warn } else { p.text }))
            .child(match (waiting, button) {
                (true, _) => "请按下手柄上的任意按键",
                (false, Some(button)) => button.label(kind),
                (false, None) => "关闭",
            }),
    );
    if waiting {
        hold = hold.child(
            widgets::secondary_button("mouse-capture-cancel", "取消", p)
                .on_click(cx.listener(|this, _, _, cx| this.cancel_controller_mouse_capture(cx)))
                .pad_focus(),
        );
    } else {
        hold = hold.child(
            widgets::secondary_button(
                "mouse-bind",
                if button.is_some() {
                    "更改"
                } else {
                    "选择按键"
                },
                p,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.begin_controller_mouse_capture(cx);
                cx.notify();
            }))
            .pad_focus(),
        );
        if button.is_some() {
            hold = hold.child(
                widgets::ghost_button("mouse-clear", "关闭", p)
                    .on_click(cx.listener(|this, _, _, cx| this.clear_controller_mouse_button(cx)))
                    .pad_focus(),
            );
        }
    }
    let row = |label: &'static str, line: &'static str, control: Div| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgb(p.text))
                            .child(label),
                    )
                    .child(widgets::meta_text(line, p)),
            )
            .child(control)
    };
    let mut card = panel(p).child(row(
        "按住此键",
        "按住此键时可用手柄移动鼠标。保存配置方案后即可在这里试用。",
        hold,
    ));
    // Xbox controllers have no motion sensor, so the choice only shows to get away from tilt.
    if kind != ControllerKind::Xbox || source != MouseSource::LeftStick {
        card = card.child(row(
            "移动方式",
            "可用左摇杆、倾斜手柄或同时使用两种方式。",
            segments(
                "mouse-source",
                &[
                    ("左摇杆", source == MouseSource::LeftStick),
                    ("体感", source == MouseSource::Gyro),
                    ("两者", source == MouseSource::Both),
                ],
                p,
                cx,
                |this, index, cx| {
                    this.set_controller_mouse_source(
                        [MouseSource::LeftStick, MouseSource::Gyro, MouseSource::Both]
                            [index.min(2)],
                        cx,
                    );
                },
            ),
        ));
    }
    if source.uses_stick() {
        // The same switch as on the Sticks page: the stick is flipped everywhere or nowhere.
        card = card.child(switch_row(
            "mouse-flip-stick",
            "反转摇杆上下方向（游戏内也生效）",
            app.controller_draft.sticks.flip_left_y,
            p,
            cx,
            |this, _| this.controller_draft.sticks.flip_left_y ^= true,
        ));
    }
    if kind != ControllerKind::Xbox
        && let Some(mouse) = mouse.filter(|mouse| mouse.source.uses_tilt())
    {
        card = card.child(switch_row(
            "mouse-flip-tilt",
            "反转体感上下方向",
            mouse.flip_tilt,
            p,
            cx,
            |this, _| {
                if let Some(mouse) = this.controller_draft.mouse.as_mut() {
                    mouse.flip_tilt ^= true;
                }
            },
        ));
    }
    if mouse.is_some() {
        card = card.child(stepper(
            "mouse-speed",
            "速度",
            percent(speed),
            (speed - MOUSE_SPEED.0) / (MOUSE_SPEED.1 - MOUSE_SPEED.0),
            p,
            cx,
            |this, way| {
                if let Some(mouse) = this.controller_draft.mouse.as_mut() {
                    mouse.step_sensitivity(way);
                }
            },
        ));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(title(
            "鼠标控制",
            format!(
                "用于需要鼠标的菜单。按住指定按键时，{} 代替鼠标左键，{} 代替鼠标右键。",
                InputId::L2.label(kind),
                InputId::R2.label(kind)
            ),
            p,
        ))
        .child(card)
}

// ------------------------------------------------------------------------------------ tilt

fn tilt_page(
    app: &LauncherApp,
    device: Option<&DeviceSnapshot>,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let page = div().flex().flex_col().gap(px(12.0)).child(title(
        "体感控制",
        "倾斜手柄以控制转向或调整视角。下方模型会跟随手柄转动。",
        p,
    ));
    let Some((device, tilt)) = device.and_then(|device| Some((device, device.tilt?))) else {
        let line = match device.map(|device| device.kind) {
            None => "请连接 PlayStation 或 Switch 2 手柄以使用此功能。",
            Some(ControllerKind::Xbox) => {
                "Xbox 手柄没有运动传感器。请使用支持体感的 PlayStation 或 Switch 2 手柄。"
            }
            Some(_) => {
                "暂未收到手柄的运动数据。请移动手柄或重新连接。"
            }
        };
        return page.child(panel(p).child(widgets::meta_text(line, p)));
    };
    let leveling = tilt.leveling || device.left_tilt.is_some_and(|left| left.leveling);
    let id = device.id.clone();
    let level = widgets::secondary_button(
        "tilt-level",
        if leveling {
            "正在等待手柄静止"
        } else {
            "校准水平"
        },
        p,
    )
    .flex_none();
    let level = if leveling {
        widgets::disabled(level)
    } else {
        level
            .on_click(cx.listener(move |this, _, _, cx| this.level_controller(&id, cx)))
            .pad_focus()
    };
    let lean = |degrees: f32, more: &str, less: &str| match degrees.round() as i32 {
        0 => "水平".to_owned(),
        turn if turn > 0 => format!("向{more} {turn}°"),
        turn => format!("向{less} {}°", -turn),
    };
    let model = panel(p)
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .overflow_hidden()
                .child(controller_model::controller_model(
                    device.kind,
                    tilt.turn,
                    device.left_tilt.map(|left| left.turn),
                    &device.state,
                    p,
                )),
        )
        .child(number_line("左右倾斜", lean(tilt.right, "右", "左"), p))
        .child(number_line(
            "前后倾斜",
            lean(tilt.forward, "前", "后"),
            p,
        ))
        .child(widgets::divider(p))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .child(
                    div()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text))
                                .child("手柄会自行倾斜或转动？"),
                        )
                        .child(widgets::meta_text(
                            if device.kind == ControllerKind::Switch2JoyConPair {
                                "将两只 Joy-Con 放在水平面上，点击“校准水平”，然后松手静置 1 秒。游戏使用右手柄的体感数据。"
                            } else {
                                "将手柄放在水平面上，点击“校准水平”，然后松手静置 1 秒。"
                            },
                            p,
                        )),
                )
                .child(level),
        );
    let control = app.controller_draft.tilt;
    let moves = control.map(|control| control.moves);
    let mut card = panel(p).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgb(p.text))
                            .child("游戏中倾斜手柄时"),
                    )
                    .child(widgets::meta_text(
                        "“转向”模拟左摇杆左右移动，“调整视角”模拟右摇杆。两个摇杆仍能正常使用。",
                        p,
                    )),
            )
            .child(segments(
                "tilt-moves",
                &[
                    ("无操作", moves.is_none()),
                    ("转向", moves == Some(TiltUse::Steer)),
                    ("调整视角", moves == Some(TiltUse::Look)),
                ],
                p,
                cx,
                |this, index, _| {
                    let range = this.controller_draft.tilt.map(|control| control.range);
                    this.controller_draft.tilt = [None, Some(TiltUse::Steer), Some(TiltUse::Look)]
                        [index.min(2)]
                    .map(|moves| {
                        let new = TiltControl::new(moves);
                        TiltControl {
                            range: range.unwrap_or(new.range),
                            ..new
                        }
                    });
                },
            )),
    );
    if let Some(control) = control {
        let (low, high) = TILT_RANGE;
        card = card.child(stepper(
            "tilt-range",
            "摇杆推满时对应的倾角",
            format!("{:.0}\u{00b0}", control.range()),
            (control.range() - low) / (high - low),
            p,
            cx,
            |this, way| {
                if let Some(control) = this.controller_draft.tilt.as_mut() {
                    control.range += way * 5.0;
                    control.range = control.range();
                }
            },
        ));
    }
    page.child(model).child(card)
}

// ------------------------------------------------------------------------------------ profiles

fn profiles_page(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    // Loading another profile would throw away what is being edited.
    let locked = dirty(app);
    let new = widgets::secondary_icon_button(
        "controllers-new-profile",
        "icons/plus.svg",
        "新建配置方案",
        p,
    )
    .flex_none();
    let mut list = panel(p);
    for (index, profile) in app.controller_profiles.iter().enumerate() {
        let name = profile.name.clone();
        let on = name.eq_ignore_ascii_case(&app.controller_loaded.name);
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .when(index > 0, |row| {
                row.pt(px(12.0)).border_t_1().border_color(rgb(p.line))
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child(name.clone()),
                    )
                    .child(widgets::meta_text(profile_summary(profile), p)),
            );
        if on {
            row = row.child(widgets::status_chip("使用中", Tone::Success, p));
        } else {
            let load = widgets::secondary_button_sized(
                SharedString::from(format!("profile-load-{name}")),
                "使用",
                p,
                13.0,
                12.0,
                4.0,
            );
            let pick = name.clone();
            row = row.child(if locked {
                widgets::disabled(load)
            } else {
                load.on_click(cx.listener(move |this, _, _, cx| {
                    this.load_controller_profile(&pick, cx);
                    cx.notify();
                }))
                .pad_focus()
            });
        }
        if !name.eq_ignore_ascii_case(DEFAULT_PROFILE) {
            let drop = widgets::ghost_icon_button_sized(
                SharedString::from(format!("profile-delete-{name}")),
                "icons/trash.svg",
                "删除",
                p,
                13.0,
                12.0,
                4.0,
            );
            row = row.child(if locked {
                widgets::disabled(drop)
            } else {
                drop.on_click(cx.listener(move |this, _, _, cx| {
                    this.prompt_delete_controller_profile(&name);
                    cx.notify();
                }))
                .pad_focus()
            });
        }
        list = list.child(row);
    }
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .child(title(
                    "配置方案",
                    if locked {
                        "请先保存或撤销更改，再切换配置方案。"
                    } else {
                        "配置方案会一起保存按键、摇杆和鼠标设置。"
                    },
                    p,
                ))
                .child(if locked {
                    widgets::disabled(new)
                } else {
                    new.on_click(cx.listener(|this, _, _, cx| {
                        this.open_controller_new_dialog();
                        cx.notify();
                    }))
                    .pad_focus()
                }),
        )
        .child(list)
        .child(port_rules(app, p, cx))
}

/// Which port switches to which profile while it runs.
fn port_rules(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let ports: Vec<(String, String)> = app
        .ports
        .rows
        .iter()
        .filter(|row| row.installed)
        .map(|row| (row.id.clone(), row.name.clone()))
        .collect();
    let rules = profiles::port_profiles(&app.snapshot.settings);
    let mut card = panel(p)
        .child(widgets::eyebrow("为各移植版指定配置方案", p))
        .child(widgets::meta_text(
            "启动移植版时自动切换到指定方案，退出后恢复原方案。",
            p,
        ));
    if ports.is_empty() {
        return card.child(widgets::meta_text("请先安装一个移植版。", p));
    }
    for (port, profile) in &rules {
        let name = ports
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(port))
            .map_or(port.as_str(), |(_, name)| name.as_str());
        let port = port.clone();
        card = card.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(rgb(p.text))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .child(format!("{name} 使用 {profile}")),
                )
                .child(
                    widgets::ghost_button_sized(
                        SharedString::from(format!("port-rule-drop-{port}")),
                        "移除",
                        p,
                        13.0,
                        12.0,
                        4.0,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_controller_port_profile(&port, None, cx);
                    }))
                    .pad_focus(),
                ),
        );
    }
    let chosen = app
        .controller_rule_port
        .as_deref()
        .and_then(|id| ports.iter().find(|(port, _)| port.eq_ignore_ascii_case(id)))
        .unwrap_or(&ports[0])
        .clone();
    let ids: Vec<String> = ports.iter().map(|(id, _)| id.clone()).collect();
    let names: Vec<String> = app
        .controller_profiles
        .iter()
        .map(|profile| profile.name.clone())
        .collect();
    let current = rules
        .iter()
        .find(|(port, _)| port.eq_ignore_ascii_case(&chosen.0))
        .map(|(_, name)| name.clone());
    card.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .text_size(px(13.0))
            .text_color(rgb(p.text))
            .child("运行")
            .child(dropdown::choice(
                app,
                "port-rule-port",
                190.0,
                chosen.1.clone(),
                "移植版",
                ports
                    .iter()
                    .map(|(id, name)| (name.clone(), *id == chosen.0))
                    .collect(),
                p,
                cx,
                move |this, index, _| this.controller_rule_port = ids.get(index).cloned(),
            ))
            .child("时使用")
            .child(dropdown::choice(
                app,
                "port-rule-profile",
                190.0,
                current
                    .clone()
                    .unwrap_or_else(|| "当前配置方案".to_owned()),
                "配置方案",
                names
                    .iter()
                    .map(|name| (name.clone(), current.as_deref() == Some(name.as_str())))
                    .collect(),
                p,
                cx,
                move |this, index, cx| {
                    if let Some(name) = names.get(index) {
                        this.set_controller_port_profile(&chosen.0, Some(name), cx);
                    }
                },
            )),
    )
}

// ------------------------------------------------------------------------------------ setup

fn driver_row(driver: &DriverStatus, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let id = driver.id;
    let mut card = panel(p)
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(driver.title.clone()),
                )
                .child(widgets::status_chip(
                    if driver.ok { "已就绪" } else { "需要设置" },
                    if driver.ok {
                        Tone::Success
                    } else {
                        Tone::Warning
                    },
                    p,
                )),
        )
        .child(widgets::meta_text(driver.detail.clone(), p))
        .child(widgets::meta_text(driver.note.clone(), p));
    if let Some(action) = driver.action.clone() {
        let label = action.clone();
        card = card.child(
            div().flex().child(
                widgets::secondary_button_sized(
                    SharedString::from(format!("driver-install-{id}")),
                    action,
                    p,
                    13.0,
                    12.0,
                    8.0,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.install_controller_driver(id, &label, cx);
                    cx.notify();
                }))
                .pad_focus(),
            ),
        );
    }
    card
}

fn setup_page(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let gone = app.controllers_view.disconnected.len();
    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(title(
            "设置",
            "要让按键映射在游戏中生效，请先在这台电脑上完成以下设置。",
            p,
        ))
        .child(
            panel(p)
                .child(switch_row(
                    "controllers-ui-navigation",
                    "使用手柄操作启动器",
                    app.snapshot
                        .settings
                        .boolean("controllerUiNavigation", true),
                    p,
                    cx,
                    |this, cx| this.toggle_setting("controllerUiNavigation", cx),
                ))
                .child(switch_row(
                    "controllers-auto-pair",
                    "自动将处于配对模式的手柄与这台电脑配对",
                    auto_pair(app),
                    p,
                    cx,
                    |this, cx| this.toggle_setting("controllerAutoPair", cx),
                ))
                .child(widgets::meta_text(
                    "手柄只会记住一台设备。若要与附近的主机或手机配对，请先关闭此选项。",
                    p,
                ))
                .child(switch_row(
                    "controllers-demo-toggle",
                    "显示模拟手柄以试用各项功能",
                    app.controllers_demo,
                    p,
                    cx,
                    |this, cx| this.set_controller_demo(!this.controllers_demo, cx),
                ))
                .when(gone > 0, |card| {
                    card.child(
                        div().flex().child(
                            widgets::secondary_button(
                                "controllers-reconnect",
                                format!("重新连接（{gone}）"),
                                p,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.reconnect_controllers(cx)))
                            .pad_focus(),
                        ),
                    )
                }),
        );
    for driver in &app.controllers_drivers {
        page = page.child(driver_row(driver, p, cx));
    }
    let summary = vl_services::controllers::linux_input_summary();
    page.when(!summary.is_empty(), |page| {
        page.child(widgets::meta_text(summary, p))
    })
    .child(widgets::meta_text(
        "Switch 2 支持使用了 CareyScott/switch2controllerpc 的协议（MIT 许可）。保持 ViceLauncher 运行，按键映射即可在游戏中生效。",
        p,
    ))
}

// ------------------------------------------------------------------------------------ shell

/// What games get to see of this controller, with a way to fix it when that is nothing.
fn sight_line(device: &DeviceSnapshot, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    use vl_services::controllers::GameSight;
    let (icon, ink, text) = match device.sight {
        GameSight::Itself => (
            "icons/check.svg",
            p.success,
            "游戏可使用此手柄。",
        ),
        GameSight::Virtual => (
            "icons/check.svg",
            p.success,
            "ViceLauncher 运行时，游戏会将其识别为 Xbox 360 手柄。",
        ),
        GameSight::Nothing => (
            "icons/alert.svg",
            p.warn,
            "游戏暂时无法识别此手柄，需要先设置虚拟手柄。",
        ),
    };
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            svg()
                .flex_none()
                .path(icon)
                .size(px(14.0))
                .text_color(rgb(ink)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(13.0))
                .text_color(rgb(p.text))
                .child(text),
        )
        .when(device.sight == GameSight::Nothing, |row| {
            row.child(accent_button(
                "controller-sight-fix",
                "立即设置",
                p,
                cx,
                |this, cx| {
                    if cfg!(target_os = "linux") {
                        this.fix_controller_permissions(cx);
                    } else {
                        this.controllers_page = ControllersPage::Setup;
                    }
                },
            ))
        })
}

fn notice(text: &str, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let fix = vl_services::controllers::needs_input_permission_fix(text);
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .p(px(12.0))
        .rounded(px(10.0))
        .bg(widgets::with_alpha(p.warn, 0x1E))
        .child(
            svg()
                .path("icons/alert.svg")
                .size(px(16.0))
                .flex_none()
                .text_color(rgb(p.warn)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(13.0))
                .text_color(rgb(p.text))
                .child(text.to_owned()),
        )
        .when(fix, |row| {
            row.child(accent_button(
                "controller-fix-permissions",
                "修复",
                p,
                cx,
                |this, cx| this.fix_controller_permissions(cx),
            ))
        })
}

fn auto_pair(app: &LauncherApp) -> bool {
    app.snapshot.settings.boolean("controllerAutoPair", true)
}

/// One quiet line under the controllers: whether the launcher is looking for more.
fn search_line(app: &LauncherApp, p: &Palette) -> Div {
    let on = auto_pair(app);
    div()
        .px(px(12.0))
        .py(px(4.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            svg()
                .flex_none()
                .path(if on {
                    "icons/refresh.svg"
                } else {
                    "icons/alert.svg"
                })
                .size(px(12.0))
                .text_color(rgb(if on { widgets::chart_ink(p) } else { p.muted })),
        )
        .child(
            widgets::meta_text(
                if on {
                    "正在搜索手柄"
                } else {
                    "自动配对已关闭"
                },
                p,
            )
            .flex_1()
            .min_w(px(0.0)),
        )
}

/// How to put each kind of controller in pairing mode.
const PAIR_STEPS: [(&str, &str); 4] = [
    (
        "PS5",
        "同时按住创建键和 PS 键，直到灯条闪烁。",
    ),
    (
        "Xbox",
        "按住顶部的小配对键，直到 Xbox 键快速闪烁。",
    ),
    (
        "Switch 2",
        "按住小同步键，直到指示灯来回闪动。",
    ),
    (
        "其他",
        "按住说明书中标明的配对键，直到指示灯闪烁。",
    ),
];

pub fn pair_steps(p: &Palette) -> Div {
    let mut list = div().w_full().flex().flex_col().gap(px(8.0));
    for (name, how) in PAIR_STEPS {
        list = list.child(
            div()
                .flex()
                .gap(px(12.0))
                .text_size(px(13.0))
                .child(
                    div()
                        .flex_none()
                        .w(px(72.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(name),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_color(rgb(p.muted))
                        .child(how),
                ),
        );
    }
    list
}

/// What the search is doing right now, while there is something to say.
pub fn pair_banner(
    view: &ControllersSnapshot,
    auto: bool,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Option<Div> {
    let state = &view.pairing;
    let missing = view
        .devices
        .iter()
        .find_map(|device| device.kind.other_half());
    let (icon, head, line) = match (state, missing) {
        (PairState::Idle | PairState::Searching, Some(half)) => (
            "icons/refresh.svg",
            if half == ControllerKind::Switch2JoyConLeft {
                "正在搜索左侧 Joy-Con".to_owned()
            } else {
                "正在搜索右侧 Joy-Con".to_owned()
            },
            if auto || *state == PairState::Searching {
                "按一下这只手柄上的任意按键。首次连接本机时，请长按同步键。连接后两只手柄将组合使用。"
            } else {
                "按一下这只手柄上的任意按键。首次连接本机时，请点击“配对 Switch 2 手柄”并长按同步键。连接后两只手柄将组合使用。"
            },
        ),
        (PairState::Idle, None) => return None,
        (PairState::Searching, None) if auto => return None,
        (PairState::Ready, _) => (
            "icons/controller.svg",
            "发现处于配对模式的 Switch 2 手柄".to_owned(),
            "要在这台电脑上使用吗？如果正在和主机配对，请忽略此提示。",
        ),
        (PairState::Searching, None) => (
            "icons/refresh.svg",
            "按住手柄上的同步键，直到指示灯开始闪动".to_owned(),
            "手柄将与这台电脑配对。若要再次连接主机，请在主机上重新配对。",
        ),
        (PairState::Pairing(name), _) => (
            "icons/refresh.svg",
            format!("正在配对 {name}"),
            "请让手柄靠近电脑。配对需要几秒钟。",
        ),
        (PairState::Paired(name), _) => (
            "icons/check.svg",
            format!("{name} 已与这台电脑配对"),
            "以后每次打开手柄电源都会自动连接。",
        ),
    };
    let ready = *state == PairState::Ready;
    Some(
        panel(p)
            .flex_row()
            .items_center()
            .child(
                svg()
                    .flex_none()
                    .path(icon)
                    .size(px(16.0))
                    .text_color(rgb(widgets::chart_ink(p))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child(head),
                    )
                    .child(widgets::meta_text(line, p)),
            )
            .when(ready, |row| {
                row.child(accent_button(
                    "controllers-pair-found",
                    "在这台电脑上使用",
                    p,
                    cx,
                    |this, cx| this.pair_controller(cx),
                ))
            }),
    )
}

/// Stays at the bottom of the page while there is something to save.
fn save_bar(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let new = app.controller_loaded.is_default_name();
    let copy = format!("{} 副本", app.controller_draft.name);
    div()
        .flex_none()
        .px(px(24.0))
        .py(px(12.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .border_t_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.panel))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(if new {
                            "请将更改保存为配置方案后再使用".to_owned()
                        } else {
                            format!(
                                "对“{}”的更改尚未保存",
                                app.controller_loaded.name
                            )
                        }),
                )
                .child(widgets::meta_text("保存后，修改就会在游戏中生效。", p)),
        )
        .child(
            widgets::ghost_button("mapping-revert", "全部撤销", p)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.revert_controller_draft(cx);
                    cx.notify();
                }))
                .pad_focus(),
        )
        .when(!new, |bar| {
            bar.child(
                widgets::secondary_button("mapping-save-as", "另存为新方案", p)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_controller_save_dialog(copy.clone());
                        cx.notify();
                    }))
                    .pad_focus(),
            )
        })
        .child(accent_button("mapping-save", "保存", p, cx, |this, cx| {
            this.save_controller_draft(cx)
        }))
}

pub fn render(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let device = selected(app);
    let kind = device.map_or_else(|| app.controller_kind(), |device| device.kind);
    let page = match app.controllers_page {
        ControllersPage::Live => match device {
            Some(device) => live_page(app, device, p, cx),
            None => searching(app, p, cx),
        },
        ControllersPage::Buttons => div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(title(
                "按键",
                if kind.is_switch() {
                    "在左侧选择按键，在右侧设置游戏内的功能。A、B、X、Y 默认与手柄上的标识一致。"
                } else {
                    "在左侧选择按键，在右侧设置游戏内的功能。"
                },
                p,
            ))
            .child(controllers_mapping::render(app, kind, device, p, cx)),
        ControllersPage::Sticks => sticks_page(app, device, p, cx),
        ControllersPage::Mouse => mouse_page(app, kind, p, cx),
        ControllersPage::Tilt => tilt_page(app, device, p, cx),
        ControllersPage::Profiles => profiles_page(app, p, cx),
        ControllersPage::Setup => setup_page(app, p, cx),
    };
    let note = app.controllers_view.note.trim();
    let content = div()
        .w_full()
        .max_w(px(1100.0))
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .children(pair_banner(&app.controllers_view, auto_pair(app), p, cx))
        .when(!note.is_empty(), |this| this.child(notice(note, p, cx)))
        .child(widgets::rise(
            page,
            format!("controllers-in-{}", app.controllers_page.label()),
            0,
        ));
    div()
        .size_full()
        .flex()
        .child(side_menu(app, p, cx))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "controllers-scroll-{}",
                            app.controllers_page.label()
                        )))
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .child(content),
                )
                .when(dirty(app), |column| column.child(save_bar(app, p, cx))),
        )
        .when(app.controllers_page == ControllersPage::Buttons, |row| {
            row.child(controllers_mapping::editor(app, kind, p, cx))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vl_core::controller::Target;

    #[test]
    fn dead_zone_steps_stay_even_and_in_range() {
        let mut value = 0.0;
        for _ in 0..30 {
            value = nudge(value, 1.0);
        }
        assert_eq!(percent(value), "50%");
        assert_eq!(percent(nudge(0.1, -1.0)), "8%");
        assert_eq!(nudge(0.0, -1.0), 0.0);
        // A value Fix drift left between two steps still moves.
        assert!(nudge(0.07, 1.0) > 0.07 && nudge(0.07, -1.0) < 0.07);
    }

    #[test]
    fn summaries_name_what_a_profile_changes() {
        let mut profile = ControllerProfile::new("Test");
        assert_eq!(profile_summary(&profile), "未做更改");
        profile.set_target(InputId::South, Target::Disabled);
        profile.sticks.swap = true;
        assert_eq!(
            profile_summary(&profile),
            "已调整 1 个按键  ·  已调整摇杆"
        );
        profile.tilt = Some(TiltControl::new(TiltUse::Steer));
        assert!(profile_summary(&profile).ends_with("体感控制"));
    }
}
