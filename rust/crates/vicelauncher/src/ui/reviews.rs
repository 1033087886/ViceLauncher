//! What players say about a port on the Vice Board: the box with typical figures for this PC's
//! card on the port's page, and the window with every review.
use super::pad::PadFocusExt;

use crate::ui::language::ParentElement;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px, rgb, rgba};
use vl_core::count_text;
use vl_services::community::Review;

use super::app::LauncherApp;
use super::palette::Palette;
use super::review::{ISSUES, STAGES, VERDICTS};
use super::widgets;

/// Reviews drawn at once; a button brings the next ones.
const PAGE: usize = 30;

#[derive(Debug, Clone, Default)]
pub struct ReviewsView {
    port_id: String,
    port_name: String,
    /// Only those from the same card as this PC's.
    mine: bool,
    shown: usize,
}

impl LauncherApp {
    pub fn open_reviews(&mut self, port_id: &str, port_name: &str, cx: &mut Context<Self>) {
        self.reviews_view = Some(ReviewsView {
            port_id: port_id.to_owned(),
            port_name: port_name.to_owned(),
            mine: false,
            shown: PAGE,
        });
        self.dialog_needs_focus = true;
        self.search_target = None;
        self.launch_menu = None;
        cx.notify();
    }

    pub fn close_reviews(&mut self, cx: &mut Context<Self>) {
        self.reviews_view = None;
        cx.notify();
    }
}

fn label_of(list: &[(&'static str, &'static str)], id: &str) -> String {
    list.iter()
        .find(|(known, _)| *known == id)
        .map_or_else(|| id.to_owned(), |(_, label)| (*label).to_owned())
}

fn verdict_name(verdict: i64) -> &'static str {
    VERDICTS
        .iter()
        .find(|(score, _)| *score == verdict)
        .map_or("Not rated", |(_, label)| label)
}

fn figure(value: String, label: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .min_w(px(96.0))
        .child(
            div()
                .font_family(super::fonts::mono())
                .text_size(px(18.0))
                .text_color(rgb(p.text))
                .child(value),
        )
        .child(
            div()
                .mt(px(2.0))
                .text_size(px(11.0))
                .text_color(rgb(p.muted))
                .child(label.into()),
        )
}

/// "Users with your hardware typically get", with the button to all reviews of the port. Without
/// enough frame rates to go by, only the button is left, and nothing at all without reviews.
pub fn hardware_box(
    app: &LauncherApp,
    port_id: &str,
    port_name: &str,
    p: &Palette,
    cx: &mut Context<LauncherApp>,
) -> Option<Div> {
    let community = &app.play.community;
    let gpu = app.ports.rig.gpu_name.trim();
    let count = community.reviews_of(port_id).len();
    let typical = community.typical(port_id, gpu).and_then(|typical| {
        let fps = typical
            .fps
            .filter(|fps| fps.count >= vl_services::community::ENOUGH)?;
        Some((typical, fps))
    });
    if typical.is_none() && count == 0 {
        return None;
    }
    let mut card = widgets::panel_card(p, 12.0)
        .w_full()
        .mb(px(12.0))
        .p(px(16.0))
        .bg(rgb(p.play_card));
    let (id, name) = (port_id.to_owned(), port_name.to_owned());
    card = card.child(
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text))
                    .child(if typical.is_some() {
                        "Users with your hardware typically get:"
                    } else {
                        "What other players say"
                    }),
            )
            .when(count > 0, |row| {
                row.child(
                    widgets::secondary_icon_button(
                        "port-reviews",
                        "icons/star.svg",
                        match count {
                            1 => "Read the review".to_owned(),
                            count => format!("Read all {count} reviews"),
                        },
                        p,
                    )
                    .flex_none()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_reviews(&id, &name, cx);
                    }))
                    .pad_focus(),
                )
            }),
    );
    let note = |text: String| {
        div()
            .mt(px(8.0))
            .text_size(px(11.0))
            .line_height(px(16.0))
            .text_color(rgb(p.muted))
            .child(text)
    };
    let Some((typical, fps)) = typical else {
        return Some(card);
    };
    let mut figures = div().mt(px(12.0)).flex().flex_wrap().gap(px(20.0));
    figures = figures.child(figure(
        format!("{:.0} fps", fps.middle),
        format!("Typical, {}", count_text(fps.count, "report")),
        p,
    ));
    if fps.high - fps.low >= 1.0 {
        figures = figures.child(figure(
            format!("{:.0} to {:.0}", fps.low, fps.high),
            "Usual range",
            p,
        ));
    }
    if let Some(low) = typical.low1 {
        figures = figures.child(figure(format!("{low:.0} fps"), "1% low", p));
    }
    if let Some(verdict) = typical.verdict {
        figures = figures.child(figure(format!("{verdict:.1} / 5"), "Rating", p));
    }
    card = card.child(figures);
    if !typical.issues.is_empty() {
        let common = typical
            .issues
            .iter()
            .take(3)
            .map(|(id, held)| format!("{} ({held} of {})", label_of(&ISSUES, id), typical.reviews))
            .collect::<Vec<_>>()
            .join(", ");
        card = card.child(note(format!("Most reported: {common}")));
    }
    let mut from = Vec::new();
    if typical.reviews > 0 {
        from.push(count_text(typical.reviews, "review"));
    }
    if typical.runs > 0 {
        from.push(count_text(typical.runs, "measured session"));
    }
    Some(card.child(note(format!(
        "From {} on the Vice Board with {}. Settings and resolution differ between players.",
        from.join(" and "),
        if typical.similar {
            format!("your {gpu} or a card close to it")
        } else {
            format!("your {gpu}")
        }
    ))))
}

