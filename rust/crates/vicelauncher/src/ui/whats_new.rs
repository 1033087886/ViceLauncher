//! What's New modal: release notes after a port update, rendered from markdown.

use std::ops::Range;

use crate::ui::language::{ParentElement, as_is};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontStyle, FontWeight, HighlightStyle, InteractiveText, SharedString,
    StyledText, UnderlineStyle, div, px, rgb, rgba,
};

use super::actions::PrimaryAction;
use super::app::LauncherApp;
use super::pad::PadFocusExt;
use super::palette::Palette;
use super::widgets;
use vl_services::install::InstallRelease;

#[derive(Debug, Clone, Default)]
pub struct WhatsNewView {
    pub port: String,
    pub release: InstallRelease,
}

impl LauncherApp {
    pub fn close_whats_new(&mut self, cx: &mut Context<Self>) {
        self.whats_new.pop_front();
        cx.notify();
    }
}

/// One formatted line: plain text plus accent colour for links, mono for code, bold/italics.
fn styled_inline(
    id: SharedString,
    text: &str,
    size: f32,
    weight: FontWeight,
    color: u32,
    p: &Palette,
) -> AnyElement {
    let runs = vl_services::markdown::inline_runs(text);
    let mut plain = String::new();
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let mut mono: Vec<(Range<usize>, gpui::SharedString)> = Vec::new();
    let mut links: Vec<(Range<usize>, String)> = Vec::new();

    for run in runs {
        let start = plain.len();
        plain.push_str(&run.text);
        let end = plain.len();
        match run.kind {
            vl_services::markdown::InlineKind::Text => {}
            vl_services::markdown::InlineKind::Bold => highlights.push((
                start..end,
                HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            )),
            vl_services::markdown::InlineKind::Italic => highlights.push((
                start..end,
                HighlightStyle {
                    font_style: Some(FontStyle::Italic),
                    ..Default::default()
                },
            )),
            vl_services::markdown::InlineKind::Code => {
                highlights.push((
                    start..end,
                    HighlightStyle {
                        color: Some(rgb(p.text).into()),
                        background_color: Some(rgb(p.panel2).into()),
                        ..Default::default()
                    },
                ));
                mono.push((start..end, gpui::SharedString::from(super::fonts::mono())));
            }
            vl_services::markdown::InlineKind::Link(url) => {
                links.push((start..end, url));
                highlights.push((
                    start..end,
                    HighlightStyle {
                        color: Some(rgb(p.accent).into()),
                        underline: Some(UnderlineStyle {
                            thickness: px(1.0),
                            color: Some(rgb(p.accent).into()),
                            wavy: false,
                        }),
                        ..Default::default()
                    },
                ));
            }
        }
    }

    let mut styled = StyledText::new(plain);
    if !highlights.is_empty() {
        styled = styled.with_highlights(highlights);
    }
    if !mono.is_empty() {
        styled = styled.with_font_family_overrides(mono);
    }
    let root = div()
        .text_size(px(super::widgets::type_size(size)))
        .font_weight(weight)
        .text_color(rgb(color))
        .line_height(gpui::relative(1.55));
    if links.is_empty() {
        return root.child(styled).into_any_element();
    }
    let ranges: Vec<Range<usize>> = links.iter().map(|(range, _)| range.clone()).collect();
    let urls: Vec<String> = links.into_iter().map(|(_, url)| url).collect();
    root.child(
        InteractiveText::new(id, styled).on_click(ranges, move |index, _, _| {
            if let Some(url) = urls.get(index) {
                let _ = vl_platform::open_url(url);
            }
        }),
    )
    .into_any_element()
}

