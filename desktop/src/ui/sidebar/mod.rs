mod agent_settings;
mod machines;
mod reference_section;
mod workspace_sessions;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div, px,
};

use crate::state::app_state::{AppState, ModeChoice};
use machines::MachinesView;
use crate::state::chat::ChatState;
use crate::ui::theme::{self, Palette};

type Choices = Vec<SharedString>;
type SyncedInfo = (String, String, String, Vec<String>);

pub struct SidebarView {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    provider: Entity<SelectState<Choices>>,
    model: Entity<SelectState<Choices>>,
    mode: Entity<SelectState<Choices>>,
    model_input: Entity<InputState>,
    machines: Entity<MachinesView>,
    synced_info: Option<SyncedInfo>,
    _subscriptions: Vec<Subscription>,
}

impl SidebarView {
    pub fn new(
        app: Entity<AppState>,
        chat: Entity<ChatState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let provider = cx.new(|cx| SelectState::new(Choices::new(), None, window, cx));
        let model = cx.new(|cx| SelectState::new(Choices::new(), None, window, cx));
        let modes: Choices = ModeChoice::ALL.iter().map(|mode| mode.label().into()).collect();
        let mode = cx.new(|cx| SelectState::new(modes, Some(gpui_kit::component::IndexPath::new(0)), window, cx));
        let model_input = cx.new(|cx| InputState::new(window, cx).placeholder("model id"));
        let machines = cx.new(MachinesView::new);

        let subscriptions = vec![
            cx.observe_in(&app, window, |this, _, window, cx| this.sync(window, cx)),
            cx.subscribe_in(&provider, window, |this, _, event: &SelectEvent<Choices>, _, cx| {
                this.apply_provider_choice(event, cx)
            }),
            cx.subscribe_in(&model, window, |this, _, event: &SelectEvent<Choices>, _, cx| {
                this.apply_model_choice(event, cx)
            }),
            cx.subscribe_in(&mode, window, |this, _, event: &SelectEvent<Choices>, _, cx| {
                this.apply_mode_choice(event, cx)
            }),
            cx.subscribe_in(&model_input, window, |this, input, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let value = input.read(cx).value().to_string();
                    this.app.update(cx, |app, cx| app.set_model(&value, cx));
                }
            }),
        ];

        Self {
            app,
            chat,
            provider,
            model,
            mode,
            model_input,
            machines,
            synced_info: None,
            _subscriptions: subscriptions,
        }
    }

    fn apply_provider_choice(&self, event: &SelectEvent<Choices>, cx: &mut Context<Self>) {
        let SelectEvent::Confirm(Some(choice)) = event else { return };
        let current = self.app.read(cx).session_settings().map(|info| info.current_provider.clone());
        if current.as_deref() != Some(choice.as_ref()) {
            let choice = choice.to_string();
            self.app.update(cx, |app, cx| app.select_provider(choice, cx));
        }
    }

    fn apply_model_choice(&self, event: &SelectEvent<Choices>, cx: &mut Context<Self>) {
        if let SelectEvent::Confirm(Some(choice)) = event {
            let choice = choice.to_string();
            self.app.update(cx, |app, cx| app.set_model(&choice, cx));
        }
    }

    fn apply_mode_choice(&self, event: &SelectEvent<Choices>, cx: &mut Context<Self>) {
        let SelectEvent::Confirm(Some(choice)) = event else { return };
        if let Some(mode) = ModeChoice::ALL.into_iter().find(|mode| mode.label() == choice.as_ref()) {
            self.app.update(cx, |app, cx| app.set_mode(mode, cx));
        }
    }
}

impl Render for SidebarView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        v_flex()
            .id("sidebar")
            .size_full()
            .rounded(px(18.))
            .bg(palette.sidebar_bg)
            .border_1()
            .border_color(palette.panel_edge)
            .overflow_hidden()
            .child(
                v_flex()
                    .id("sidebar-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_2()
                    .py_3()
                    .gap_4()
                    .text_sm()
                    .child(self.render_workspaces(palette, cx))
                    .child(self.machines.clone())
                    .child(self.render_sessions(palette, cx))
                    .child(self.render_model_section(palette, cx))
                    .child(self.render_permission_section(palette, cx))
                    .child(self.render_references_section(palette, cx))
                    .child(self.render_interns_section(palette, cx)),
            )
    }
}

fn render_section(title: &'static str, palette: Palette) -> gpui_kit::Div {
    v_flex().gap_0p5().child(
        div()
            .px_2()
            .pb_1()
            .text_xs()
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(palette.secondary)
            .child(title),
    )
}

fn render_row(id: impl Into<gpui_kit::ElementId>, palette: Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    h_flex()
        .id(id)
        .gap_2()
        .px_2()
        .py_1()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(palette.hover))
}

fn render_field(label: &'static str, control: AnyElement, palette: Palette) -> impl IntoElement {
    v_flex()
        .gap_1()
        .px_2()
        .py_1()
        .child(div().text_xs().text_color(palette.secondary).child(label))
        .child(control)
}

fn render_stat_row(label: &'static str, value: String, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_2()
        .px_2()
        .py_0p5()
        .child(div().text_color(palette.secondary).child(label))
        .child(div().flex_1().text_right().truncate().child(value))
}

fn render_empty_note(text: &'static str, palette: Palette) -> impl IntoElement {
    div().px_2().py_1().text_xs().text_color(palette.tertiary).child(text)
}
