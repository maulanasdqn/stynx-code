use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::app_state::{AppState, ModeChoice, last_component};
use crate::state::chat::ChatState;
use crate::ui::dialogs::{TextPrompt, confirm_destructive};
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};

type Choices = Vec<SharedString>;

/// The Chat-mode sidebar: workspaces, saved sessions, model and permission
/// settings, reference documents and the intern roster.
pub struct SidebarView {
    app: Entity<AppState>,
    chat: Entity<ChatState>,
    provider: Entity<SelectState<Choices>>,
    model: Entity<SelectState<Choices>>,
    mode: Entity<SelectState<Choices>>,
    model_input: Entity<InputState>,
    synced_info: Option<(String, String, String)>,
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

        let subscriptions = vec![
            cx.observe_in(&app, window, |this, _, window, cx| this.sync(window, cx)),
            cx.subscribe_in(&provider, window, |this, _, event: &SelectEvent<Choices>, _, cx| {
                let SelectEvent::Confirm(Some(choice)) = event else { return };
                let current = this.app.read(cx).info().map(|info| info.current_provider.clone());
                if current.as_deref() != Some(choice.as_ref()) {
                    let choice = choice.to_string();
                    this.app.update(cx, |app, cx| app.switch_provider(choice, cx));
                }
            }),
            cx.subscribe_in(&model, window, |this, _, event: &SelectEvent<Choices>, _, cx| {
                if let SelectEvent::Confirm(Some(choice)) = event {
                    let choice = choice.to_string();
                    this.app.update(cx, |app, cx| app.set_model(&choice, cx));
                }
            }),
            cx.subscribe_in(&mode, window, |this, _, event: &SelectEvent<Choices>, _, cx| {
                let SelectEvent::Confirm(Some(choice)) = event else { return };
                if let Some(mode) = ModeChoice::ALL.into_iter().find(|mode| mode.label() == choice.as_ref()) {
                    this.app.update(cx, |app, cx| app.set_mode(mode, cx));
                }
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
            synced_info: None,
            _subscriptions: subscriptions,
        }
    }

    /// Mirrors the session info into the select controls when it changes.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.read(cx);
        let mode_label: SharedString = app.mode().label().into();
        let Some(info) = app.info().cloned() else { return };
        let key = (info.current_provider.clone(), info.model_id.clone(), info.workspace_path.clone());
        self.mode.update(cx, |select, cx| select.set_selected_value(&mode_label, window, cx));
        if self.synced_info.as_ref() == Some(&key) {
            return;
        }
        self.synced_info = Some(key);

        let providers: Choices = info.main_providers.iter().map(|p| p.clone().into()).collect();
        let current: SharedString = info.current_provider.clone().into();
        self.provider.update(cx, |select, cx| {
            select.set_items(providers, window, cx);
            select.set_selected_value(&current, window, cx);
        });

        let presets = model_presets(&info.current_provider, &info.claude_models, &info.deepseek_models, &info.model_id);
        let model_id: SharedString = info.model_id.clone().into();
        self.model.update(cx, |select, cx| {
            select.set_items(presets, window, cx);
            select.set_selected_value(&model_id, window, cx);
        });
        self.model_input.update(cx, |input, cx| input.set_value(info.model_id.clone(), window, cx));
    }

