use gpui_kit::Context;

use super::IdeState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidePanel {
    Explorer,
    Search,
    Git,
    Problems,
    Interns,
    Extensions,
}

impl IdeState {
    pub fn side_panel(&self) -> Option<SidePanel> {
        self.side_panel
    }

    pub fn quick_open_visible(&self) -> bool {
        self.quick_open
    }

    pub fn agent_visible(&self) -> bool {
        self.agent_visible
    }

    pub fn terminal_visible(&self) -> bool {
        self.terminal_visible
    }

    pub fn include_context(&self) -> bool {
        self.include_context
    }

    pub fn toggle_side_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        self.side_panel = if self.side_panel == Some(panel) { None } else { Some(panel) };
        if panel == SidePanel::Git {
            self.refresh_git(cx);
        }
        cx.notify();
    }

    pub fn show_side_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        self.side_panel = Some(panel);
        cx.notify();
    }

    pub fn set_quick_open(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.quick_open = visible;
        if visible {
            self.ensure_index(cx);
        }
        cx.notify();
    }

    pub fn set_agent_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.agent_visible = visible;
        cx.notify();
    }

    pub fn set_terminal_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.terminal_visible = visible;
        cx.notify();
    }

    pub fn set_include_context(&mut self, include: bool, cx: &mut Context<Self>) {
        self.include_context = include;
        cx.notify();
    }
}
