//! Real dropdown controls: the field opens a menu so any option can be picked directly.
use super::pad::PadFocusExt;

use crate::ui::language::{LANGUAGES, ParentElement, index_of};
use gpui::prelude::*;
use gpui::{
    Anchor, AnchoredPositionMode, Context, Div, FontWeight, MouseButton, Role, SharedString,
    anchored, deferred, div, point, px, rgb, svg,
};

use super::app::LauncherApp;
use super::palette::Palette;
use super::widgets;

/// A field that opens a list of choices below it. `id` stays on the trigger so pad focus and
/// accessibility labels keep working like the old cycling buttons did.
#[allow(clippy::too_many_arguments)]
pub fn choice(
    app: &LauncherApp,
    id: impl Into<SharedString>,
    width: f32,
    label: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    options: Vec<(String, bool)>,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
    on_pick: impl Fn(&mut LauncherApp, usize, &mut Context<LauncherApp>) + Clone + 'static,
) -> Div {
    let id: SharedString = id.into();
    let open = app.open_dropdown.as_ref() == Some(&id);
    let field = widgets::field_box(label, width, true, p)
        .when(open, |this| this.border_color(rgb(p.accent)))
        .hover(|style| style.border_color(rgb(p.muted)));
    choice_on(app, id, width, field, aria_label, options, p, cx, on_pick)
}

/// The language of the launcher, each under its own name.
pub fn language(
    app: &LauncherApp,
    id: &'static str,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let current = index_of(app.snapshot.settings.string("language"));
    choice(
        app,
        id,
        180.0,
        LANGUAGES[current].1,
        "Language",
        LANGUAGES
            .iter()
            .enumerate()
            .map(|(index, (_, name, _))| ((*name).to_owned(), index == current))
            .collect(),
        p,
        cx,
        |this, index, cx| this.set_setting("language", LANGUAGES[index].0.into(), cx),
    )
}

/// The same menu on a trigger of the caller's own.
#[allow(clippy::too_many_arguments)]
pub fn choice_on(
    app: &LauncherApp,
    id: impl Into<SharedString>,
    width: f32,
    trigger: impl IntoElement,
    aria_label: impl Into<SharedString>,
    options: Vec<(String, bool)>,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
    on_pick: impl Fn(&mut LauncherApp, usize, &mut Context<LauncherApp>) + Clone + 'static,
) -> Div {
    let id: SharedString = id.into();
    let aria_label: SharedString = aria_label.into();
    let open = app.open_dropdown.as_ref() == Some(&id);
    let (close_id, toggle_id) = (id.clone(), id.clone());
    let trigger = div()
        .id(id.clone())
        .role(Role::Button)
        .aria_label(aria_label)
        .cursor_pointer()
        .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
            if this.open_dropdown.as_ref() == Some(&close_id) {
                this.open_dropdown = None;
                cx.notify();
            }
        }))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_dropdown = if this.open_dropdown.as_ref() == Some(&toggle_id) {
                None
            } else {
                Some(toggle_id.clone())
            };
            cx.notify();
        }))
        .child(trigger)
        .pad_focus_ring(6.0);
    let mut wrap = div().relative().child(trigger);
    if !open {
        return wrap;
    }
    let mut menu = div()
        .id(SharedString::from(format!("dropdown-menu-{id}")))
        .occlude()
        .w(px(width.max(140.0)))
        .max_h(px(280.0))
        .overflow_y_scroll()
        .rounded(px(10.0))
        .bg(rgb(p.panel))
        .map(|menu| widgets::floating(menu, p))
        .p(px(4.0))
        .flex()
        .flex_col()
        .gap(px(2.0));
    for (index, (text, selected)) in options.into_iter().enumerate() {
        let pick = on_pick.clone();
        let item = div()
            .id(SharedString::from(format!("{id}-option-{index}")))
            .role(Role::Button)
            .aria_label(text.clone())
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .px(px(8.0))
            .py(px(8.0))
            .rounded(px(6.0))
            .text_size(px(13.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(if selected { p.accent } else { p.text }))
            .when(selected, |this| {
                this.bg(widgets::with_alpha(p.accent, 0x22))
            })
            .hover(|style| style.bg(rgb(p.panel2)))
            // Select on press: the trigger's outside-click handler closes on mouse down too.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.open_dropdown = None;
                    pick(this, index, cx);
                    cx.notify();
                }),
            )
            .pad_menu_focus()
            .child(text);
        menu = menu.child(item.when(selected, |this| {
            this.child(
                svg()
                    .flex_none()
                    .path("icons/check.svg")
                    .size(px(12.0))
                    .text_color(rgb(p.accent)),
            )
        }));
    }
    wrap = wrap.child(deferred(
        anchored()
            .anchor(Anchor::TopLeft)
            .position_mode(AnchoredPositionMode::Local)
            .position(point(px(0.0), px(4.0)))
            .snap_to_window_with_margin(px(8.0))
            .child(widgets::drop_open(menu, format!("dropdown-open-{id}"))),
    ));
    wrap
}