pub(super) fn markdown_body(notes: &str, p: &Palette) -> Div {
    let blocks = vl_services::markdown::parse(notes);
    let mut body = div().w_full().flex().flex_col();
    for (index, block) in blocks.iter().enumerate() {
        let first = index == 0;
        let el =
            match block.kind {
                vl_services::markdown::BlockKind::Rule => {
                    div().w_full().h(px(1.0)).bg(rgb(p.line)).my(px(12.0))
                }
                vl_services::markdown::BlockKind::Heading1 => div()
                    .when(!first, |el| el.mt(px(24.0)))
                    .mb(px(8.0))
                    .child(styled_inline(
                        SharedString::from(format!("wn-{index}-h1")),
                        &block.text,
                        20.0,
                        FontWeight::SEMIBOLD,
                        p.text,
                        p,
                    )),
                vl_services::markdown::BlockKind::Heading2 => div()
                    .when(!first, |el| el.mt(px(24.0)))
                    .mb(px(4.0))
                    .child(styled_inline(
                        SharedString::from(format!("wn-{index}-h2")),
                        &block.text,
                        15.0,
                        FontWeight::SEMIBOLD,
                        p.text,
                        p,
                    )),
                vl_services::markdown::BlockKind::Heading3 => div()
                    .when(!first, |el| el.mt(px(16.0)))
                    .mb(px(4.0))
                    .child(styled_inline(
                        SharedString::from(format!("wn-{index}-h3")),
                        &block.text,
                        13.0,
                        FontWeight::SEMIBOLD,
                        p.text,
                        p,
                    )),
                vl_services::markdown::BlockKind::Code => div()
                    .mb(px(12.0))
                    .w_full()
                    .rounded(px(6.0))
                    .bg(rgb(p.panel))
                    .border_1()
                    .border_color(rgb(p.line))
                    .p(px(12.0))
                    .font_family(super::fonts::mono())
                    .text_size(px(11.0))
                    .line_height(px(17.0))
                    .text_color(rgb(p.text))
                    .whitespace_normal()
                    .child(as_is(block.text.clone())),
                vl_services::markdown::BlockKind::Quote => div()
                    .mb(px(8.0))
                    .flex()
                    .child(
                        div()
                            .flex_none()
                            .w(px(2.0))
                            .rounded(px(1.0))
                            .bg(rgb(widgets::chart_ink(p))),
                    )
                    .child(div().min_w(px(0.0)).flex_1().pl(px(12.0)).italic().child(
                        styled_inline(
                            SharedString::from(format!("wn-{index}-quote")),
                            &block.text,
                            12.5,
                            FontWeight::NORMAL,
                            p.muted,
                            p,
                        ),
                    )),
                vl_services::markdown::BlockKind::Bullet => div()
                    .mb(px(4.0))
                    .flex()
                    .items_start()
                    .child(
                        div()
                            .flex_none()
                            .w(px(20.0))
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child("•"),
                    )
                    .child(div().min_w(px(0.0)).flex_1().child(styled_inline(
                        SharedString::from(format!("wn-{index}-bullet")),
                        &block.text,
                        12.5,
                        FontWeight::NORMAL,
                        p.text,
                        p,
                    ))),
                vl_services::markdown::BlockKind::Numbered => div()
                    .mb(px(4.0))
                    .flex()
                    .items_start()
                    .child(
                        div()
                            .flex_none()
                            .w(px(22.0))
                            .font_family(super::fonts::mono())
                            .text_size(px(11.0))
                            .line_height(gpui::relative(1.7))
                            .text_color(rgb(p.muted))
                            .child(format!("{}.", block.number)),
                    )
                    .child(div().min_w(px(0.0)).flex_1().child(styled_inline(
                        SharedString::from(format!("wn-{index}-num")),
                        &block.text,
                        12.5,
                        FontWeight::NORMAL,
                        p.text,
                        p,
                    ))),
                vl_services::markdown::BlockKind::Table => {
                    let rows: Vec<Vec<&str>> = block
                        .text
                        .lines()
                        .map(|line| line.split('\t').collect())
                        .collect();
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
                    let mut table = div()
                        .mb(px(12.0))
                        .w_full()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(rgb(p.line))
                        .overflow_hidden()
                        .flex()
                        .flex_col();
                    for (row_index, row) in rows.iter().enumerate() {
                        let header = row_index == 0;
                        let last_row = row_index + 1 == rows.len();
                        let mut row_el = div()
                            .w_full()
                            .flex()
                            .when(header, |el| el.bg(rgb(p.panel)))
                            .when(!last_row, |el| el.border_b_1().border_color(rgb(p.line)));
                        for column in 0..columns {
                            let value = row.get(column).copied().unwrap_or("");
                            row_el = row_el.child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .px(px(12.0))
                                    .py(px(4.0))
                                    .child(styled_inline(
                                        SharedString::from(format!(
                                            "wn-{index}-t-{row_index}-{column}"
                                        )),
                                        value,
                                        if header { 10.5 } else { 11.5 },
                                        if header {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        },
                                        if header { p.muted } else { p.text },
                                        p,
                                    )),
                            );
                        }
                        table = table.child(row_el);
                    }
                    table
                }
                _ => div().mb(px(8.0)).child(styled_inline(
                    SharedString::from(format!("wn-{index}-p")),
                    &block.text,
                    12.5,
                    FontWeight::NORMAL,
                    p.text,
                    p,
                )),
            };
        body = body.child(el);
    }
    body
}

