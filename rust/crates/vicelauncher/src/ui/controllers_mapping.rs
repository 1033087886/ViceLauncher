//! The Buttons page: every button on the controller and what the game gets for it.
use super::pad::PadFocusExt;

use crate::ui::language::ParentElement;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Role, SharedString, Stateful, div, px, rgb, svg};

use super::app::LauncherApp;
use super::controller_diagram;
use super::pages::{accent_button, segments};
use super::palette::Palette;
use super::widgets;
use vl_core::controller::{
    ControllerKind, InputId, Key, PAD_TARGETS, PadState, Target, identity_target, output_label,
};
use vl_services::controllers::DeviceSnapshot;

const EDITOR_WIDTH: f32 = 344.0;

/// One choice in the picker.
fn choice(
    input: InputId,
    target: Target,
    label: &'static str,
    current: Target,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Stateful<Div> {
    let on = current == target;
    div()
        .id(SharedString::from(format!("map-{input:?}-{target:?}")))
        .role(Role::Button)
        .aria_label(SharedString::from(format!("Send {}", target.describe())))
        .cursor_pointer()
        .min_w(px(36.0))
        .h(px(28.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(rgb(if on { p.accent } else { p.panel2 }))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if on { p.accent_text } else { p.text }))
        .when(!on, |this| this.hover(|style| style.bg(rgb(p.line))))
        .active(|style| style.opacity(0.72))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.set_controller_mapping(input, target, cx);
        }))
        .pad_focus_ring(6.0)
}

/// The button being changed; the page always has one so the right side is never empty.
fn chosen(app: &LauncherApp) -> InputId {
    app.controller_picker.unwrap_or(InputId::South)
}

/// The keys in the order people look for them.
const KEY_GROUPS: [(&str, std::ops::Range<usize>); 5] = [
    ("ARROWS AND COMMON KEYS", 48..60),
    ("LETTERS", 0..26),
    ("NUMBERS", 26..36),
    ("FUNCTION KEYS", 36..48),
    ("OTHER KEYS", 60..66),
];

/// Beside the list: the chosen button on the controller, what it does, and what it could do.
pub fn editor(
    app: &LauncherApp,
    kind: ControllerKind,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> AnyElement {
    let input = chosen(app);
    let current = app.controller_draft.target(input);
    let usual = identity_target(input);
    let changed = current != usual;
    let kind_now = match current {
        Target::Key { .. } => 1,
        Target::Disabled => 2,
        _ => 0,
    };
    let tab = app
        .controller_target_tab
        .filter(|(shown, _)| *shown == input)
        .map_or(kind_now, |(_, tab)| tab);
    let group = || div().flex().flex_wrap().gap(px(4.0));
    let choices = match tab {
        1 => {
            let mut keys = div().flex().flex_col().gap(px(8.0));
            for (name, range) in KEY_GROUPS {
                let mut row = group();
                for key in Key::ALL.iter().copied().skip(range.start).take(range.len()) {
                    row = row.child(choice(
                        input,
                        Target::Key { key },
                        key.label(),
                        current,
                        p,
                        cx,
                    ));
                }
                keys = keys.child(widgets::eyebrow(name, p)).child(row);
            }
            keys
        }
        2 => div().child(widgets::meta_text(
            "Pressing this button does nothing in games.",
            p,
        )),
        _ => {
            let mut buttons = group();
            for button in PAD_TARGETS {
                buttons = buttons.child(choice(
                    input,
                    Target::Pad { button },
                    output_label(button),
                    current,
                    p,
                    cx,
                ));
            }
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(buttons)
                .child(widgets::meta_text(
                    "Games see an Xbox controller, so these are its button names.",
                    p,
                ))
        }
    };
    let mut shown = PadState::default().press(input);
    match input {
        InputId::L2 => shown.l2 = 1.0,
        InputId::R2 => shown.r2 = 1.0,
        _ => {}
    }
    div()
        .id("mapping-editor")
        .flex_none()
        .w(px(EDITOR_WIDTH))
        .h_full()
        .overflow_y_scroll()
        .border_l_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.panel))
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .overflow_hidden()
                .child(controller_diagram::controller_diagram_sized(
                    kind,
                    &shown,
                    EDITOR_WIDTH - 40.0,
                    p,
                )),
        )
        .child(
            div()
                .child(widgets::eyebrow("BUTTON", p))
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(input.label(kind)),
                )
                .child(widgets::meta_text(
                    if changed {
                        format!("In games it is now {}", current.describe())
                    } else {
                        "Works as normal in games".to_owned()
                    },
                    p,
                )),
        )
        .child(div().flex().child(segments(
            "mapping-kind",
            &[
                ("Button", tab == 0),
                ("Keyboard key", tab == 1),
                ("Off", tab == 2),
            ],
            p,
            cx,
            move |this, index, cx| {
                this.controller_picker = Some(input);
                this.controller_target_tab = Some((input, index as u8));
                if index == 2 {
                    this.set_controller_mapping(input, Target::Disabled, cx);
                }
            },
        )))
        .child(choices)
        .when(changed, |side| {
            side.child(
                div().flex().child(
                    widgets::secondary_button("mapping-one-normal", "Back to normal", p)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.controller_target_tab = None;
                            this.set_controller_mapping(input, usual, cx);
                        }))
                        .pad_focus(),
                ),
            )
        })
        .into_any_element()
}

