use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::ServersTab;
use super::status::{Status, is_filter_match, compute_status};
use crate::domain::ide_lsp::ServerListing;
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};

impl ServersTab {
    fn render_server(&self, server: &ServerListing, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let id = server.id.clone();
        let busy = self.busy.contains(&id);
        let mono = cx.theme().mono_font_family.clone();
        let log = self.find_log(server, busy);

        let action = if busy {
            Some(Spinner::new().xsmall().color(palette.secondary).into_any_element())
        } else if server.managed {
            Some(Self::render_remove_button(id.clone(), cx))
        } else if server.location.is_none() && server.installable {
            Some(Self::render_install_button(id.clone(), cx))
        } else {
            None
        };

        let detail = render_detail(server, mono.clone(), palette);

        v_flex()
            .id(SharedString::from(format!("lsp-{id}")))
            .gap_0p5()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(
                h_flex()
                    .gap_2()
                    .child(render_status_dot(server.location.is_some(), palette))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(server.name.clone()))
                    .child(render_extensions(server, mono.clone(), palette))
                    .children(action),
            )
            .child(div().pl(px(15.)).min_w_0().text_xs().text_color(palette.secondary).child(detail))
            .when_some(self.errors.get(&id), |card, error| {
                card.child(div().pl(px(15.)).text_xs().text_color(palette.red).child(error.clone()))
            })
            .when_some(log, |card, log| card.child(render_log(log, mono, palette)))
            .into_any_element()
    }

    fn find_log(&self, server: &ServerListing, is_busy: bool) -> Option<String> {
        self.logs
            .get(&server.id)
            .filter(|lines| is_busy || (!lines.is_empty() && server.location.is_none()))
            .map(|lines| if lines.is_empty() { "Starting npm…".to_string() } else { lines.join("\n") })
    }

    fn render_remove_button(id: String, cx: &Context<Self>) -> AnyElement {
        Button::new(SharedString::from(format!("lsp-remove-{id}")))
            .xsmall()
            .label("Remove")
            .on_click(cx.listener(move |tab, _, _, cx| tab.run(id.clone(), true, cx)))
            .into_any_element()
    }

    fn render_install_button(id: String, cx: &Context<Self>) -> AnyElement {
        Button::new(SharedString::from(format!("lsp-install-{id}")))
            .xsmall()
            .primary()
            .label("Install")
            .on_click(cx.listener(move |tab, _, _, cx| tab.run(id.clone(), false, cx)))
            .into_any_element()
    }
}

fn render_status_dot(is_found: bool, palette: Palette) -> impl IntoElement {
    div()
        .size(px(7.))
        .flex_shrink_0()
        .rounded_full()
        .bg(if is_found { palette.green } else { palette.tertiary })
}

fn render_extensions(server: &ServerListing, mono: SharedString, palette: Palette) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_xs()
        .font_family(mono)
        .text_color(palette.tertiary)
        .child(format!(".{}", server.extensions.join(" .")))
}

fn render_detail(server: &ServerListing, mono: SharedString, palette: Palette) -> AnyElement {
    let id = &server.id;
    match compute_status(server) {
        Status::Managed => div().child("Installed by Stynx").into_any_element(),
        Status::Found(path) => div()
            .id(SharedString::from(format!("lsp-path-{id}")))
            .truncate()
            .with_tooltip(path.to_string())
            .child(path.to_string())
            .into_any_element(),
        Status::Installable => div().child("Not installed — installs into ~/.stynx/lsp with npm").into_any_element(),
        Status::Manual(hint) => v_flex()
            .child("Not found. Install with:")
            .child(div().font_family(mono).text_color(palette.label).child(hint.to_string()))
            .into_any_element(),
    }
}

fn render_log(log: String, mono: SharedString, palette: Palette) -> impl IntoElement {
    div()
        .ml(px(15.))
        .mt_1()
        .px_2()
        .py_1p5()
        .rounded(px(6.))
        .bg(palette.hover)
        .font_family(mono)
        .text_size(px(10.))
        .text_color(palette.secondary)
        .child(log)
}

impl Render for ServersTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let needle = self.filter.read(cx).value().trim().to_lowercase();
        let rows: Vec<AnyElement> = self
            .servers
            .iter()
            .filter(|server| is_filter_match(server, &needle))
            .map(|server| self.render_server(server, palette, cx))
            .collect();
        let empty = rows.is_empty() && !self.servers.is_empty();
        v_flex()
            .size_full()
            .child(
                div().px_3().pb_2().child(
                    Input::new(&self.filter)
                        .small()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(palette.tertiary)),
                ),
            )
            .child(
                v_flex()
                    .id("lsp-servers")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_1p5()
                    .pb_3()
                    .gap_0p5()
                    .when_some(self.error.clone(), |list, error| {
                        list.child(div().px_2().py_1().text_xs().text_color(palette.red).child(error))
                    })
                    .children(rows)
                    .when(empty, |list| {
                        list.child(div().px_2().py_2().text_sm().text_color(palette.tertiary).child("No matching language servers."))
                    }),
            )
    }
}