    fn workspaces(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let current = app.workspace_path().map(str::to_string);
        let recents = app.recent_workspaces().to_vec();
        let rows = recents.into_iter().map(|path| {
            let is_current = current.as_deref() == Some(path.as_str());
            let open = {
                let app = self.app.clone();
                let path = path.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                    app.update(cx, |app, cx| app.open_workspace(Some(path.clone()), None, cx))
                }
            };
            let menu_app = self.app.clone();
            let menu_path = path.clone();
            row(SharedString::from(format!("ws-{path}")), palette)
                .tooltip_text(if is_current { format!("{path} · running") } else { path.clone() })
                .on_click(open)
                .child(
                    Icon::new(if is_current { IconName::FolderOpen } else { IconName::Folder })
                        .small()
                        .text_color(if is_current { palette.accent } else { palette.secondary }),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .when(is_current, |name| name.font_weight(gpui_kit::FontWeight::SEMIBOLD))
                        .child(last_component(&path).to_string()),
                )
                .when(is_current, |row| row.child(div().size(px(6.)).rounded_full().bg(palette.green)))
                .context_menu(move |menu, _, _| {
                    let open_app = menu_app.clone();
                    let open_path = menu_path.clone();
                    let remove_app = menu_app.clone();
                    let remove_path = menu_path.clone();
                    menu.item(PopupMenuItem::new("Open").on_click(move |_, _, cx| {
                        open_app.update(cx, |app, cx| app.open_workspace(Some(open_path.clone()), None, cx))
                    }))
                    .item(PopupMenuItem::new("Remove from list").on_click(move |_, window, cx| {
                        let app = remove_app.clone();
                        let path = remove_path.clone();
                        confirm_destructive(
                            window,
                            cx,
                            &format!("Remove \"{}\" from workspace list?", last_component(&path)),
                            "This only removes it from the list. The folder on disk is not deleted.",
                            "Remove",
                            move |cx| app.update(cx, |app, cx| app.forget_workspace(&path, cx)),
                        );
                    }))
                })
                .into_any_element()
        });
        let add = {
            let app = self.app.clone();
            row("ws-add", palette)
                .on_click(move |_, _, cx| app.update(cx, |app, cx| app.choose_workspace(cx)))
                .child(Icon::new(IconName::FolderPlus).small().text_color(palette.accent))
                .child("Add workspace")
        };
        section("Workspace", palette).children(rows).child(add)
    }

    fn sessions(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let streaming = self.chat.read(cx).is_streaming();
        let sessions = self.app.read(cx).sessions().to_vec();
        let new = {
            let chat = self.chat.clone();
            row("session-new", palette)
                .when(!streaming, |row| {
                    row.on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.start_new_session(cx)))
                })
                .when(streaming, |row| row.opacity(0.5))
                .child(Icon::new(IconName::MessageSquarePlus).small().text_color(palette.accent))
                .child("New conversation")
        };
        let rows = sessions.iter().map(|summary| {
            let open_chat = self.chat.clone();
            let open_id = summary.id.clone();
            let menu_chat = self.chat.clone();
            let menu_app = self.app.clone();
            let menu_id = summary.id.clone();
            let title = if summary.title.is_empty() { "Untitled".to_string() } else { summary.title.clone() };
            row(SharedString::from(format!("session-{}", summary.id)), palette)
                .on_click(move |_, _, cx| {
                    let id = open_id.clone();
                    open_chat.update(cx, |chat, cx| chat.open_session(id, cx))
                })
                .child(Icon::new(IconName::MessagesSquare).small().text_color(palette.secondary))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(title))
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette.secondary)
                                .child(format!("{} messages", summary.message_count)),
                        ),
                )
                .context_menu(move |menu, _, _| {
                    let open_chat = menu_chat.clone();
                    let open_id = menu_id.clone();
                    let delete_app = menu_app.clone();
                    let delete_id = menu_id.clone();
                    menu.item(PopupMenuItem::new("Open").on_click(move |_, _, cx| {
                        let id = open_id.clone();
                        open_chat.update(cx, |chat, cx| chat.open_session(id, cx))
                    }))
                    .item(PopupMenuItem::new("Delete").danger().on_click(move |_, _, cx| {
                        let id = delete_id.clone();
                        delete_app.update(cx, |app, cx| app.delete_session(id, cx))
                    }))
                })
                .into_any_element()
        });
        section("Sessions", palette)
            .child(new)
            .children(rows)
            .when(sessions.is_empty(), |section| section.child(empty_note("No saved sessions", palette)))
    }

    fn model_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let streaming = self.chat.read(cx).is_streaming();
        let (input_tokens, output_tokens) = self.chat.read(cx).tokens();
        let has_presets = app
            .info()
            .is_some_and(|info| matches!(info.current_provider.as_str(), "claude" | "deepseek"));
        section("Model", palette)
            .when(app.info().is_some(), |section| {
                section
                    .child(field(
                        "Main agent",
                        Select::new(&self.provider).small().disabled(streaming).into_any_element(),
                        palette,
                    ))
                    .child(field(
                        "Model",
                        if has_presets {
                            Select::new(&self.model).small().into_any_element()
                        } else {
                            Input::new(&self.model_input).small().into_any_element()
                        },
                        palette,
                    ))
            })
            .child(stat_row("Status", app.status().to_string(), palette))
            .child(stat_row("Tokens", format!("in {input_tokens} · out {output_tokens}"), palette))
    }

    fn permission_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let thinking = self.app.read(cx).thinking();
        let app = self.app.clone();
        section("Permission", palette)
            .child(field("Mode", Select::new(&self.mode).small().into_any_element(), palette))
            .child(
                div().px_2().py_1().child(
                    Switch::new("thinking")
                        .small()
                        .label("Thinking")
                        .checked(thinking)
                        .on_change(move |checked, _, cx| {
                            let checked = *checked;
                            app.update(cx, |app, cx| app.set_thinking(checked, cx))
                        }),
                ),
            )
    }

    fn references_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let docs = self.chat.read(cx).references().to_vec();
        let add = {
            let chat = self.chat.clone();
            row("ref-add", palette)
                .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.pick_references(cx)))
                .child(Icon::new(IconName::FilePlus).small().text_color(palette.accent))
                .child("Add reference")
        };
        let rows = docs.iter().map(|doc| {
            let chat = self.chat.clone();
            let id = doc.id;
            let has_text = !doc.text.is_empty();
            h_flex()
                .id(SharedString::from(format!("ref-{id}")))
                .gap_2()
                .px_2()
                .py_1()
                .rounded(px(8.))
                .tooltip_text(doc.path.clone())
                .child(Icon::new(reference_icon(&doc.name)).small().text_color(if has_text {
                    palette.accent
                } else {
                    palette.secondary
                }))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(doc.name.clone()))
                        .child(div().text_xs().text_color(palette.secondary).child(if has_text {
                            "reference"
                        } else {
                            "no text extracted"
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("ref-remove-{id}")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::CircleX)
                        .tooltip("Remove")
                        .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.remove_reference(id, cx))),
                )
                .into_any_element()
        });
        section("References", palette)
            .child(add)
            .children(rows)
            .when(docs.is_empty(), |section| section.child(empty_note("No reference documents", palette)))
    }

    fn interns_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let interns = self.app.read(cx).interns().to_vec();
        let rows = interns.iter().map(|intern| {
            let key_button = (!intern.available).then(|| {
                let app = self.app.clone();
                let provider = intern.provider.clone();
                let key_env = intern.key_env.clone();
                Button::new(SharedString::from(format!("intern-key-{}", intern.name)))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Key)
                    .tooltip(format!("Set {}", intern.key_env))
                    .on_click(move |_, window, cx| {
                        let app = app.clone();
                        let env = key_env.clone();
                        TextPrompt::new(format!("API key · {provider}"))
                            .hint(format!("Stored to ~/.stynx/keys.json and exported as {key_env}"))
                            .placeholder("Paste API key…")
                            .masked()
                            .open(window, cx, move |value, _, cx| {
                                let env = env.clone();
                                app.update(cx, |app, cx| app.save_intern_key(env, value, cx))
                            });
                    })
            });
            h_flex()
                .items_start()
                .gap_2()
                .px_2()
                .py_1()
                .child(
                    Icon::new(if intern.available { IconName::UserCheck } else { IconName::UserX })
                        .small()
                        .mt(px(2.))
                        .text_color(if intern.available { palette.green } else { palette.secondary }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            h_flex()
                                .gap_2()
                                .child(div().font_family(cx.theme().mono_font_family.clone()).text_sm().child(intern.name.clone()))
                                .when(intern.available, |head| {
                                    head.child(div().text_xs().text_color(palette.green).child("ready"))
                                })
                                .children(key_button),
                        )
                        .when(!intern.description.is_empty(), |column| {
                            column.child(div().text_xs().text_color(palette.secondary).child(intern.description.clone()))
                        })
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette.tertiary)
                                .child(format!("{} · {}", intern.provider, intern.model)),
                        ),
                )
                .into_any_element()
        });
        section("Interns", palette)
            .children(rows)
            .when(interns.is_empty(), |section| section.child(empty_note("No interns configured", palette)))
    }
}

