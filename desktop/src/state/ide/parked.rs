use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::{Context, SharedString};
use stynx_remote::git::GitStatus;

use super::{IdeEvent, IdeState, Tab};

pub(super) struct ParkedWorkspace {
    tabs: Vec<Tab>,
    active: Option<String>,
    expanded: HashSet<String>,
}

impl IdeState {
    pub(super) fn park_workspace(&mut self, cx: &mut Context<Self>) {
        for tab in self.tabs.iter().filter(|tab| tab.document().is_some()) {
            cx.emit(IdeEvent::DocumentClosed { path: tab.path.clone() });
        }
        let parked = ParkedWorkspace {
            tabs: std::mem::take(&mut self.tabs),
            active: self.active.take(),
            expanded: std::mem::replace(&mut self.expanded, HashSet::from([String::new()])),
        };
        if let Some(key) = self.files_key.clone()
            && !parked.tabs.is_empty()
        {
            self.parked.insert(key, parked);
        }
        self.tree.clear();
        self.file_index = Arc::new(Vec::new());
        self.diagnostics.clear();
        self.message = SharedString::default();
        self.git = GitStatus::default();
        self.files = None;
        self._watch = None;
    }

    pub(super) fn restore_workspace(&mut self) -> Vec<String> {
        let Some(parked) = self.files_key.as_ref().and_then(|key| self.parked.remove(key)) else { return Vec::new() };
        self.tabs = parked.tabs;
        self.active = parked.active;
        self.expanded = parked.expanded;
        self.tabs.iter().filter(|tab| tab.document().is_some()).map(|tab| tab.path.clone()).collect()
    }
}
