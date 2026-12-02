use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::remote::RemoteState;
use crate::ui::theme;

const DIALOG_WIDTH: f32 = 480.;

pub fn open_add_workspace(remote: Entity<RemoteState>, machine: String, window: &mut Window, cx: &mut App) {
    let title = format!("Add a workspace on {machine}");
    let content = cx.new(|cx| AddWorkspaceDialog::new((remote, machine), window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.w(px(DIALOG_WIDTH)).title(title.clone()).child(content.clone())
    });
}

struct AddWorkspaceDialog {
    remote: Entity<RemoteState>,
    machine: String,
    folder: Entity<InputState>,
    error: Option<String>,
    is_busy: bool,
    _subscription: Subscription,
}

impl AddWorkspaceDialog {
    fn new(target: (Entity<RemoteState>, String), window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (remote, machine) = target;
        let folder = cx.new(|cx| InputState::new(window, cx).placeholder("~/projects/app"));
        let subscription = cx.subscribe_in(&folder, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.add(window, cx);
            }
        });
        folder.update(cx, |folder, cx| folder.focus(window, cx));
        Self { remote, machine, folder, error: None, is_busy: false, _subscription: subscription }
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.folder.read(cx).value().trim().to_string();
        if path.is_empty() || self.is_busy {
            return;
        }
        self.is_busy = true;
        self.error = None;
        cx.notify();
        let machine = self.machine.clone();
        let task = self.remote.update(cx, |remote, cx| remote.add_workspace(&machine, path, cx));
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |dialog, window, cx| {
                dialog.is_busy = false;
                match result {
                    Ok(()) => window.close_dialog(cx),
                    Err(message) => dialog.error = Some(message),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AddWorkspaceDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let note = format!("A folder on {}. Use an absolute path or a path that starts with ~/.", self.machine);
        v_flex()
            .gap_3()
            .child(Input::new(&self.folder))
            .child(div().text_xs().text_color(palette.secondary).child(note))
            .when_some(self.error.clone(), |column, error| {
                column.child(div().text_xs().text_color(palette.red).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("add-workspace-cancel")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("add-workspace-confirm")
                            .primary()
                            .label("Add workspace")
                            .loading(self.is_busy)
                            .disabled(self.is_busy)
                            .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
                    ),
            )
    }
}
