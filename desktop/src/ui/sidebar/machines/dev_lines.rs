use gpui_kit::App;

use super::{MachinesView, row};
use crate::ui::theme;

impl MachinesView {
    pub fn build_dev_lines(&self, cx: &App) -> Vec<String> {
        let palette = *theme::get_palette(cx);
        let describe = |machine: &super::MachineRow| {
            let flags = self.build_flags(&machine.host.alias, palette, cx);
            let mut look = row::build_look(machine, palette);
            row::apply_link(&mut look, (flags.link, flags.activity), palette);
            format!("{} | {} | {}", machine.host.alias, look.subtitle, look.tooltip.replace('\n', " / "))
        };
        self.rows.iter().map(describe).collect()
    }
}