fn button_row(
    app: &LauncherApp,
    input: InputId,
    kind: ControllerKind,
    pressed: bool,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Stateful<Div> {
    let target = app.controller_draft.target(input);
    let open = chosen(app) == input;
    let changed = target != identity_target(input);
    div()
        .id(SharedString::from(format!("map-row-{}", input.index())))
        .role(Role::Button)
        .aria_label(SharedString::from(format!(
            "{} is {}",
            input.label(kind),
            target.describe()
        )))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(rgb(if open || pressed { p.accent } else { p.line }))
        .when(pressed, |row| row.bg(widgets::with_alpha(p.accent, 0x22)))
        .hover(|style| style.bg(rgb(p.panel2)))
        .text_size(px(13.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_color(rgb(p.text))
                .child(input.label(kind)),
        )
        .when(changed, |row| {
            row.child(
                svg()
                    .flex_none()
                    .path("icons/chevron-right.svg")
                    .size(px(12.0))
                    .text_color(rgb(p.muted)),
            )
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text))
                    .child(target.short()),
            )
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.controller_picker = Some(input);
            this.controller_target_tab = None;
            cx.notify();
        }))
        .pad_focus_ring(10.0)
}

/// Ready-made changes for the usual wishes.
fn quick_changes(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> Div {
    let finding = app.controller_finding;
    let mut row = div().flex().flex_wrap().items_center().gap(px(8.0));
    row = row.child(accent_button(
        "mapping-find",
        if finding {
            "Press it now (click to cancel)"
        } else {
            "Choose by pressing the button"
        },
        p,
        cx,
        |this, cx| this.toggle_find_button(cx),
    ));
    type Pairs = &'static [(InputId, InputId)];
    let swaps: [(&'static str, &'static str, Pairs); 2] = [
        (
            "mapping-swap-face",
            "Swap A with B and X with Y",
            &[
                (InputId::South, InputId::East),
                (InputId::West, InputId::North),
            ],
        ),
        (
            "mapping-swap-shoulders",
            "Swap bumpers with triggers",
            &[(InputId::L1, InputId::L2), (InputId::R1, InputId::R2)],
        ),
    ];
    for (id, label, pairs) in swaps {
        row = row.child(
            widgets::secondary_button(id, label, p)
                .on_click(cx.listener(move |this, _, _, cx| {
                    for (one, other) in pairs {
                        this.controller_draft.swap_targets(*one, *other);
                    }
                    cx.notify();
                }))
                .pad_focus(),
        );
    }
    if !app.controller_draft.mappings.is_empty() {
        row = row.child(
            widgets::ghost_button("mapping-normal", "All back to normal", p)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.controller_draft.mappings.clear();
                    this.controller_picker = None;
                    cx.notify();
                }))
                .pad_focus(),
        );
    }
    row
}

pub fn render(
    app: &LauncherApp,
    kind: ControllerKind,
    device: Option<&DeviceSnapshot>,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(quick_changes(app, p, cx));
    for group in [
        "Face buttons",
        "D-pad",
        "Bumpers and triggers",
        "Stick clicks",
        "System buttons",
        "Extra buttons",
    ] {
        // An input this pad lacks is only listed while something is mapped to it.
        let inputs: Vec<InputId> = InputId::ALL
            .into_iter()
            .filter(|input| {
                input.group() == group
                    && (input.present_on(kind) || app.controller_draft.mappings.contains_key(input))
            })
            .collect();
        if inputs.is_empty() {
            continue;
        }
        let mut card = widgets::panel_card(p, 16.0)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(widgets::eyebrow(group.to_uppercase(), p));
        // Two to a line; the chosen one is changed on the right.
        for pair in inputs.chunks(2) {
            let mut line = div().flex().gap(px(8.0));
            for input in pair {
                let pressed = device.is_some_and(|device| device.state.is_down(*input));
                line = line.child(
                    button_row(app, *input, kind, pressed, p, cx)
                        .flex_1()
                        .min_w(px(0.0)),
                );
            }
            if pair.len() == 1 {
                line = line.child(div().flex_1());
            }
            card = card.child(line);
        }
        page = page.child(card);
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_groups_hold_every_key_once() {
        let mut seen: Vec<usize> = KEY_GROUPS
            .into_iter()
            .flat_map(|(_, range)| range)
            .collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..Key::ALL.len()).collect::<Vec<_>>());
    }
}