fn labels(port_name: &str, tag: &str) -> (String, String, String) {
    let tag = tag.trim();
    let title = format!("What's new in {port_name}");
    let subtitle = if tag.is_empty() {
        "Here is what changed.".to_owned()
    } else {
        format!("Updated to {tag}")
    };
    let foot = if tag.is_empty() {
        "Updated".to_owned()
    } else {
        format!("Updated • {tag}")
    };
    (title, subtitle, foot)
}

pub fn render(app: &mut LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(view) = app.whats_new.front().cloned() else {
        return div().into_any_element();
    };
    let port_name = app
        .ports
        .find(&view.port)
        .map(|row| row.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| view.port.clone());
    let (title, subtitle, foot) = labels(&port_name, &view.release.tag);
    let notes = if view.release.notes.trim().is_empty() {
        "No release notes were published."
    } else {
        view.release.notes.as_str()
    };
    let release_url = view.release.url.trim().to_owned();

    let header = div()
        .flex_none()
        .px(px(24.0))
        .pt(px(24.0))
        .pb(px(12.0))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(18.0))
                        .h(px(2.0))
                        .rounded(px(1.0))
                        .bg(rgb(widgets::chart_ink(p))),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child("PORT UPDATED"),
                ),
        )
        .child(
            div()
                .mt(px(8.0))
                .text_size(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(title),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(13.0))
                .text_color(rgb(p.muted))
                .child(subtitle),
        );

    let notes_scroll = div()
        .id("whats-new-scroll")
        // As high as the notes, up to a limit.
        .flex_initial()
        .max_h(px(540.0))
        .min_h(px(0.0))
        .overflow_y_scroll()
        .px(px(24.0))
        .pt(px(8.0))
        .pb(px(16.0))
        .child(
            widgets::panel_card(p, 16.0)
                .w_full()
                .px(px(24.0))
                .py(px(16.0))
                .child(markdown_body(notes, p)),
        );

    let mut actions = div().flex().items_center().gap(px(8.0));
    if !release_url.is_empty() {
        let url = release_url.clone();
        actions = actions.child(
            widgets::ghost_button_sized("whats-new-release", "Release page", p, 12.5, 12.0, 6.0)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Err(error) = vl_platform::open_url(&url) {
                        this.show_info("Could not open the release page", error);
                    }
                    cx.notify();
                }))
                .pad_focus(),
        );
    }
    actions = actions.child(app.primary_button_ext(
        "whats-new-done",
        "Got it",
        None,
        p,
        13.0,
        22.0,
        8.0,
        Some(110.0),
        PrimaryAction::CloseWhatsNew,
        cx,
    ));

    let footer = div()
        .flex_none()
        .border_t_1()
        .border_color(rgb(p.line))
        .px(px(24.0))
        .py(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(11.0))
                .text_color(rgb(p.muted))
                .child(foot),
        )
        .child(actions);

    let card = div()
        .relative()
        .w(px(780.0))
        .max_w(gpui::relative(0.94))
        .max_h(gpui::relative(0.92))
        .flex()
        .flex_col()
        .rounded(px(16.0))
        .bg(rgb(p.window))
        .map(|card| widgets::floating(card, p))
        .overflow_hidden()
        .child(header)
        .child(notes_scroll)
        .child(footer);

    div()
        .id("whats-new-backdrop")
        .occlude()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x00000080))
        .child(card)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whats_new_labels_follow_the_release_tag() {
        assert_eq!(
            labels("Larp", " v1.4.0 "),
            (
                "What's new in Larp".to_owned(),
                "Updated to v1.4.0".to_owned(),
                "Updated • v1.4.0".to_owned()
            )
        );
        assert_eq!(
            labels("Larp", ""),
            (
                "What's new in Larp".to_owned(),
                "Here is what changed.".to_owned(),
                "Updated".to_owned()
            )
        );
    }
}
