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

use crate::state::app_state::AppState;
use crate::state::chat::ChatState;
use crate::state::ide::{IdeEvent, IdeSources, IdeState};
use crate::state::remote::RemoteState;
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
use crate::ui::machine_terminal::MachineTerminal;
use terminal::TerminalPanelEvent;

pub struct IdeWorkspace {
    ide: Entity<IdeState>,
    explorer: Entity<Explorer>,
    search: Entity<SearchPanel>,
    git: Entity<GitPanel>,
    problems: Entity<ProblemsPanel>,
    interns: Entity<InternsPanel>,
    extensions: Entity<ExtensionsPanel>,
    editor: Entity<EditorArea>,
    terminal: Entity<MachineTerminal>,
    agent: Entity<AgentPanel>,
    quick_open: Entity<QuickOpenPalette>,
    _lsp: Entity<LspBridge>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

pub struct IdeParts {
    pub app: Entity<AppState>,
    pub chat: Entity<ChatState>,
    pub chat_view: Entity<ChatView>,
    pub terminal: Entity<MachineTerminal>,
    pub remote: Entity<RemoteState>,
}

impl IdeWorkspace {
    pub fn new(parts: IdeParts, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let IdeParts { app, chat, chat_view, terminal, remote } = parts;
        let sources = IdeSources { app: app.clone(), chat: chat.clone(), remote };
        let ide = cx.new(|cx| IdeState::new(sources, window, cx));
        let root = ide.read(cx).root_path();
        let explorer = cx.new(|cx| Explorer::new(ide.clone(), cx));
        let search = cx.new(|cx| SearchPanel::new(ide.clone(), window, cx));
        let git = cx.new(|cx| GitPanel::new(ide.clone(), window, cx));
        let problems = cx.new(|cx| ProblemsPanel::new(ide.clone(), cx));
        let interns = cx.new(|cx| InternsPanel::new(app.clone(), window, cx));
        let extensions = cx.new(|cx| ExtensionsPanel::new(root, window, cx));
        let editor = cx.new(|cx| EditorArea::new(ide.clone(), window, cx));
        let agent = cx.new(|cx| AgentPanel::new(app.clone(), chat.clone(), ide.clone(), chat_view, window, cx));
        let quick_open = cx.new(|cx| QuickOpenPalette::new(ide.clone(), window, cx));
        let lsp = cx.new(|cx| LspBridge::new(ide.clone(), cx));

        let mut subscriptions = Self::subscribe_state(&ide, cx);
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

    fn subscribe_state(ide: &Entity<IdeState>, cx: &mut Context<Self>) -> Vec<Subscription> {
        vec![
            cx.observe(ide, |_, _, cx| cx.notify()),
            cx.subscribe(ide, |this, ide, event, cx| {
                if let IdeEvent::RootChanged = event {
                    let root = ide.read(cx).root_path();
                    this.extensions.update(cx, |extensions, cx| extensions.set_workspace(root, cx));
                }
            }),
        ]
    }

    fn subscribe_terminal(terminal: &Entity<MachineTerminal>, window: &mut Window, cx: &mut Context<Self>) -> Subscription {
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
