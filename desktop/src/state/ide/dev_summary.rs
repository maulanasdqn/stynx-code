use gpui_kit::{App, Context, Window};

use super::IdeState;

const PREVIEW_LINES: usize = 3;

impl IdeState {
    pub fn build_dev_summary(&self, cx: &App) -> String {
        let name = self.files.as_ref().map(crate::application::workspace_files::WorkspaceFiles::name);
        let root: Vec<&str> = self.tree.get("").map(|nodes| nodes.iter().map(|node| node.name.as_str()).collect()).unwrap_or_default();
        let tabs: Vec<String> = self.tabs.iter().map(|tab| format!("{}{}", tab.key, if tab.dirty { "*" } else { "" })).collect();
        let git = &self.git;
        let mut lines = vec![
            format!("key={:?}", self.files_key),
            format!("name={name:?} message={:?}", self.message.to_string()),
            format!("root={root:?}"),
            format!("git branch={:?} staged={} unstaged={}", git.branch, git.staged.len(), git.unstaged.len()),
            format!("tabs={tabs:?} active={:?} parked={}", self.active, self.parked.len()),
        ];
        if let Some(document) = self.active_tab().and_then(super::Tab::document) {
            let text = document.editor.read(cx).value().to_string();
            lines.extend(text.lines().take(PREVIEW_LINES).map(|line| format!("| {line}")));
        }
        lines.join("\n") + "\n"
    }

    pub fn insert_dev_text(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.active_tab().and_then(super::Tab::document) else { return };
        let text = text.to_string();
        document.editor.update(cx, |editor, cx| editor.insert(text, window, cx));
    }
}
