pub mod agent_panel;
pub mod editor_area;
pub mod explorer;
pub mod extensions;
pub mod git_panel;
pub mod interns_panel;
pub mod lsp;
pub mod problems;
pub mod quick_open;
pub mod search_panel;
pub mod status_bar;
pub mod terminal;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{Selectable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::app_state::{AppEvent, AppState};
use crate::state::chat::ChatState;
use crate::state::ide::{IdeEvent, IdeState, SidePanel};
use crate::ui::actions::*;
use crate::ui::chat::ChatView;
use crate::ui::dialogs::confirm_destructive;
use crate::ui::theme::{self, Palette};
use agent_panel::AgentPanel;
use editor_area::EditorArea;
use explorer::Explorer;
use extensions::{ExtensionsEvent, ExtensionsPanel};
use git_panel::GitPanel;
use interns_panel::InternsPanel;
use lsp::LspBridge;
use problems::ProblemsPanel;
use quick_open::QuickOpenPalette;
use search_panel::SearchPanel;
use terminal::{TerminalPanel, TerminalPanelEvent};

/// Code mode: activity rail, a side panel, the editor with its terminal, and
/// the Stynx agent panel.
pub struct IdeWorkspace {
    ide: Entity<IdeState>,
    explorer: Entity<Explorer>,
    search: Entity<SearchPanel>,
    git: Entity<GitPanel>,
    problems: Entity<ProblemsPanel>,
    interns: Entity<InternsPanel>,
    extensions: Entity<ExtensionsPanel>,
    editor: Entity<EditorArea>,
    terminal: Entity<TerminalPanel>,
    agent: Entity<AgentPanel>,
    quick_open: Entity<QuickOpenPalette>,
    _lsp: Entity<LspBridge>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl IdeWorkspace {
    pub fn new(
        app: Entity<AppState>,
        chat: Entity<ChatState>,
        chat_view: Entity<ChatView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let ide = cx.new(|cx| IdeState::new(app.clone(), chat.clone(), window, cx));
        let root = ide.read(cx).root_path();
        let explorer = cx.new(|cx| Explorer::new(ide.clone(), cx));
        let search = cx.new(|cx| SearchPanel::new(ide.clone(), window, cx));
        let git = cx.new(|cx| GitPanel::new(ide.clone(), window, cx));
        let problems = cx.new(|cx| ProblemsPanel::new(ide.clone(), cx));
        let interns = cx.new(|cx| InternsPanel::new(app.clone(), window, cx));
        let extensions = cx.new(|cx| ExtensionsPanel::new(root.clone(), window, cx));
        let editor = cx.new(|cx| EditorArea::new(ide.clone(), window, cx));
        let terminal = cx.new(|cx| TerminalPanel::new(root, window, cx));
        let agent = cx.new(|cx| AgentPanel::new(app.clone(), chat.clone(), ide.clone(), chat_view, window, cx));
        let quick_open = cx.new(|cx| QuickOpenPalette::new(ide.clone(), window, cx));
        let lsp = cx.new(|cx| LspBridge::new(ide.clone(), cx));

        let subscriptions = vec![
            cx.observe(&ide, |_, _, cx| cx.notify()),
            cx.subscribe(&app, |this, _, event, cx| match event {
                AppEvent::SessionStarted { workspace_changed: true } => {
                    this.terminal.update(cx, |terminal, cx| terminal.close_all(cx));
                }
                AppEvent::SessionStarted { .. } => {}
            }),
            cx.subscribe(&ide, |this, ide, event, cx| {
                if let IdeEvent::RootChanged = event {
                    let root = ide.read(cx).root_path();
                    this.terminal.update(cx, |terminal, cx| terminal.set_cwd(root.clone(), cx));
                    this.extensions.update(cx, |extensions, cx| extensions.set_workspace(root, cx));
                }
            }),
            cx.subscribe_in(&terminal, window, |this, _, event, window, cx| match event {
                TerminalPanelEvent::Hide => {
                    this.ide.update(cx, |ide, cx| ide.set_terminal_visible(false, cx));
                }
                TerminalPanelEvent::Empty => {
                    this.ide.update(cx, |ide, cx| ide.set_terminal_visible(false, cx));
                    // The closed terminal held focus; keep the IDE shortcuts live.
                    if window.focused(cx).is_none() {
                        window.focus(&this.focus, cx);
                    }
                }
            }),
            cx.subscribe(&extensions, |this, _, event, cx| match event {
                ExtensionsEvent::LanguageServerChanged { id } => {
                    let id = id.clone();
                    this._lsp.update(cx, |lsp, cx| lsp.restart_server(&id, cx));
                }
            }),
        ];

        Self {
            ide,
            explorer,
            search,
            git,
            problems,
            interns,
            extensions,
            editor,
            terminal,
            agent,
            quick_open,
            _lsp: lsp,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    #[cfg(feature = "dev-screenshot")]
    pub fn dev_step(&mut self, step: &str, window: &mut Window, cx: &mut Context<Self>) {
        match step {
            "quick" => self.ide.update(cx, |ide, cx| ide.set_quick_open(true, cx)),
            "noquick" => self.ide.update(cx, |ide, cx| ide.set_quick_open(false, cx)),
            "search" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Search, cx)),
            "git" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Git, cx)),
            "problems" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Problems, cx)),
            "interns" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Interns, cx)),
            "extensions" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Extensions, cx)),
            "explorer" => self.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Explorer, cx)),
            "terminal" => self.toggle_terminal(window, cx),
            step if step.starts_with("open:") => {
                let path = step.trim_start_matches("open:").replace('|', "/");
                self.ide.update(cx, |ide, cx| ide.open_file(path, window, cx));
            }
            step if step.starts_with("diff:") => {
                let path = step.trim_start_matches("diff:").replace('|', "/");
                self.ide.update(cx, |ide, cx| ide.open_diff(path, false, cx));
            }
            _ => {}
        }
    }

    fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.ide.read(cx).terminal_visible();
        if visible {
            self.ide.update(cx, |ide, cx| ide.set_terminal_visible(false, cx));
            return;
        }
        if !self.terminal.read(cx).has_terminals() {
            self.terminal.update(cx, |terminal, cx| terminal.open_new(window, cx));
        }
        self.ide.update(cx, |ide, cx| ide.set_terminal_visible(true, cx));
        self.terminal.update(cx, |terminal, cx| terminal.focus_active(window, cx));
    }

    fn close_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.ide.read(cx).active_key().map(str::to_string) else { return };
        if self.ide.update(cx, |ide, cx| ide.close_tab(&key, cx)) {
            return;
        }
        let ide = self.ide.clone();
        let name = crate::state::ide::name_of(&key).to_string();
        confirm_destructive(
            window,
            cx,
            &format!("Close \"{name}\"?"),
            "Your unsaved changes will be lost.",
            "Discard",
            move |cx| ide.update(cx, |ide, cx| ide.remove_tab(&key, cx)),
        );
    }

    fn render_rail(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let ide = self.ide.read(cx);
        let active = ide.side_panel();
        let git_count = ide.git_change_count();
        let error_count = ide.error_count();
        let terminal_visible = ide.terminal_visible();
        let agent_visible = ide.agent_visible();
        let panels = [
            (SidePanel::Explorer, IconName::FolderTree, "Explorer", 0),
            (SidePanel::Search, IconName::Search, "Search (⌘⇧F)", 0),
            (SidePanel::Git, IconName::GitBranch, "Source Control", git_count),
            (SidePanel::Problems, IconName::TriangleAlert, "Problems", error_count),
            (SidePanel::Interns, IconName::Users, "Interns", 0),
            (SidePanel::Extensions, IconName::Puzzle, "Extensions", 0),
        ];
        v_flex()
            .w(px(44.))
            .flex_shrink_0()
            .items_center()
            .gap_1()
            .py_2()
            .children(panels.into_iter().map(|(panel, icon, label, count)| {
                let ide = self.ide.clone();
                div()
                    .relative()
                    .child(
                        Button::new(SharedString::from(format!("rail-{label}")))
                            .ghost()
                            .icon(icon)
                            .tooltip(label)
                            .selected(active == Some(panel))
                            .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.toggle_side_panel(panel, cx))),
                    )
                    .when(count > 0, |item| {
                        item.child(
                            div()
                                .absolute()
                                .top(px(-3.))
                                .right(px(-5.))
                                .px(px(3.))
                                .rounded_full()
                                .text_size(px(8.))
                                .bg(if panel == SidePanel::Problems { palette.red } else { palette.accent })
                                .text_color(gpui_kit::white())
                                .child(if count > 99 { "99+".to_string() } else { count.to_string() }),
                        )
                    })
            }))
            .child(
                Button::new("rail-terminal")
                    .ghost()
                    .icon(IconName::SquareTerminal)
                    .tooltip("Terminal (⌘`)")
                    .selected(terminal_visible)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_terminal(window, cx))),
            )
            .child(div().flex_1())
            .child({
                let ide = self.ide.clone();
                Button::new("rail-agent")
                    .ghost()
                    .icon(IconName::Sparkles)
                    .tooltip("Stynx Agent (⌘L)")
                    .selected(agent_visible)
                    .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_agent_visible(!agent_visible, cx)))
            })
    }

    fn side_panel(&self, panel: SidePanel) -> gpui_kit::AnyElement {
        match panel {
            SidePanel::Explorer => self.explorer.clone().into_any_element(),
            SidePanel::Search => self.search.clone().into_any_element(),
            SidePanel::Git => self.git.clone().into_any_element(),
            SidePanel::Problems => self.problems.clone().into_any_element(),
            SidePanel::Interns => self.interns.clone().into_any_element(),
            SidePanel::Extensions => self.extensions.clone().into_any_element(),
        }
    }
}

