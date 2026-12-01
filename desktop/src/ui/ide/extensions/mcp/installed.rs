use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};

use super::McpTab;
use super::listing::render_badge;
use crate::domain::ide_mcp::McpInstalled;
use crate::ui::theme::Palette;

fn format_command_line(installed: &McpInstalled) -> String {
    std::iter::once(installed.entry.command.as_str())
        .chain(installed.entry.args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}

impl McpTab {
    pub(super) fn render_installed(&self, item: &McpInstalled, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let key = format!("{}-{}", item.scope, item.name);
        let scope = item.scope.clone();
        let name = item.name.clone();
        h_flex()
            .id(SharedString::from(format!("mcp-installed-{key}")))
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(div().min_w_0().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).child(item.name.clone()))
                            .child(render_badge(item.scope.clone(), palette)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_color(palette.tertiary)
                            .child(format_command_line(item)),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("mcp-remove-{key}")))
                    .xsmall()
                    .label("Remove")
                    .on_click(cx.listener(move |tab, _, _, cx| tab.uninstall(scope.clone(), name.clone(), cx))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ide_mcp::McpEntry;

    #[test]
    fn test_installed_entries_show_their_command() {
        let installed = McpInstalled {
            name: "fs".into(),
            scope: "user".into(),
            entry: McpEntry { command: "npx".into(), args: vec!["-y".into(), "@x/fs".into()], ..Default::default() },
        };
        assert_eq!(format_command_line(&installed), "npx -y @x/fs");
    }
}
