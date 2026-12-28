//! Save Manager screen (the WPF `SaveManagerWindow` view).
use super::pad::PadFocusExt;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Role, SharedString, Stateful, div, px, rgb};

pub use vl_services::save_manager::{SaveManagerView, SaveSlotRow, SaveSyncPortRow};

use super::app::LauncherApp;
use super::palette::Palette;
use super::widgets;

fn small_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kind: u8,
    p: &Palette,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let mut button = div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label.clone())
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(27.0))
        .px(px(8.0))
        .py(px(4.0))
        .ml(px(4.0))
        .rounded(px(10.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .active(|style| style.opacity(0.72))
        .child(label);
    button = match kind {
        0 => button
            .bg(rgb(p.panel2))
            .border_1()
            .border_color(rgb(p.line))
            .text_color(rgb(p.text))
            .hover(|style| style.border_color(rgb(p.muted)).opacity(0.86)),
        1 => button
            .border_1()
            .border_color(gpui::rgba(0x00000000))
            .text_color(rgb(p.muted))
            .hover(|style| style.border_color(rgb(p.muted)).opacity(0.86)),
        _ => button
            .border_1()
            .border_color(rgb(p.danger))
            .text_color(rgb(p.danger))
            .hover(|style| style.opacity(0.86)),
    };
    button
}

fn badge(text: impl Into<SharedString>, p: &Palette) -> Div {
    let text = text.into();
    let tone = match text.as_ref() {
        "自动备份" => widgets::Tone::Info,
        "可用" => widgets::Tone::Success,
        _ => widgets::Tone::Neutral,
    };
    widgets::status_chip(text, tone, p).mr(px(8.0))
}

fn section_head(
    _id: &'static str,
    title: &'static str,
    count: Option<String>,
    first: bool,
    p: &Palette,
) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .justify_between()
        .mt(px(if first { 0.0 } else { 24.0 }))
        .mb(px(8.0))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.muted))
                .child(title),
        );
    if let Some(count) = count {
        row = row.child(widgets::meta_text(count, p));
    }
    row
}

fn row_shell(
    id: String,
    title_row: Div,
    detail: String,
    buttons: Vec<AnyElement>,
    p: &Palette,
) -> AnyElement {
    let mut actions = div().flex_none().flex().items_center().ml(px(12.0));
    for button in buttons {
        actions = actions.child(button);
    }
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .rounded(px(10.0))
        .bg(rgb(p.panel))
        .border_1()
        .border_color(rgb(p.line))
        .px(px(16.0))
        .py(px(12.0))
        .pr(px(12.0))
        .mb(px(8.0))
        .hover(|style| style.border_color(rgb(p.muted)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(title_row)
                .when(!detail.is_empty(), |this| {
                    this.child(
                        div()
                            .mt(px(4.0))
                            .text_size(px(11.0))
                            .text_color(rgb(p.muted))
                            .child(detail),
                    )
                }),
        )
        .child(actions)
        .into_any_element()
}

fn story_chip(progress: &str, p: &Palette) -> Div {
    widgets::status_chip(format!("剧情进度 {progress}"), widgets::Tone::Info, p).mr(px(8.0))
}

fn section_note(text: &'static str, p: &Palette) -> Div {
    div()
        .mb(px(8.0))
        .text_size(px(11.0))
        .line_height(px(16.0))
        .text_color(rgb(p.muted))
        .child(text)
}

fn sync_card(
    data: &vl_services::save_manager::SaveManagerData,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> gpui::Stateful<Div> {
    let enabled = data.sync_enabled;
    div()
        .id("save-sync-toggle")
        .role(Role::Button)
        .aria_label("在所有移植版之间同步存档")
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(12.0))
        .px(px(16.0))
        .py(px(12.0))
        .mb(px(8.0))
        .rounded(px(10.0))
        .bg(rgb(p.panel))
        .border_1()
        .border_color(if enabled {
            widgets::with_alpha(p.success, 0x88)
        } else {
            rgb(p.line)
        })
        .hover(|style| style.opacity(0.92))
        .on_click(cx.listener(|this, _, _, cx| this.toggle_save_sync(cx)))
        .pad_focus()
        .child(widgets::switch("save-sync-switch", enabled, p))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if enabled { p.success } else { p.text }))
                        .child(if enabled {
                            "存档同步已开启"
                        } else {
                            "在所有移植版之间同步存档"
                        }),
                )
                .child(
                    div()
                        .mt(px(4.0))
                        .text_size(px(11.0))
                        .text_color(rgb(p.muted))
                        .child(if enabled {
                            "各移植版将使用为其选择的存档。覆盖前会先备份原存档。"
                        } else {
                            "让所有移植版共用存档库中的同一份存档。"
                        }),
                )
                .child(
                    div()
                        .mt(px(4.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.warn))
                        .child(if enabled {
                            "注意：已开启存档同步。各移植版的原存档会先备份，再由所选存档覆盖。"
                        } else {
                            "注意：开启后会先备份各移植版的原存档，再用所选存档覆盖。"
                        }),
                ),
        )
}