fn review_row(review: &Review, first: bool, p: &Palette) -> Div {
    let mut facts = Vec::new();
    if let Some(fps) = review.fps {
        facts.push(format!("{fps:.0} fps"));
    }
    if !review.resolution.is_empty() {
        facts.push(review.resolution.clone());
    }
    if !review.reached.is_empty() {
        facts.push(format!("Reached: {}", label_of(&STAGES, &review.reached)));
    }
    let issues: Vec<String> = review
        .issues
        .iter()
        .map(|issue| label_of(&ISSUES, issue))
        .collect();
    let system = if review.os == "linux" {
        "Linux"
    } else {
        "Windows"
    };
    let small = |text: String| {
        div()
            .mt(px(4.0))
            .text_size(px(11.0))
            .line_height(px(16.0))
            .text_color(rgb(p.muted))
            .child(text)
    };
    div()
        .py(px(12.0))
        .when(!first, |row| row.border_t_1().border_color(rgb(p.line)))
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .text_size(px(13.0))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(format!(
                            "{}  {} / 5",
                            verdict_name(review.verdict),
                            review.verdict
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_color(rgb(p.text))
                        .child(facts.join("  \u{b7}  ")),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.0))
                        .text_color(rgb(p.muted))
                        .child(vl_services::ports::ago_text(
                            &vl_services::store::iso_seconds(review.at),
                        )),
                ),
        )
        .when(!issues.is_empty(), |row| {
            row.child(small(format!("Problems: {}", issues.join(", "))))
        })
        .child(small(format!(
            "{}  \u{b7}  {}  \u{b7}  {} GB RAM  \u{b7}  {system}",
            review.gpu, review.cpu, review.ram_gb
        )))
}

pub fn render(app: &mut LauncherApp, p: &Palette, cx: &mut Context<LauncherApp>) -> AnyElement {
    let Some(view) = app.reviews_view.clone() else {
        return div().into_any_element();
    };
    let community = app.play.community.clone();
    let gpu = app.ports.rig.gpu_name.trim();
    let all = community.reviews_of(&view.port_id);
    let mine: Vec<&Review> = all
        .iter()
        .copied()
        .filter(|review| vl_services::community::same_card(gpu, &review.gpu))
        .collect();
    let (total, own) = (all.len(), mine.len());
    let list = if view.mine { mine } else { all };
    let left = list.len().saturating_sub(view.shown);

    let mut filters = div().flex().gap(px(8.0));
    for (at, (label, only_mine)) in [
        (format!("All ({total})"), false),
        (format!("Your card ({own})"), true),
    ]
    .into_iter()
    .enumerate()
    {
        filters = filters.child(
            widgets::action_button(
                SharedString::from(format!("reviews-filter-{at}")),
                None,
                label,
                view.mine == only_mine,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(view) = this.reviews_view.as_mut() {
                    view.mine = only_mine;
                    view.shown = PAGE;
                }
                cx.notify();
            }))
            .pad_focus(),
        );
    }
    let mut rows = div().flex().flex_col();
    if list.is_empty() {
        rows = rows.child(widgets::empty_note(
            "icons/star.svg",
            "Nobody with your card has reviewed this port yet.",
            p,
        ));
    }
    for (at, review) in list.iter().take(view.shown).enumerate() {
        rows = rows.child(review_row(review, at == 0, p));
    }
    if left > 0 {
        rows = rows.child(
            div().pt(px(12.0)).flex().justify_center().child(
                widgets::action_button(
                    "reviews-more",
                    None,
                    format!("Show {} more", left.min(PAGE)),
                    false,
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(view) = this.reviews_view.as_mut() {
                        view.shown += PAGE;
                    }
                    cx.notify();
                }))
                .pad_focus(),
            ),
        );
    }

    div()
        .id("reviews-backdrop")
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
                .w(px(720.0))
                .max_w(gpui::relative(0.94))
                .max_h(gpui::relative(0.94))
                .rounded(px(16.0))
                .bg(rgb(p.window))
                .map(|card| widgets::floating(card, p))
                .p(px(24.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .truncate()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text))
                                .child(format!("Reviews of {}", view.port_name)),
                        )
                        .child(
                            widgets::action_button("reviews-close", None, "Close", false, p)
                                .on_click(cx.listener(|this, _, _, cx| this.close_reviews(cx)))
                                .pad_focus(),
                        ),
                )
                .child(filters.flex_none().mt(px(12.0)).mb(px(8.0)))
                .child(
                    div()
                        .id(SharedString::from(format!("reviews-list-{}", view.mine)))
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .child(rows),
                ),
        )
        .into_any_element()
}
