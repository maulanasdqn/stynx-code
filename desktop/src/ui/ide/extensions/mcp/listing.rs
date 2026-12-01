use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::McpTab;
use crate::domain::ide_mcp::McpListing;
use crate::ui::theme::Palette;

fn format_kind(kind: &str) -> &str {
    match kind {
        "npm" => "npm",
        "pypi" => "PyPI",
        "oci" => "Docker",
        "remote" => "Remote",
        other => other,
    }
}

impl McpTab {
    pub(super) fn render_listing(&self, listing: &McpListing, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let id = listing.id.clone();
        v_flex()
            .id(SharedString::from(format!("mcp-listing-{id}")))
            .gap_0p5()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(render_title(listing, palette))
            .when(!listing.description.is_empty(), |card| {
                card.child(div().line_clamp(2).text_xs().text_color(palette.secondary).child(listing.description.clone()))
            })
            .child(
                div()
                    .truncate()
                    .text_xs()
                    .text_color(palette.tertiary)
                    .child(if listing.version.is_empty() { id.clone() } else { format!("{id} · v{}", listing.version) }),
            )
            .child(
                h_flex()
                    .pt_1()
                    .gap_1()
                    .children(build_link_buttons(listing))
                    .child(div().flex_1())
                    .child(self.render_install_button(listing, cx)),
            )
            .into_any_element()
    }

    fn render_install_button(&self, listing: &McpListing, cx: &Context<Self>) -> Button {
        let id = &listing.id;
        match &listing.plan {
            Some(_) => {
                let listing = listing.clone();
                Button::new(SharedString::from(format!("mcp-install-{id}")))
                    .xsmall()
                    .primary()
                    .label("Install")
                    .disabled(self.workspace.is_none())
                    .on_click(cx.listener(move |tab, _, window, cx| tab.open_install(&listing, window, cx)))
            }
            None => Button::new(SharedString::from(format!("mcp-manual-{id}")))
                .xsmall()
                .label("Manual setup")
                .tooltip("The registry has no install recipe for this server — see its repository.")
                .disabled(true),
        }
    }
}

fn build_link_buttons(listing: &McpListing) -> Vec<Button> {
    let id = &listing.id;
    let links = [
        listing.repository.clone().map(|url| {
            let icon = if url.contains("github.com") { IconName::Github } else { IconName::ExternalLink };
            (url, icon, "Open repository", "repo")
        }),
        listing.website.clone().map(|url| (url, IconName::Globe, "Open website", "web")),
    ];
    links
        .into_iter()
        .flatten()
        .map(|(url, icon, tooltip, kind)| {
            Button::new(SharedString::from(format!("mcp-{kind}-{id}")))
                .ghost()
                .xsmall()
                .icon(icon)
                .tooltip(tooltip)
                .on_click(move |_, _, cx| cx.open_url(&url))
        })
        .collect()
}

fn render_title(listing: &McpListing, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_1p5()
        .child(div().min_w_0().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).child(listing.title.clone()))
        .when_some(listing.plan.as_ref(), |row, plan| row.child(render_badge(format_kind(&plan.kind).to_string(), palette)))
}

pub(super) fn render_badge(text: String, palette: Palette) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px_1p5()
        .rounded_full()
        .bg(palette.accent_soft)
        .text_color(palette.accent)
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .child(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kinds_have_display_names() {
        assert_eq!(format_kind("pypi"), "PyPI");
        assert_eq!(format_kind("oci"), "Docker");
        assert_eq!(format_kind("cargo"), "cargo");
    }
}
