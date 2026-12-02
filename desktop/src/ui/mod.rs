pub mod actions;
pub mod brand;
pub mod chat;
#[cfg(feature = "dev-screenshot")]
pub mod dev_screenshot;
pub mod dialogs;
pub mod files_panel;
pub mod ide;
pub mod providers;
pub mod remote_terminal;
pub mod machine_terminal;
pub mod machine_view;
pub mod root;
pub mod sidebar;
pub mod theme;
pub mod toolbar;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{SharedString, StatefulInteractiveElement};

pub trait TooltipText: StatefulInteractiveElement + Sized {
    fn with_tooltip(self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
    }
}

impl<E: StatefulInteractiveElement> TooltipText for E {}
