//! Interns panel: add, edit and remove delegate models.

mod form;
mod rows;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Task, Window, div, prelude::FluentBuilder as _, px,
};

use crate::application::interns::{InternEntry, delete_at, list_at};
use crate::runtime;
use crate::state::app_state::{AppEvent, AppState};
use crate::ui::dialogs::{TextPrompt, confirm_destructive};
use crate::ui::theme::{self, Palette};
use form::{Saved, settings_file};
use rows::{InternRow, rows};

pub struct InternsPanel {
    app: Entity<AppState>,
    configs: Vec<InternEntry>,
    error: Option<String>,
    pending_reload: bool,
    _load: Option<Task<()>>,
    _form: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl InternsPanel {
    pub fn new(app: Entity<AppState>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.subscribe(&app, |panel, _, event: &AppEvent, cx| match event {
                AppEvent::SessionStarted { .. } => {
                    panel.pending_reload = false;
                    cx.notify();
                }
            }),
        ];
        let mut panel = Self {
            app,
            configs: Vec::new(),
            error: None,
            pending_reload: false,
            _load: None,
            _form: None,
            _subscriptions: subscriptions,
        };
        panel.load(cx);
        panel
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self._load = Some(cx.spawn(async move |this, cx| {
            let configs = runtime::blocking(|| list_at(&settings_file()?)).await;
            this.update(cx, |panel, cx| {
                match configs {
                    Ok(configs) => {
                        panel.configs = configs;
                        panel.error = None;
                    }
                    Err(error) => panel.error = Some(error),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.app.update(cx, |app, cx| app.refresh_interns(cx));
        self.load(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.pending_reload = true;
        self.refresh(cx);
    }

    fn edit(&mut self, draft: InternEntry, previous: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let form = form::open(self.app.clone(), draft, previous, window, cx);
        self._form = Some(cx.subscribe(&form, |panel, _, _: &Saved, cx| panel.changed(cx)));
    }

    fn delete(&mut self, name: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = runtime::blocking(move || delete_at(&settings_file()?, &name)).await;
            this.update(cx, |panel, cx| match result {
                Ok(()) => panel.changed(cx),
                Err(error) => {
                    panel.error = Some(error);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn reload_agent(&mut self, cx: &mut Context<Self>) {
        self.app.update(cx, |app, cx| {
            let Some(info) = app.info() else { return };
            let workspace = Some(info.workspace_path.clone());
            let provider = Some(info.current_provider.clone());
            app.open_workspace(workspace, provider, cx);
        });
    }

    fn render_row(&self, row: &InternRow, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let name = row.name.clone();
        let key_button = (!row.available && !row.key_env.is_empty()).then(|| {
            let app = self.app.clone();
            let provider = row.provider.clone();
            let key_env = row.key_env.clone();
            Button::new(SharedString::from(format!("intern-key-{name}")))
                .ghost()
                .xsmall()
                .icon(IconName::Key)
                .tooltip(format!("Set {key_env}"))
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
        let edit = {
            let (draft, previous) = row.draft();
            Button::new(SharedString::from(format!("intern-edit-{name}")))
                .ghost()
                .xsmall()
                .icon(IconName::Pencil)
                .tooltip("Edit")
                .on_click(cx.listener(move |panel, _, window, cx| {
                    panel.edit(draft.clone(), previous.clone(), window, cx)
                }))
        };
        let delete = row.config.is_some().then(|| {
            let name = name.clone();
            Button::new(SharedString::from(format!("intern-delete-{name}")))
                .ghost()
                .xsmall()
                .icon(IconName::Trash)
                .tooltip("Remove")
                .on_click(cx.listener(move |_, _, window, cx| {
                    let panel = cx.entity();
                    let name = name.clone();
                    confirm_destructive(
                        window,
                        cx,
                        &format!("Remove intern \"{name}\"?"),
                        "It will be removed from ~/.stynx/settings.json. Its API key stays in keys.json.",
                        "Remove",
                        move |cx| panel.update(cx, |panel, cx| panel.delete(name, cx)),
                    );
                }))
        });

        v_flex()
            .id(SharedString::from(format!("intern-{name}")))
            .gap_0p5()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .size(px(7.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(if row.available { palette.green } else { palette.orange }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(row.name.clone()),
                    )
                    .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.secondary).child(row.state()))
                    .children(key_button)
                    .child(edit)
                    .children(delete),
            )
            .child(
                div()
                    .pl(px(15.))
                    .truncate()
                    .text_xs()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(palette.secondary)
                    .child(format!("{} · {}", row.provider, row.model)),
            )
            .when(!row.description.is_empty(), |card| {
                card.child(div().pl(px(15.)).text_xs().text_color(palette.tertiary).child(row.description.clone()))
            })
            .into_any_element()
    }
}

impl Render for InternsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let rows = rows(self.app.read(cx).interns(), &self.configs);
        let cards: Vec<AnyElement> = rows.iter().map(|row| self.render_row(row, palette, cx)).collect();
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .gap_0p5()
                    .pl_3()
                    .pr_2()
                    .pt_2()
                    .pb_1()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.secondary)
                            .child("Interns"),
                    )
                    .child(
                        Button::new("interns-add")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .tooltip("Add Intern")
                            .on_click(cx.listener(|panel, _, window, cx| {
                                let draft = InternEntry { provider: "deepseek".into(), ..Default::default() };
                                panel.edit(draft, None, window, cx)
                            })),
                    )
                    .child(
                        Button::new("interns-refresh")
                            .ghost()
                            .xsmall()
                            .icon(IconName::RefreshCw)
                            .tooltip("Refresh")
                            .on_click(cx.listener(|panel, _, _, cx| panel.refresh(cx))),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(palette.tertiary)
                    .child("Interns are cheaper models the agent can delegate tasks to. They're saved in ~/.stynx/settings.json."),
            )
            .when(self.pending_reload, |panel| {
                panel.child(
                    v_flex()
                        .mx_3()
                        .mb_2()
                        .gap_1p5()
                        .px_2p5()
                        .py_2()
                        .rounded(px(10.))
                        .bg(palette.accent_soft)
                        .text_xs()
                        .child("Reload the agent to apply these changes.")
                        .child(
                            Button::new("interns-reload")
                                .xsmall()
                                .primary()
                                .label("Reload Agent")
                                .on_click(cx.listener(|panel, _, _, cx| panel.reload_agent(cx))),
                        ),
                )
            })
            .when_some(self.error.clone(), |panel, error| {
                panel.child(div().px_3().pb_2().text_xs().text_color(palette.red).child(error))
            })
            .child(
                v_flex()
                    .id("interns-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_1p5()
                    .pb_3()
                    .gap_0p5()
                    .children(cards)
                    .when(rows.is_empty(), |list| {
                        list.child(
                            div()
                                .px_2()
                                .py_2()
                                .text_sm()
                                .text_color(palette.tertiary)
                                .child("No interns yet. Add one to let the agent delegate work."),
                        )
                    }),
            )
    }
}