impl Focusable for IdeWorkspace {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

fn card(palette: Palette) -> gpui_kit::Div {
    v_flex()
        .size_full()
        .rounded(px(14.))
        .bg(palette.panel)
        .border_1()
        .border_color(palette.panel_edge)
        .overflow_hidden()
}

impl Render for IdeWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let ide = self.ide.read(cx);
        let side = ide.side_panel();
        let terminal_visible = ide.terminal_visible();
        let agent_visible = ide.agent_visible();
        let quick_open = ide.quick_open_visible();

        let center = v_resizable("ide-center")
            .child(
                resizable_panel().child(
                    card(palette)
                        .bg(palette.text_bg)
                        .child(self.editor.clone())
                        .child(status_bar::render(&self.ide, cx)),
                ),
            )
            .child(
                resizable_panel()
                    .visible(terminal_visible)
                    .size(px(260.))
                    .size_range(px(120.)..px(640.))
                    .child(div().size_full().pt_2().child(card(palette).child(self.terminal.clone()))),
            );

        let mut row = h_resizable("ide-row");
        if let Some(panel) = side {
            row = row.child(
                resizable_panel()
                    .size(px(260.))
                    .size_range(px(180.)..px(480.))
                    .child(div().size_full().pr_2().child(card(palette).child(self.side_panel(panel)))),
            );
        }
        row = row.child(resizable_panel().child(center));
        if agent_visible {
            row = row.child(
                resizable_panel()
                    .size(px(380.))
                    .size_range(px(320.)..px(640.))
                    .child(div().size_full().pl_2().child(self.agent.clone())),
            );
        }

