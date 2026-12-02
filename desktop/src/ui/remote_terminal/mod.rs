mod render;

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Focusable as _, Subscription, Window};
use stynx_remote::{MachineLink, TerminalSummary};

use crate::runtime;
use crate::state::remote::{RemoteState, TerminalTarget};
use crate::ui::ide::terminal::{Pty, TerminalEvent, TerminalPanelEvent, TerminalView};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TerminalKey {
    machine: String,
    id: u32,
}

struct RemoteTab {
    view: Entity<TerminalView>,
    link: Arc<MachineLink>,
    _subscription: Subscription,
}

pub struct RemoteTerminalPanel {
    remote: Entity<RemoteState>,
    tabs: HashMap<TerminalKey, RemoteTab>,
    active: HashMap<TerminalTarget, u32>,
    is_opening: bool,
    shown: Option<(TerminalTarget, usize)>,
    _subscription: Subscription,
}

impl EventEmitter<TerminalPanelEvent> for RemoteTerminalPanel {}

impl RemoteTerminalPanel {
    pub fn new(remote: Entity<RemoteState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe_in(&remote, window, |panel, _, _, cx| panel.apply_remote_change(cx));
        Self {
            remote,
            tabs: HashMap::new(),
            active: HashMap::new(),
            is_opening: false,
            shown: None,
            _subscription: subscription,
        }
    }

    pub fn can_open(&self, cx: &App) -> bool {
        self.remote.read(cx).find_terminal_target().is_some()
    }

    fn find_terminals(&self, cx: &App) -> Option<(TerminalTarget, Vec<TerminalSummary>)> {
        let remote = self.remote.read(cx);
        let target = remote.find_terminal_target()?;
        let terminals = remote.list_terminals(&target);
        Some((target, terminals))
    }

    fn find_active_id(&self, target: &TerminalTarget, terminals: &[TerminalSummary]) -> Option<u32> {
        let remembered = self.active.get(target).filter(|id| terminals.iter().any(|terminal| terminal.id == **id));
        remembered.copied().or_else(|| terminals.last().map(|terminal| terminal.id))
    }

    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((target, terminals)) = self.find_terminals(cx) else { return };
        match self.find_active_id(&target, &terminals) {
            Some(id) => self.select(id, window, cx),
            None => self.open_new(window, cx),
        }
    }

    fn apply_remote_change(&mut self, cx: &mut Context<Self>) {
        let remote = self.remote.read(cx);
        let is_live = |key: &TerminalKey, tab: &RemoteTab| {
            let is_same_link = remote.find_machine_link(&key.machine).is_some_and(|link| Arc::ptr_eq(&link, &tab.link));
            is_same_link && remote.has_terminal(&key.machine, key.id)
        };
        self.tabs.retain(|key, tab| is_live(key, tab));
        let Some((target, terminals)) = self.find_terminals(cx) else { return };
        let was_shown = self.shown.as_ref().is_some_and(|(shown, count)| *shown == target && *count > 0);
        if terminals.is_empty() && was_shown {
            cx.emit(TerminalPanelEvent::Empty);
        }
        self.shown = Some((target, terminals.len()));
        cx.notify();
    }

    fn ensure_view(&mut self, key: TerminalKey, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<TerminalView>> {
        if let Some(tab) = self.tabs.get(&key) {
            return Some(tab.view.clone());
        }
        let id = key.id;
        let link = self.remote.read(cx).find_machine_link(&key.machine)?;
        let watch = Pty::build_remote(link.clone(), id);
        let tab_link = link.clone();
        let view = cx.new(|cx| TerminalView::new(watch.pty, watch.output, window, cx));
        let subscription = cx.subscribe(&view, |_, _, event: &TerminalEvent, cx| match event {
            TerminalEvent::TitleChanged | TerminalEvent::Exited => cx.notify(),
        });
        let sink = watch.sink;
        cx.spawn(async move |_, _| {
            let watched = runtime::run(async move { link.watch_terminal(id, sink).await.map_err(|err| err.to_string()) });
            if let Err(message) = watched.await {
                log_watch_failure(id, &message);
            }
        })
        .detach();
        self.tabs.insert(key, RemoteTab { view: view.clone(), link: tab_link, _subscription: subscription });
        Some(view)
    }

    fn open_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((target, _)) = self.find_terminals(cx) else { return };
        if self.is_opening {
            return;
        }
        self.is_opening = true;
        let task = self.remote.update(cx, |remote, cx| remote.open_terminal(&target, cx));
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |panel, window, cx| panel.finish_open(result, window, cx)).ok();
        })
        .detach();
    }

    fn finish_open(&mut self, result: Result<TerminalSummary, String>, window: &mut Window, cx: &mut Context<Self>) {
        self.is_opening = false;
        match result {
            Ok(terminal) => self.select(terminal.id, window, cx),
            Err(message) => {
                let text = format!("Could not open a terminal: {message}");
                window.push_notification(Notification::error(text), cx);
            }
        }
        cx.notify();
    }

    fn select(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some((target, _)) = self.find_terminals(cx) else { return };
        let key = TerminalKey { machine: target.machine.clone(), id };
        self.active.insert(target, id);
        if let Some(view) = self.ensure_view(key, window, cx) {
            view.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn close(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some((target, _)) = self.find_terminals(cx) else { return };
        self.tabs.remove(&TerminalKey { machine: target.machine.clone(), id });
        self.remote.update(cx, |remote, cx| remote.close_terminal(&target.machine, id, cx));
    }

    #[cfg(feature = "dev-screenshot")]
    pub fn find_active_view(&self, cx: &App) -> Option<Entity<TerminalView>> {
        let (target, terminals) = self.find_terminals(cx)?;
        let id = self.find_active_id(&target, &terminals)?;
        self.tabs.get(&TerminalKey { machine: target.machine, id }).map(|tab| tab.view.clone())
    }

    #[cfg(feature = "dev-screenshot")]
    pub fn send_text(&self, text: &str, cx: &App) {
        let Some((target, terminals)) = self.find_terminals(cx) else { return };
        let Some(id) = self.find_active_id(&target, &terminals) else { return };
        if let Some(link) = self.remote.read(cx).find_machine_link(&target.machine) {
            link.write_terminal(id, text.as_bytes());
        }
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        cx.emit(TerminalPanelEvent::Hide);
    }
}

fn log_watch_failure(terminal_id: u32, message: &str) {
    tracing::warn!("Could not watch terminal {terminal_id}: {message}");
}