fn title_with_badge(
    name: String,
    badge_text: Option<String>,
    progress: Option<&str>,
    p: &Palette,
) -> Div {
    let mut row = div().flex().items_center();
    if let Some(text) = badge_text {
        row = row.child(badge(text, p));
    }
    if let Some(progress) = progress {
        row = row.child(story_chip(progress, p));
    }
    row.child(
        div()
            .min_w(px(0.0))
            .truncate()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text))
            .child(name),
    )
}

fn slot_list_row(
    app: &LauncherApp,
    section: &'static str,
    index: usize,
    row: &SaveSlotRow,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> AnyElement {
    let port_id = app
        .save_manager
        .as_ref()
        .map(|view| view.data.port_id.clone())
        .unwrap_or_default();
    let archive = if row.archive.is_empty() {
        row.name.clone()
    } else {
        row.archive.clone()
    };
    let slot = archive.clone();
    let restore = small_button(format!("save-{section}-{index}-restore"), "恢复", 0, p)
        .on_click(cx.listener({
            let port_id = port_id.clone();
            let slot = slot.clone();
            let created = row.created.clone();
            move |this, _, _, cx| {
                this.confirm_restore_save(&port_id, &slot, false, &created, cx);
            }
        }))
        .pad_focus()
        .into_any_element();
    let export = small_button(format!("save-{section}-{index}-export"), "导出…", 1, p)
        .on_click(cx.listener({
            let port_id = port_id.clone();
            let slot = slot.clone();
            move |this, _, _, cx| this.export_save_slot(&port_id, &slot, false, cx)
        }))
        .pad_focus()
        .into_any_element();
    let rename = small_button(format!("save-{section}-{index}-rename"), "重命名…", 1, p)
        .on_click(cx.listener({
            let port_id = port_id.clone();
            let slot = slot.clone();
            let name = row.name.clone();
            let note = row.note.clone();
            move |this, _, window, cx| {
                this.open_dialog(
                    super::actions::DialogState::prompt(
                        format!("重命名“{name}”"),
                        "修改此存档的显示名称和备注。",
                        &["名称", "备注"],
                        &[&name, &note],
                        "保存",
                        super::actions::DialogAction::RenameSlot {
                            port_id: port_id.clone(),
                            slot: slot.clone(),
                        },
                    ),
                    window,
                    cx,
                );
            }
        }))
        .pad_focus()
        .into_any_element();
    let delete = small_button(format!("save-{section}-{index}-delete"), "删除", 2, p)
        .on_click(cx.listener({
            let port_id = port_id.clone();
            let slot = slot.clone();
            let name = row.name.clone();
            move |this, _, window, cx| {
                this.open_dialog(
                    super::actions::DialogState::confirm(
                        format!("要删除“{name}”吗？"),
                        "将从存档库中删除此压缩包。当前存档文件夹中的内容会保留。",
                        "删除",
                        true,
                        super::actions::DialogAction::DeleteSlot {
                            port_id: port_id.clone(),
                            slot: slot.clone(),
                        },
                    ),
                    window,
                    cx,
                );
            }
        }))
        .pad_focus()
        .into_any_element();
    let title = title_with_badge(row.name.clone(), None, row.progress.as_deref(), p);
    row_shell(
        format!("save-{section}-row-{index}"),
        title,
        row.detail.clone(),
        vec![restore, export, rename, delete],
        p,
    )
}

fn add_row(
    app: &LauncherApp,
    section: &'static str,
    index: usize,
    port_badge: Option<String>,
    row: &SaveSlotRow,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> AnyElement {
    let port_id = app
        .save_manager
        .as_ref()
        .map(|view| view.data.port_id.clone())
        .unwrap_or_default();
    let progress = if section == "premades" {
        None
    } else {
        row.progress.as_deref()
    };
    let title = title_with_badge(row.name.clone(), port_badge, progress, p);
    let add = small_button(
        format!("save-{section}-{index}-add"),
        "添加到我的存档",
        0,
        p,
    )
    .on_click(cx.listener({
        let port_id = port_id.clone();
        let row = row.clone();
        move |this, _, _, cx| {
            if section == "premades" {
                this.add_premade_slot(&port_id, &row.name, cx);
            } else {
                let other = row.other_port.clone();
                let slot = if row.archive.is_empty() {
                    row.name.clone()
                } else {
                    row.archive.clone()
                };
                this.add_other_slot(&port_id, &other, &slot, cx);
            }
        }
    }))
    .pad_focus()
    .into_any_element();
    row_shell(
        format!("save-{section}-row-{index}"),
        title,
        row.detail.clone(),
        vec![add],
        p,
    )
}

fn auto_row(
    app: &LauncherApp,
    section: &'static str,
    index: usize,
    row: &SaveSlotRow,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> AnyElement {
    let port_id = app
        .save_manager
        .as_ref()
        .map(|view| view.data.port_id.clone())
        .unwrap_or_default();
    let archive = if row.archive.is_empty() {
        row.name.clone()
    } else {
        row.archive.clone()
    };
    let slot = archive.clone();
    let restore = small_button(format!("save-{section}-{index}-restore"), "恢复", 0, p)
        .on_click(cx.listener({
            let port_id = port_id.clone();
            let slot = slot.clone();
            let created = row.created.clone();
            move |this, _, _, cx| {
                this.confirm_restore_save(&port_id, &slot, true, &created, cx);
            }
        }))
        .pad_focus()
        .into_any_element();
    let export = small_button(format!("save-{section}-{index}-export"), "导出…", 1, p)
        .on_click(cx.listener({
            let port_id = port_id.clone();
            let slot = slot.clone();
            move |this, _, _, cx| this.export_save_slot(&port_id, &slot, true, cx)
        }))
        .pad_focus()
        .into_any_element();
    let delete = small_button(format!("save-{section}-{index}-delete"), "删除", 2, p)
        .on_click(cx.listener({
            let port_id = port_id.clone();
            let slot = slot.clone();
            let name = row.name.clone();
            move |this, _, window, cx| {
                this.open_dialog(
                    super::actions::DialogState::confirm(
                        format!("要删除“{name}”吗？"),
                        "将从磁盘中删除此自动备份压缩包。",
                        "删除",
                        true,
                        super::actions::DialogAction::DeleteAuto {
                            port_id: port_id.clone(),
                            archive: slot.clone(),
                        },
                    ),
                    window,
                    cx,
                );
            }
        }))
        .pad_focus()
        .into_any_element();
    row_shell(
        format!("save-{section}-row-{index}"),
        title_with_badge(
            row.name.clone(),
            Some("自动备份".to_owned()),
            row.progress.as_deref(),
            p,
        ),
        row.detail.clone(),
        vec![restore, export, delete],
        p,
    )
}

fn sync_port_row(
    index: usize,
    row: &SaveSyncPortRow,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> AnyElement {
    let port_id = row.port_id.clone();
    let choose_label = if row.key.is_empty() {
        "选择存档…"
    } else {
        "更换存档…"
    };
    let choose = small_button(format!("save-sync-{index}-choose"), choose_label, 0, p)
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_sync_save_dialog(&port_id, window, cx);
        }))
        .pad_focus()
        .into_any_element();
    let mut title = div().flex().items_center().gap(px(8.0)).child(
        div()
            .truncate()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text))
            .child(row.port_name.clone()),
    );
    if row.missing {
        title = title.child(widgets::status_chip("已丢失", widgets::Tone::Warning, p));
    }
    row_shell(
        format!("save-sync-row-{index}"),
        title,
        format!("使用存档：{}", row.label),
        vec![choose],
        p,
    )
}