        h_flex()
            .id("ide")
            .key_context("Ide")
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .items_stretch()
            .pb_2()
            .pr_2()
            .on_action(cx.listener(|this, _: &SaveFile, _, cx| this.ide.update(cx, |ide, cx| ide.save_active(cx))))
            .on_action(cx.listener(|this, _: &QuickOpen, _, cx| {
                this.ide.update(cx, |ide, cx| ide.set_quick_open(true, cx))
            }))
            .on_action(cx.listener(|this, _: &FindInFiles, window, cx| {
                this.ide.update(cx, |ide, cx| ide.show_side_panel(SidePanel::Search, cx));
                this.search.update(cx, |search, cx| search.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleTerminal, window, cx| this.toggle_terminal(window, cx)))
            .on_action(cx.listener(|this, _: &AskAgent, window, cx| {
                this.agent.update(cx, |agent, cx| agent.ask(None, window, cx))
            }))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| this.close_active_tab(window, cx)))
            .on_action(cx.listener(|this, _: &GoToSymbol, window, cx| {
                this._lsp.update(cx, |lsp, cx| lsp.go_to_symbol(window, cx))
            }))
            .on_action(cx.listener(|this, _: &FormatDocument, window, cx| {
                this._lsp.update(cx, |lsp, cx| lsp.format_active(window, cx))
            }))
            .child(self.render_rail(palette, cx))
            .child(div().flex_1().min_w_0().h_full().child(row))
            .when(quick_open, |root| {
                let quick = self.quick_open.clone();
                window.defer(cx, move |window, cx| quick.update(cx, |quick, cx| quick.focus(window, cx)));
                root.child(self.quick_open.clone())
            })
    }
}
