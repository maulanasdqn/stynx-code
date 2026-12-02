use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use stynx_agent::{KeySource, ProviderStatus};
use stynx_providers::catalog::{KeyPolicy, ProviderKind};

use super::ProviderDialog;
use super::monogram::render_monogram;
use crate::ui::theme::{self, Palette};

const LIST_WIDTH: f32 = 280.;
const ROW_TILE_SIZE: f32 = 30.;
const STATUS_DOT_SIZE: f32 = 7.;

struct Group<'a> {
    title: &'static str,
    rows: Vec<&'a ProviderStatus>,
}

impl ProviderDialog {
    pub(super) fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let query = self.search.read(cx).value().trim().to_lowercase();
        let groups: Vec<AnyElement> =
            build_groups(&self.statuses, &query).into_iter().map(|group| self.render_group(group, cx)).collect();
        v_flex()
            .w(px(LIST_WIDTH))
            .flex_shrink_0()
            .h_full()
            .bg(palette.sidebar_bg)
            .border_r_1()
            .border_color(palette.separator)
            .child(div().p_3().child(
                Input::new(&self.search)
                    .small()
                    .cleanable(true)
                    .prefix(Icon::new(IconName::Search).small().text_color(palette.tertiary)),
            ))
            .child(
                v_flex()
                    .id("provider-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_2()
                    .pb_3()
                    .gap_3()
                    .children(groups),
            )
            .child(self.render_summary(palette))
    }

    fn render_summary(&self, palette: Palette) -> impl IntoElement {
        let connected = self.statuses.iter().filter(|status| status.is_connected).count();
        let summary = format!("{connected} of {} connected", self.statuses.len());
        div()
            .px_4()
            .py_2()
            .border_t_1()
            .border_color(palette.separator)
            .text_xs()
            .text_color(palette.secondary)
            .child(summary)
    }

    fn render_group(&self, group: Group<'_>, cx: &mut Context<Self>) -> AnyElement {
        let palette = *theme::get_palette(cx);
        let rows: Vec<AnyElement> = group.rows.into_iter().map(|status| self.render_row(status, cx)).collect();
        v_flex()
            .gap_0p5()
            .child(
                div()
                    .px_2()
                    .pb_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.tertiary)
                    .child(group.title.to_uppercase()),
            )
            .children(rows)
            .into_any_element()
    }

    fn render_row(&self, status: &ProviderStatus, cx: &mut Context<Self>) -> AnyElement {
        let palette = *theme::get_palette(cx);
        let id = status.spec.id;
        let is_main = self.find_main_label(cx).is_some_and(|main| main.eq_ignore_ascii_case(id));
        let is_selected = self.selected == Some(id);
        h_flex()
            .id(SharedString::from(format!("provider-row-{id}")))
            .gap_2p5()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .cursor_pointer()
            .when(is_selected, |row| row.bg(palette.accent_soft))
            .when(!is_selected, |row| row.hover(move |style| style.bg(palette.hover)))
            .on_click(cx.listener(move |this, _, _, cx| this.select(id, cx)))
            .child(render_monogram(id, ROW_TILE_SIZE))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).truncate().child(status.spec.label))
                    .child(div().text_xs().text_color(palette.secondary).truncate().child(format_row_subtitle(status))),
            )
            .child(render_indicator(status.is_connected, is_main, palette))
            .into_any_element()
    }
}

fn render_indicator(is_connected: bool, is_main: bool, palette: Palette) -> AnyElement {
    if is_main {
        return Tag::primary().small().rounded_full().child("Main").into_any_element();
    }
    div()
        .size(px(STATUS_DOT_SIZE))
        .flex_shrink_0()
        .rounded_full()
        .when(is_connected, |dot| dot.bg(palette.green))
        .when(!is_connected, |dot| dot.border_1().border_color(palette.tertiary))
        .into_any_element()
}

fn format_row_subtitle(status: &ProviderStatus) -> String {
    if status.is_connected {
        return match status.key_source {
            KeySource::ClaudeLogin => "Claude login".to_string(),
            _ => status.endpoint.model.clone(),
        };
    }
    if status.spec.needs_base_url() && status.endpoint.base_url.is_empty() {
        return "Needs a base URL".to_string();
    }
    match status.spec.key_policy {
        KeyPolicy::Required => "Needs an API key".to_string(),
        KeyPolicy::Optional | KeyPolicy::Unused => "Off".to_string(),
    }
}

fn build_groups<'a>(statuses: &'a [ProviderStatus], query: &str) -> Vec<Group<'a>> {
    let matches = |status: &&ProviderStatus| {
        query.is_empty()
            || status.spec.label.to_lowercase().contains(query)
            || status.spec.id.contains(query)
            || status.endpoint.model.to_lowercase().contains(query)
    };
    let visible: Vec<&ProviderStatus> = statuses.iter().filter(matches).collect();
    let pick = |kind: ProviderKind| -> Vec<&'a ProviderStatus> {
        visible.iter().copied().filter(|status| !status.is_connected && status.spec.kind == kind).collect()
    };
    let groups = [
        Group { title: "Connected", rows: visible.iter().copied().filter(|status| status.is_connected).collect() },
        Group { title: "Model labs", rows: pick(ProviderKind::Lab) },
        Group { title: "Inference hosts", rows: pick(ProviderKind::Host) },
        Group { title: "Local and custom", rows: pick(ProviderKind::Local) },
    ];
    groups.into_iter().filter(|group| !group.rows.is_empty()).collect()
}
