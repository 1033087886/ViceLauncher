//! The settings of one installed mod, read from and written to its own text file.

use std::path::{Path, PathBuf};

use crate::ui::language::ParentElement;
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, Role, SharedString, div, px, rgb};
use vl_services::mod_info::{self, ModSetting};

use super::actions::{DialogAction, DialogState};
use super::app::LauncherApp;
use super::dropdown;
use super::pad::PadFocusExt;
use super::palette::Palette;
use super::widgets;

/// shortcut: a longer file shows only its start, draw just the rows in view if one turns up
const MOST_ROWS: usize = 400;

pub struct ModSettingsView {
    port_id: String,
    name: String,
    files: Vec<PathBuf>,
    chosen: usize,
    settings: Result<Vec<ModSetting>, String>,
}

impl ModSettingsView {
    fn read(&mut self) {
        self.settings = self
            .files
            .get(self.chosen)
            .map_or_else(|| Ok(Vec::new()), |file| mod_info::read_settings(file));
    }
}

impl LauncherApp {
    pub fn open_mod_settings(
        &mut self,
        mod_id: &str,
        port_id: &str,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        let mut view = ModSettingsView {
            port_id: port_id.to_owned(),
            name: name.to_owned(),
            files: mod_info::settings_of(
                &self.snapshot.local_root,
                &self.snapshot.settings,
                port_id,
                mod_id,
            ),
            chosen: 0,
            settings: Ok(Vec::new()),
        };
        view.read();
        self.mod_settings = Some(view);
        super::pad::reset_focus();
        cx.notify();
    }

    pub fn change_mod_setting(
        &mut self,
        file: &Path,
        setting: &ModSetting,
        value: &str,
        cx: &mut Context<Self>,
    ) {
        let running = self
            .mod_settings
            .as_ref()
            .is_some_and(|view| vl_services::install::is_running(&view.port_id));
        let result = if running {
            Err("Close the port first, so that the mod does not write over it.".to_owned())
        } else {
            mod_info::write_setting(file, setting, value)
        };
        match result {
            Ok(()) => self.set_status(format!("{} saved", setting.key), true, cx),
            Err(error) => self.show_info("Could not save the setting", error),
        }
        if let Some(view) = self.mod_settings.as_mut() {
            view.read();
        }
        cx.notify();
    }
}

pub fn render(
    app: &LauncherApp,
    view: &ModSettingsView,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let running = vl_services::install::is_running(&view.port_id);
    let names: Vec<(String, bool)> = view
        .files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            (name.into_owned(), index == view.chosen)
        })
        .collect();
    let mut bar = div().flex().items_center().gap(px(8.0));
    if names.len() > 1 {
        bar = bar.child(dropdown::choice(
            app,
            "mod-settings-file",
            240.0,
            names[view.chosen].0.clone(),
            "Choose a settings file",
            names,
            p,
            cx,
            |this, index, cx| {
                if let Some(view) = this.mod_settings.as_mut() {
                    view.chosen = index;
                    view.read();
                }
                cx.notify();
            },
        ));
    }
    if let Some(file) = view.files.get(view.chosen).cloned() {
        bar = bar.child(
            widgets::secondary_icon_button(
                "mod-settings-open",
                "icons/arrow-up-right.svg",
                "Open the file",
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Err(error) = vl_platform::open_path(&file) {
                    this.show_info("Could not open the file", error);
                }
                cx.notify();
            }))
            .pad_focus(),
        );
    }
    let mut page = div()
        .w_full()
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    widgets::secondary_icon_button(
                        "mod-settings-back",
                        "icons/arrow-left.svg",
                        "Back",
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.mod_settings = None;
                        super::pad::reset_focus();
                        cx.notify();
                    }))
                    .pad_focus(),
                )
                .child(bar),
        )
        .child(
            div()
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text))
                        .child(format!("{} settings", view.name)),
                )
                .child(widgets::meta_text(
                    if running {
                        "Close the port to change these."
                    } else {
                        "Saved right away. They count from the next time you start the port."
                    },
                    p,
                )),
        );
    let settings = match &view.settings {
        Ok(settings) if !settings.is_empty() => settings,
        Ok(_) => {
            return page.child(widgets::empty_note(
                "icons/sliders.svg",
                "This file has no settings the launcher can show. Open the file to look at it.",
                p,
            ));
        }
        Err(error) => {
            return page.child(widgets::empty_note("icons/alert.svg", error.clone(), p));
        }
    };
    let shown = &settings[..settings.len().min(MOST_ROWS)];
    for (group, rows) in shown.chunk_by(|a, b| a.section == b.section).enumerate() {
        let mut card = widgets::panel_card(p, 16.0)
            .w_full()
            .p(px(16.0))
            .flex()
            .flex_col()
            .child(div().mb(px(8.0)).child(widgets::eyebrow(
                if rows[0].section.is_empty() {
                    "SETTINGS".to_owned()
                } else {
                    rows[0].section.to_uppercase()
                },
                p,
            )));
        for (index, setting) in rows.iter().enumerate() {
            card = card.child(setting_row(
                view,
                setting,
                &format!("{group}-{index}"),
                running,
                p,
                cx,
            ));
        }
        page = page.child(card);
    }
    if shown.len() < settings.len() {
        page = page.child(widgets::meta_text(
            "This file is longer. Open it to change the rest.",
            p,
        ));
    }
    page
}

fn setting_row(
    view: &ModSettingsView,
    setting: &ModSetting,
    id: &str,
    running: bool,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Div {
    let file = view.files[view.chosen].clone();
    let one = setting.clone();
    let control = if let (Some(on), Some(other)) = (setting.is_on(), setting.flipped()) {
        let toggle = div()
            .id(SharedString::from(format!("mod-value-{id}")))
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "Turn {} on or off",
                setting.key
            )))
            .flex_none()
            .child(widgets::switch(
                SharedString::from(format!("mod-value-knob-{id}")),
                on,
                p,
            ));
        if running {
            toggle.opacity(0.5)
        } else {
            toggle
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change_mod_setting(&file, &one, &other, cx);
                }))
                .pad_focus_ring(10.0)
        }
    } else {
        let label = if setting.value.is_empty() {
            "Empty".to_owned()
        } else if setting.value.chars().count() > 40 {
            setting.value.chars().take(39).collect::<String>() + "\u{2026}"
        } else {
            setting.value.clone()
        };
        let button = widgets::secondary_button_sized(
            SharedString::from(format!("mod-value-{id}")),
            label,
            p,
            13.0,
            16.0,
            8.0,
        );
        if running {
            widgets::disabled(button)
        } else {
            button
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.queue_dialog(DialogState::prompt(
                        one.key.clone(),
                        one.note.clone(),
                        &["Value"],
                        &[&one.value],
                        "Save",
                        DialogAction::ModSettingValue {
                            file: file.clone(),
                            setting: one.clone(),
                        },
                    ));
                    cx.notify();
                }))
                .pad_focus()
        }
    };
    div()
        .py(px(12.0))
        .border_t_1()
        .border_color(rgb(p.line))
        .flex()
        .items_center()
        .gap(px(16.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(setting.key.clone()),
                )
                .when(!setting.note.is_empty(), |text| {
                    text.child(widgets::meta_text(setting.note.clone(), p))
                }),
        )
        .child(control)
}
