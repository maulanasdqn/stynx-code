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

mod commands;
mod layout;
mod rail;

use gpui_kit::{AppContext as _, Context, Entity, FocusHandle, Focusable, Subscription, Window};

use crate::state::app_state::{AppEvent, AppState};
use crate::state::chat::ChatState;
use crate::state::ide::{IdeEvent, IdeState};
use crate::ui::chat::ChatView;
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

        let mut subscriptions = Self::subscribe_state(&app, &ide, cx);
        subscriptions.push(Self::subscribe_terminal(&terminal, window, cx));
        subscriptions.push(Self::subscribe_extensions(&extensions, cx));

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

    fn subscribe_state(app: &Entity<AppState>, ide: &Entity<IdeState>, cx: &mut Context<Self>) -> Vec<Subscription> {
        vec![
            cx.observe(ide, |_, _, cx| cx.notify()),
            cx.subscribe(app, |this, _, event, cx| match event {
                AppEvent::SessionStarted { workspace_changed: true } => {
                    this.terminal.update(cx, |terminal, cx| terminal.close_all(cx));
                }
                AppEvent::SessionStarted { .. } => {}
            }),
            cx.subscribe(ide, |this, ide, event, cx| {
                if let IdeEvent::RootChanged = event {
                    let root = ide.read(cx).root_path();
                    this.terminal.update(cx, |terminal, cx| terminal.set_cwd(root.clone(), cx));
                    this.extensions.update(cx, |extensions, cx| extensions.set_workspace(root, cx));
                }
            }),
        ]
    }

    fn subscribe_terminal(terminal: &Entity<TerminalPanel>, window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe_in(terminal, window, |this, _, event, window, cx| match event {
            TerminalPanelEvent::Hide => {
                this.ide.update(cx, |ide, cx| ide.set_terminal_visible(false, cx));
            }
            TerminalPanelEvent::Empty => {
                this.ide.update(cx, |ide, cx| ide.set_terminal_visible(false, cx));
                if window.focused(cx).is_none() {
                    window.focus(&this.focus, cx);
                }
            }
        })
    }

    fn subscribe_extensions(extensions: &Entity<ExtensionsPanel>, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe(extensions, |this, _, event, cx| match event {
            ExtensionsEvent::LanguageServerChanged { id } => {
                let id = id.clone();
                this._lsp.update(cx, |lsp, cx| lsp.restart_server(&id, cx));
            }
        })
    }
}

impl Focusable for IdeWorkspace {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}
