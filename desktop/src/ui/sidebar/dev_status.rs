use gpui_kit::App;

use super::SidebarView;
use crate::state::remote::MachineChoice;

impl SidebarView {
    pub fn build_dev_status(&self, cx: &App) -> String {
        let branches = self.branches.read(cx);
        let mut lines: Vec<String> = self.app.read(cx).recent_workspaces().iter()
            .map(|path| format!("local {path} branch={:?}", branches.find_branch(path)))
            .collect();
        lines.extend(self.machines.read(cx).build_dev_lines(cx));
        let remote = self.remote.read(cx);
        if let MachineChoice::Remote(machine) = remote.selected() {
            let rows = remote.list_workspaces(machine).iter();
            lines.extend(rows.map(|summary| format!("remote {machine} {} branch={:?}", summary.path, summary.branch)));
        }
        lines.join("\n") + "\n"
    }
}
