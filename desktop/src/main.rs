#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod application;
mod domain;
mod prefs;
mod runtime;
mod state;
mod ui;

use gpui_kit::{
    App, AppContext as _, Bounds, KeyBinding, Menu, MenuItem, NoAction, TitlebarOptions,
    WindowBounds, WindowOptions, point, px, size,
};

use ui::actions::*;

#[derive(Clone, Default)]
pub struct LaunchOptions {
    pub workspace: Option<String>,
    pub code_mode: bool,
}

impl LaunchOptions {
    fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut options = Self::default();
        for arg in args {
            if arg == "--code" {
                options.code_mode = true;
            } else if !arg.starts_with('-') {
                let path = std::path::Path::new(&arg);
                if let Some(path) = std::fs::canonicalize(path).ok().filter(|path| path.is_dir()) {
                    options.workspace = Some(path.to_string_lossy().to_string());
                }
            }
        }
        options
    }
}

fn main() {
    let _runtime = runtime::get_runtime().enter();
    stynx_remote::git::set_path_finder(application::env_path::detect_login_path);
    let launch = LaunchOptions::parse(std::env::args().skip(1));

    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(|cx: &mut App| {
        gpui_kit::init(cx);
        register_key_bindings(cx);
        install_menus(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());

        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(860.), px(560.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Stynx".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(16.), px(17.))),
            }),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| ui::root::StynxWindow::new(launch, window, cx))
        })
        .expect("failed to open the Stynx window");
        cx.activate(true);
    });
}

fn register_key_bindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-shift-e", ToggleViewMode, None),
        KeyBinding::new("ctrl-shift-e", ToggleViewMode, None),
        KeyBinding::new("cmd-n", NewSession, None),
        KeyBinding::new("cmd-s", SaveFile, Some("Ide")),
        KeyBinding::new("ctrl-s", SaveFile, Some("Ide")),
        KeyBinding::new("cmd-p", QuickOpen, Some("Ide")),
        KeyBinding::new("ctrl-p", QuickOpen, Some("Ide")),
        KeyBinding::new("cmd-shift-f", FindInFiles, Some("Ide")),
        KeyBinding::new("ctrl-shift-f", FindInFiles, Some("Ide")),
        KeyBinding::new("cmd-`", ToggleTerminal, Some("Ide")),
        KeyBinding::new("ctrl-`", ToggleTerminal, Some("Ide")),
        KeyBinding::new("cmd-`", ToggleTerminal, Some("Stynx")),
        KeyBinding::new("ctrl-`", ToggleTerminal, Some("Stynx")),
        KeyBinding::new("cmd-l", AskAgent, Some("Ide")),
        KeyBinding::new("ctrl-l", AskAgent, Some("Ide")),
        KeyBinding::new("cmd-w", CloseTab, Some("Ide")),
        KeyBinding::new("ctrl-w", CloseTab, Some("Ide")),
        KeyBinding::new("cmd-shift-o", GoToSymbol, Some("Ide")),
        KeyBinding::new("ctrl-shift-o", GoToSymbol, Some("Ide")),
        KeyBinding::new("shift-alt-f", FormatDocument, Some("Ide")),
        KeyBinding::new("f12", gpui_kit::component::input::GoToDefinition, Some("Input")),
        KeyBinding::new("enter", AllowOnce, Some("PermissionCard")),
        KeyBinding::new("escape", DenyPermission, Some("PermissionCard")),
        KeyBinding::new("tab", NoAction, Some("Terminal")),
        KeyBinding::new("shift-tab", NoAction, Some("Terminal")),
        KeyBinding::new("ctrl-s", NoAction, Some("Terminal")),
        KeyBinding::new("ctrl-p", NoAction, Some("Terminal")),
        KeyBinding::new("ctrl-shift-f", NoAction, Some("Terminal")),
        KeyBinding::new("ctrl-l", NoAction, Some("Terminal")),
        KeyBinding::new("ctrl-w", NoAction, Some("Terminal")),
        KeyBinding::new("ctrl-shift-o", NoAction, Some("Terminal")),
        KeyBinding::new("shift-alt-f", NoAction, Some("Terminal")),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-c", NoAction, Some("Terminal")),
    ]);
}

fn install_menus(cx: &mut App) {
    cx.set_menus(vec![
        Menu {
            name: "Stynx Code".into(),
            items: vec![MenuItem::action("Quit Stynx Code", Quit)],
            disabled: false,
        },
        build_file_menu(),
        build_edit_menu(),
        build_view_menu(),
    ]);
}

fn build_file_menu() -> Menu {
    Menu {
        name: "File".into(),
        items: vec![
            MenuItem::action("New Conversation", NewSession),
            MenuItem::action("Open Workspace…", OpenWorkspace),
            MenuItem::separator(),
            MenuItem::action("Save", SaveFile),
            MenuItem::action("Close Tab", CloseTab),
        ],
        disabled: false,
    }
}

fn build_edit_menu() -> Menu {
    use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    Menu {
        name: "Edit".into(),
        items: vec![
            MenuItem::action("Undo", Undo),
            MenuItem::action("Redo", Redo),
            MenuItem::separator(),
            MenuItem::action("Cut", Cut),
            MenuItem::action("Copy", Copy),
            MenuItem::action("Paste", Paste),
            MenuItem::action("Select All", SelectAll),
        ],
        disabled: false,
    }
}

fn build_view_menu() -> Menu {
    Menu {
        name: "View".into(),
        items: vec![
            MenuItem::action("Toggle Chat / Code", ToggleViewMode),
            MenuItem::action("Go to File…", QuickOpen),
            MenuItem::action("Find in Files", FindInFiles),
            MenuItem::action("Toggle Terminal", ToggleTerminal),
            MenuItem::action("Ask Stynx Agent", AskAgent),
        ],
        disabled: false,
    }
}