impl Render for SidebarView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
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
                    .child(self.workspaces(palette, cx))
                    .child(self.sessions(palette, cx))
                    .child(self.model_section(palette, cx))
                    .child(self.permission_section(palette, cx))
                    .child(self.references_section(palette, cx))
                    .child(self.interns_section(palette, cx)),
            )
    }
}

fn model_presets(provider: &str, claude: &[String], deepseek: &[String], current: &str) -> Choices {
    let base = match provider {
        "claude" => claude,
        "deepseek" => deepseek,
        _ => &[],
    };
    let mut presets: Choices = base.iter().map(|id| id.clone().into()).collect();
    if !current.is_empty() && !base.iter().any(|id| id == current) {
        presets.insert(0, current.to_string().into());
    }
    presets
}

fn reference_icon(name: &str) -> IconName {
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "pdf" => IconName::FileText,
        "md" | "txt" => IconName::FileType,
        "doc" | "docx" => IconName::FileText,
        _ => IconName::File,
    }
}

fn section(title: &'static str, palette: Palette) -> gpui_kit::Div {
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

fn row(id: impl Into<gpui_kit::ElementId>, palette: Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    h_flex()
        .id(id)
        .gap_2()
        .px_2()
        .py_1()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(palette.hover))
}

fn field(label: &'static str, control: AnyElement, palette: Palette) -> impl IntoElement {
    v_flex()
        .gap_1()
        .px_2()
        .py_1()
        .child(div().text_xs().text_color(palette.secondary).child(label))
        .child(control)
}

fn stat_row(label: &'static str, value: String, palette: Palette) -> impl IntoElement {
    h_flex()
        .gap_2()
        .px_2()
        .py_0p5()
        .child(div().text_color(palette.secondary).child(label))
        .child(div().flex_1().text_right().truncate().child(value))
}

fn empty_note(text: &'static str, palette: Palette) -> impl IntoElement {
    div().px_2().py_1().text_xs().text_color(palette.tertiary).child(text)
}

