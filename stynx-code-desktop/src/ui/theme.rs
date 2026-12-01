use gpui_kit::component::Theme;
use gpui_kit::{App, Global, Hsla, Window, px, rgb, rgba};

/// The Stynx palette: the macOS system colors the web build used as CSS
/// variables. Component colors are derived from it in [`apply`]; the extra
/// roles below have no gpui-component counterpart.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub text_bg: Hsla,
    pub sidebar_bg: Hsla,
    pub label: Hsla,
    pub secondary: Hsla,
    pub tertiary: Hsla,
    pub quaternary: Hsla,
    pub separator: Hsla,
    pub hover: Hsla,
    pub panel: Hsla,
    pub panel_edge: Hsla,
    pub agent_surface: Hsla,
    pub agent_header: Hsla,
    pub agent_edge: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub green: Hsla,
    pub red: Hsla,
    pub orange: Hsla,
    pub added_bg: Hsla,
    pub removed_bg: Hsla,
    pub user_bubble: Hsla,
    pub user_bubble_text: Hsla,
}

impl Global for Palette {}

impl Palette {
    pub fn light() -> Self {
        Self {
            dark: false,
            text_bg: rgb(0xffffff).into(),
            sidebar_bg: rgb(0xececee).into(),
            label: rgba(0x000000d9).into(),
            secondary: rgba(0x00000080).into(),
            tertiary: rgba(0x00000042).into(),
            quaternary: rgba(0x0000001a).into(),
            separator: rgba(0x0000001a).into(),
            hover: rgba(0x0000000d).into(),
            panel: rgb(0xf7f7f8).into(),
            panel_edge: rgba(0x00000014).into(),
            agent_surface: rgb(0xf2f6fd).into(),
            agent_header: rgb(0xe6eefc).into(),
            agent_edge: rgba(0x0071e338).into(),
            accent: rgb(0x007aff).into(),
            accent_soft: rgba(0x007aff1f).into(),
            green: rgb(0x28cd41).into(),
            red: rgb(0xff3b30).into(),
            orange: rgb(0xff9500).into(),
            added_bg: rgba(0x28cd411f).into(),
            removed_bg: rgba(0xff3b301f).into(),
            user_bubble: rgb(0x007aff).into(),
            user_bubble_text: rgb(0xffffff).into(),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            text_bg: rgb(0x1e1e1e).into(),
            sidebar_bg: rgb(0x2b2b2d).into(),
            label: rgba(0xffffffd9).into(),
            secondary: rgba(0xffffff8c).into(),
            tertiary: rgba(0xffffff40).into(),
            quaternary: rgba(0xffffff1a).into(),
            separator: rgba(0xffffff1a).into(),
            hover: rgba(0xffffff0f).into(),
            panel: rgb(0x252527).into(),
            panel_edge: rgba(0xffffff1f).into(),
            agent_surface: rgb(0x20242c).into(),
            agent_header: rgb(0x252c38).into(),
            agent_edge: rgba(0x0a84ff47).into(),
            accent: rgb(0x0a84ff).into(),
            accent_soft: rgba(0x0a84ff29).into(),
            green: rgb(0x32d74b).into(),
            red: rgb(0xff453a).into(),
            orange: rgb(0xff9f0a).into(),
            added_bg: rgba(0x32d74b24).into(),
            removed_bg: rgba(0xff453a24).into(),
            user_bubble: rgb(0x0a84ff).into(),
            user_bubble_text: rgb(0xffffff).into(),
        }
    }
}

pub fn palette(cx: &App) -> &Palette {
    cx.global::<Palette>()
}

/// Follows the window's light/dark appearance and pushes the Stynx palette
/// into the gpui-component theme.
pub fn apply(window: &mut Window, cx: &mut App) {
    Theme::sync_system_appearance(Some(window), cx);
    push_palette(cx);
}

/// Forces light or dark regardless of the system (dev screenshots).
#[cfg(feature = "dev-screenshot")]
pub fn force(dark: bool, window: &mut Window, cx: &mut App) {
    use gpui_kit::component::ThemeMode;
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, Some(window), cx);
    push_palette(cx);
}

fn push_palette(cx: &mut App) {
    let palette = if Theme::global(cx).is_dark() { Palette::dark() } else { Palette::light() };
    cx.set_global(palette);
    Theme::update(cx, |theme| {
        theme.font_size = px(14.);
        theme.mono_font_size = px(12.5);
        theme.radius = px(8.);
        theme.radius_lg = px(14.);
        theme.background = palette.text_bg;
        theme.foreground = palette.label;
        theme.muted = palette.hover;
        theme.muted_foreground = palette.secondary;
        theme.border = palette.separator;
        theme.input = palette.quaternary;
        theme.ring = palette.accent;
        theme.caret = palette.accent;
        theme.selection = palette.accent_soft;
        theme.primary = palette.accent;
        theme.primary_hover = palette.accent.opacity(0.88);
        theme.primary_active = palette.accent.opacity(0.76);
        theme.primary_foreground = rgb(0xffffff).into();
        theme.accent = palette.hover;
        theme.accent_foreground = palette.label;
        theme.list_hover = palette.hover;
        theme.list_active = palette.accent_soft;
        theme.list_active_border = palette.accent.opacity(0.0);
        theme.sidebar = palette.sidebar_bg;
        theme.sidebar_foreground = palette.label;
        theme.sidebar_border = palette.separator;
        theme.sidebar_accent = palette.hover;
        theme.sidebar_accent_foreground = palette.label;
        theme.title_bar = palette.text_bg;
        theme.title_bar_border = palette.text_bg.opacity(0.0);
        theme.tab_bar = palette.panel;
        theme.tab = palette.panel;
        theme.tab_active = palette.text_bg;
        theme.tab_foreground = palette.secondary;
        theme.tab_active_foreground = palette.label;
        theme.status_bar = palette.panel;
        theme.status_bar_border = palette.separator;
        theme.success = palette.green;
        theme.danger = palette.red;
        theme.warning = palette.orange;
        theme.link = palette.accent;
        theme.link_hover = palette.accent.opacity(0.8);
    });
}
