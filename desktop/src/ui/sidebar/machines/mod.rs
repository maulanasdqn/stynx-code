mod row;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, Styled as _, Window, div};
use stynx_remote::{InstallReport, MachineStatus, SshHost};

use crate::application::machines::{fetch_status, install};
use crate::state::remote::{LinkState, MachineChoice, RemoteState};
use crate::ui::theme::{self, Palette};

#[derive(Debug, Clone)]
enum MachineState {
    Waiting,
    Online(MachineStatus),
    Unreachable(String),
    Installing,
    InstallFailed(String),
}

struct MachineUpdate {
    alias: String,
    state: MachineState,
}

struct MachineRow {
    host: SshHost,
    state: MachineState,
}

pub struct MachinesView {
    remote: Entity<RemoteState>,
    rows: Vec<MachineRow>,
}

impl MachinesView {
    pub fn new(remote: Entity<RemoteState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&remote, |_, _, cx| cx.notify()).detach();
        let rows = stynx_remote::list_ssh_hosts()
            .into_iter()
            .map(|host| MachineRow { host, state: MachineState::Waiting })
            .collect();
        let mut view = Self { remote, rows };
        view.refresh(cx);
        view
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        for row in &mut self.rows {
            if !matches!(row.state, MachineState::Installing) {
                row.state = MachineState::Waiting;
                start_status_fetch(row.host.alias.clone(), cx);
            }
        }
        cx.notify();
    }

    fn find_row(&mut self, alias: &str) -> Option<&mut MachineRow> {
        self.rows.iter_mut().find(|row| row.host.alias == alias)
    }

    fn apply_update(&mut self, update: MachineUpdate, cx: &mut Context<Self>) {
        let is_current = matches!(&update.state, MachineState::Online(status) if status.is_current());
        let Some(row) = self.find_row(&update.alias) else { return };
        row.state = update.state;
        if is_current {
            self.remote.update(cx, |remote, cx| remote.connect(update.alias, cx));
        }
        cx.notify();
    }

    fn build_flags(&self, alias: &str, palette: Palette, cx: &Context<Self>) -> row::RowFlags {
        let remote = self.remote.read(cx);
        let link_error = match remote.find_link_state(alias) {
            Some(LinkState::Failed(error)) => Some(error.clone()),
            _ => None,
        };
        let is_selected = *remote.selected() == MachineChoice::Remote(alias.to_string());
        let activity = row::format_activity(remote.list_agents(alias));
        row::RowFlags { palette, is_selected, activity, link_error }
    }

    fn select(&mut self, choice: MachineChoice, cx: &mut Context<Self>) {
        self.remote.update(cx, |remote, cx| remote.select_machine(choice, cx));
    }

    fn install_on(&mut self, alias: String, cx: &mut Context<Self>) {
        let Some(row) = self.find_row(&alias) else { return };
        row.state = MachineState::Installing;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let state = build_install_state(install(alias.clone()).await);
            this.update(cx, |this, cx| this.apply_update(MachineUpdate { alias, state }, cx)).ok();
        })
        .detach();
    }

    fn render_header(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .px_2()
            .pb_1()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.secondary)
                    .child("Machines"),
            )
            .child(
                Button::new("machines-refresh")
                    .ghost()
                    .xsmall()
                    .icon(IconName::RefreshCw)
                    .tooltip("Check the machines again")
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
    }
}

fn start_status_fetch(alias: String, cx: &mut Context<MachinesView>) {
    cx.spawn(async move |this, cx| {
        let state = match fetch_status(alias.clone()).await {
            Ok(status) => MachineState::Online(status),
            Err(error) => MachineState::Unreachable(error),
        };
        this.update(cx, |this, cx| this.apply_update(MachineUpdate { alias, state }, cx)).ok();
    })
    .detach();
}

fn build_install_state(result: Result<InstallReport, String>) -> MachineState {
    match result {
        Ok(report) => MachineState::Online(MachineStatus { platform: report.platform, version: Some(report.version) }),
        Err(error) => MachineState::InstallFailed(error),
    }
}

impl Render for MachinesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let flags: Vec<_> = self.rows.iter().map(|row| self.build_flags(&row.host.alias, palette, cx)).collect();
        let rows: Vec<_> = self.rows.iter().zip(flags).map(|(row, flags)| row::render_machine(row, flags, cx)).collect();
        let is_local = *self.remote.read(cx).selected() == MachineChoice::Local;
        v_flex()
            .gap_0p5()
            .child(self.render_header(palette, cx))
            .child(row::render_local_machine((palette, is_local), cx))
            .children(rows)
    }
}