pub fn render(app: &LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(view) = &app.save_manager else {
        return div().size_full().into_any_element();
    };
    let data = &view.data;
    let port_id = data.port_id.clone();
    let save_dir = vl_services::saves_ops::save_dir(
        &app.snapshot.local_root,
        &app.snapshot.settings,
        &app.snapshot.catalog,
        &port_id,
    );
    let my_saves_dir = app.snapshot.local_root.join("saves").join(&port_id);
    let status_text = app
        .status_message
        .as_ref()
        .map(|message| message.text.clone())
        .unwrap_or_default();
    let status_color = app
        .status_message
        .as_ref()
        .map(|message| if message.ok { p.muted } else { p.danger })
        .unwrap_or(p.muted);

    let mut header = div()
        .flex()
        .flex_col()
        .bg(rgb(p.play_card))
        .border_b_1()
        .border_color(rgb(p.line))
        .px(px(24.0))
        .pt(px(16.0))
        .pb(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(super::port_screen::back_button("save-back", app, p, cx))
                .when(data.sync_enabled, |this| {
                    this.child(widgets::status_chip(
                        "存档同步已开启",
                        widgets::Tone::Success,
                        p,
                    ))
                }),
        )
        .child(
            div()
                .mt(px(12.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(widgets::eyebrow("存档管理", p)),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(data.port_name.clone()),
        );
    if let Some(story) = &data.best_progress {
        let value = story.value.clamp(0.0, 1.0) as f32;
        let mut best_meta = story.source.clone();
        if !story.title.is_empty() {
            if !best_meta.is_empty() {
                best_meta.push_str(" · ");
            }
            best_meta.push_str(&story.title);
        }
        header = header.child(
            div()
                .mt(px(12.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(widgets::eyebrow("最高剧情进度", p))
                                .when(!best_meta.is_empty(), |this| {
                                    this.child(
                                        div()
                                            .min_w(px(0.0))
                                            .truncate()
                                            .text_size(px(13.0))
                                            .text_color(rgb(p.muted))
                                            .child(best_meta),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(24.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.success))
                                .child(story.label.clone()),
                        ),
                )
                .child(
                    div()
                        .mt(px(4.0))
                        .w_full()
                        .h(px(8.0))
                        .rounded(px(99.0))
                        .bg(rgb(p.panel2))
                        .border_1()
                        .border_color(rgb(p.line))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(value))
                                .rounded(px(99.0))
                                .bg(rgb(p.success)),
                        ),
                ),
        );
    }
    header = header.child(
        div()
            .mt(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(widgets::eyebrow("存档文件夹", p))
                    .child(
                        div()
                            .mt(px(4.0))
                            .max_w(px(640.0))
                            .min_w(px(0.0))
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(rgb(p.panel2))
                            .border_1()
                            .border_color(rgb(p.line))
                            .font_family(super::fonts::mono())
                            .text_size(px(11.0))
                            .text_color(rgb(p.muted))
                            .truncate()
                            .child(data.folder_text.clone()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .when(data.has_chosen, |this| {
                        this.child(
                            widgets::ghost_button_sized(
                                "save-use-recipe",
                                "使用移植版自带的文件夹",
                                p,
                                11.0,
                                8.0,
                                3.0,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.use_recipe_save_folder(cx);
                            }))
                            .pad_focus(),
                        )
                    })
                    .child(
                        widgets::secondary_icon_button_sized(
                            "save-change",
                            "icons/folder.svg",
                            "更改文件夹",
                            p,
                            11.5,
                            10.0,
                            5.0,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.change_save_folder_dialog(window, cx);
                        }))
                        .pad_focus(),
                    ),
            ),
    );

    let actions = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(24.0))
        .py(px(12.0))
        .border_b_1()
        .border_color(rgb(p.line))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(app.primary_button_ext(
                    "save-current",
                    "备份当前存档",
                    Some("icons/save.svg"),
                    p,
                    13.0,
                    16.0,
                    7.0,
                    None,
                    super::actions::PrimaryAction::CaptureSave(port_id.clone()),
                    cx,
                ))
                .child(
                    widgets::secondary_icon_button_sized(
                        "save-import-zip",
                        "icons/package.svg",
                        "导入 ZIP",
                        p,
                        13.0,
                        12.0,
                        6.0,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.import_save_zip_dialog(window, cx);
                    }))
                    .pad_focus(),
                )
                .child(
                    widgets::secondary_icon_button_sized(
                        "save-import-folder",
                        "icons/folder.svg",
                        "导入文件夹",
                        p,
                        13.0,
                        12.0,
                        6.0,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.import_save_folder_dialog(window, cx);
                    }))
                    .pad_focus(),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    widgets::ghost_icon_button(
                        "save-my-folder",
                        "icons/folder.svg",
                        "我的存档文件夹",
                        p,
                    )
                    .on_click(cx.listener({
                        let dir = my_saves_dir.clone();
                        move |this, _, _, cx| {
                            let _ = std::fs::create_dir_all(&dir);
                            match vl_platform::open_path(&dir) {
                                Ok(()) => {
                                    this.set_status(format!("已打开 {}", dir.display()), true, cx)
                                }
                                Err(error) => {
                                    this.show_info("无法打开“我的存档”文件夹", error);
                                    cx.notify();
                                }
                            }
                        }
                    }))
                    .pad_focus(),
                )
                .child(
                    widgets::ghost_icon_button(
                        "save-open-folder",
                        "icons/folder.svg",
                        "打开存档文件夹",
                        p,
                    )
                    .on_click(cx.listener({
                        let dir = save_dir.clone();
                        move |this, _, _, cx| {
                            let _ = std::fs::create_dir_all(&dir);
                            match vl_platform::open_path(&dir) {
                                Ok(()) => {
                                    this.set_status(format!("已打开 {}", dir.display()), true, cx)
                                }
                                Err(error) => {
                                    this.show_info("无法打开存档文件夹", error);
                                    cx.notify();
                                }
                            }
                        }
                    }))
                    .pad_focus(),
                ),
        );

    let mut library = div()
        .flex()
        .flex_col()
        .pl(px(24.0))
        .pr(px(24.0))
        .pt(px(16.0))
        .pb(px(24.0));
    library = library.child(section_head(
        "save-head-slots",
        "我的存档",
        Some(if data.slots.len() == 1 {
            "已保存 1 份".to_owned()
        } else {
            format!("已保存 {} 份", data.slots.len())
        }),
        true,
        p,
    ));
    library = library.child(section_note(
        "这里是你为此移植版保留的存档副本。恢复一份存档即可在游戏中使用。",
        p,
    ));
    if data.slots.is_empty() {
        library = library.child(
            widgets::empty_state(
                "icons/save.svg",
                "进行可能影响存档的操作前，请先备份当前存档。",
                "",
                p,
            )
            .child(
                div().mt(px(16.0)).child(
                    widgets::secondary_icon_button(
                        "save-empty-keep",
                        "icons/save.svg",
                        "备份当前存档",
                        p,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.capture_save_dialog(window, cx);
                    }))
                    .pad_focus(),
                ),
            ),
        );
    } else {
        for (index, row) in data.slots.iter().enumerate() {
            library = library.child(slot_list_row(app, "slots", index, row, p, cx));
        }
    }

    library = library.child(section_head(
        "save-head-sync",
        "存档同步",
        Some(if data.sync_enabled {
            "已开启".to_owned()
        } else {
            "已关闭".to_owned()
        }),
        false,
        p,
    ));
    library = library.child(sync_card(data, p, cx));
    if data.sync_enabled {
        let sync_ports_count = data.sync_ports.len();
        let assigned_ports: Vec<String> = data
            .sync_ports
            .iter()
            .filter(|row| !row.key.is_empty() && !row.missing)
            .map(|row| row.port_id.clone())
            .collect();
        let sync_all = small_button("save-sync-all", "立即全部同步", 0, p)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sync_save_ports_action(assigned_ports.clone(), cx);
            }))
            .pad_focus();
        library = library.child(
            div()
                .mb(px(8.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .line_height(px(16.0))
                        .text_color(rgb(p.muted))
                        .child(format!(
                            "请为 {sync_ports_count} 个移植版{}选择存档。选定后会先备份该移植版的原存档，再用所选存档替换。",
                            if sync_ports_count == 1 { "" } else { "分别" }
                        )),
                )
                .child(sync_all),
        );
        if data.sync_choices.is_empty() {
            library = library.child(widgets::empty_note(
                "icons/save.svg",
                "存档库中还没有存档。请先备份某个移植版的当前存档，再在这里选择。",
                p,
            ));
        } else {
            for (index, row) in data.sync_ports.iter().enumerate() {
                library = library.child(sync_port_row(index, row, p, cx));
            }
        }
    }

    if !data.autos.is_empty() {
        library = library.child(section_head(
            "save-head-autos",
            "自动备份",
            Some(if data.autos.len() == 1 {
                "1 份备份".to_owned()
            } else {
                format!("{} 份备份", data.autos.len())
            }),
            false,
            p,
        ));
        for (index, row) in data.autos.iter().enumerate() {
            library = library.child(auto_row(app, "autos", index, row, p, cx));
        }
    }

    library = library.child(section_head(
        "save-head-premades",
        "预制存档",
        Some(if data.premades.len() == 1 {
            "1 份可用".to_owned()
        } else {
            format!("{} 份可用", data.premades.len())
        }),
        false,
        p,
    ));
    if data.premades.is_empty() {
        library = library.child(widgets::empty_note(
            "icons/star.svg",
            "此移植版未附带预制存档。",
            p,
        ));
    } else {
        for (index, row) in data.premades.iter().enumerate() {
            library = library.child(add_row(
                app,
                "premades",
                index,
                Some("可用".to_owned()),
                row,
                p,
                cx,
            ));
        }
    }

    if !data.others.is_empty() {
        library = library.child(section_head(
            "save-head-others",
            "其他移植版的存档",
            Some(if data.others.len() == 1 {
                "1 份可复制".to_owned()
            } else {
                format!("{} 份可复制", data.others.len())
            }),
            false,
            p,
        ));
        for (index, (other_name, row)) in data.others.iter().enumerate() {
            library = library.child(add_row(
                app,
                "others",
                index,
                Some(other_name.clone()),
                row,
                p,
                cx,
            ));
        }
    }

    let footer = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(24.0))
        .py(px(8.0))
        .border_t_1()
        .border_color(rgb(p.line))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(11.0))
                .text_color(rgb(status_color))
                .truncate()
                .child(status_text),
        )
        .child(
            widgets::secondary_button_sized("save-close", "完成", p, 13.0, 20.0, 7.0)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave_port_screen(cx);
                }))
                .pad_focus(),
        );

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(p.window))
        .text_color(rgb(p.text))
        .font_family(super::fonts::ui())
        .line_height(gpui::relative(1.333))
        .text_size(px(13.0))
        .child(
            div()
                .id("save-manager-scroll")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                // All of it scrolls, so a low screen still shows the saves.
                .child(widgets::rise(header, "saves-in-head", 0))
                .child(widgets::rise(actions, "saves-in-actions", 2))
                .child(widgets::rise(library, "saves-in-library", 4)),
        )
        .child(footer)
        .into_any_element()
}
