use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Block;

use crate::tui::layout::MainLayout;
use crate::tui::layout::main_layout::LayoutResult;
use crate::tui::state::{AppState, ModalKind};
use crate::tui::theme;
use crate::tui::widgets::delegate_bar::DelegateBar;
use crate::tui::widgets::diff_panel::DiffPanel;
use crate::tui::widgets::context_panel::render_panel_lines;
use crate::tui::widgets::{ContextPanel, DialogSelect, DetailsDialog, InputBox, InputDialog, MessageList, PermissionDialog, SlashPopover, StatusLine, SummaryBar, ThinkingPanel, ToastStack};

pub struct Renderer;

impl Renderer {
    pub fn render(frame: &mut Frame, state: &mut AppState) {
        let full = frame.area();
        frame.render_widget(
            Block::default().style(Style::default().bg(theme::get_background())),
            full,
        );

        let summary_items: Option<Vec<(String, bool)>> = state.last_summary.clone();
        let layout = Self::build_layout(full, state);

        Self::render_side_panels(frame, state, &layout);
        Self::render_conversation(frame, state, &layout);
        if let (Some(summary_area), Some(items)) = (layout.summary, summary_items) {
            frame.render_widget(SummaryBar::new(&items), summary_area);
        }
        Self::render_input(frame, state, &layout);

        frame.render_widget(ToastStack::new(&state.toasts), full);

        Self::render_modal(frame, state, layout.messages);
    }

    fn count_thinking_lines(state: &AppState) -> usize {
        if state.is_streaming && !state.live_thinking.trim().is_empty() {
            state
                .live_thinking
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count()
        } else {
            0
        }
    }

    fn build_layout(full: Rect, state: &AppState) -> LayoutResult {
        let thinking_lines = Self::count_thinking_lines(state);

        let delegate_lines = DelegateBar::count_lines(&state.sub_agents);
        let has_summary = state.last_summary.is_some();
        MainLayout::split(
            full,
            crate::tui::widgets::input_wrap::count_visual_lines(
                &state.input.buffer,
                MainLayout::compute_input_text_width(full),
            ),
            thinking_lines,
            delegate_lines,
            has_summary,
            render_panel_lines(state, usize::from(MainLayout::TOOL_HISTORY_WIDTH)).len(),
        )
    }

    fn render_side_panels(frame: &mut Frame, state: &mut AppState, layout: &LayoutResult) {
        if let Some(area) = layout.diff {
            frame.render_widget(DiffPanel::new(state), area);
        }
        if let Some(info_area) = layout.tool_info {
            frame.render_widget(ContextPanel { state }, info_area);
        }
    }

    fn render_conversation(frame: &mut Frame, state: &mut AppState, layout: &LayoutResult) {
        frame.render_widget(
            MessageList::new(&mut state.conversation, state.spinner_frame)
                .with_tool_details(state.tool_details)
                .with_thinking_active(state.is_streaming && !state.live_thinking.trim().is_empty()),
            layout.messages,
        );
        if let Some(thinking_area) = layout.thinking {
            frame.render_widget(
                ThinkingPanel::new(&state.live_thinking, state.spinner_frame),
                thinking_area,
            );
        }
        if let Some(delegate_area) = layout.delegate {
            frame.render_widget(
                DelegateBar::new(&state.sub_agents, state.spinner_frame),
                delegate_area,
            );
        }
    }

    fn render_input(frame: &mut Frame, state: &AppState, layout: &LayoutResult) {
        let full = frame.area();
        frame.render_widget(InputBox::new(&state.input, !state.is_streaming), layout.input);
        if !state.input.slash_matches.is_empty() {
            frame.render_widget(SlashPopover::new(&state.input, layout.input), full);
        }
        if let Some(footer_area) = layout.footer {
            frame.render_widget(StatusLine { state }, footer_area);
        }
    }

    fn build_permission_area(chat: Rect, full: Rect) -> Rect {
        Rect {
            x: chat.x,
            y: full.y,
            width: chat.width,
            height: full.height,
        }
    }

    fn render_modal(frame: &mut Frame, state: &AppState, chat: Rect) {
        let full = frame.area();
        match &state.modal.active {
            Some(ModalKind::Permission { tool_name, description, choice }) => {
                let dialog_area = Self::build_permission_area(chat, full);
                frame.render_widget(
                    PermissionDialog::new(tool_name, description, *choice),
                    dialog_area,
                );
            }
            Some(ModalKind::Select {
                title,
                query,
                options,
                selected,
                current_value,
                footer_hint,
                ..
            }) => {
                frame.render_widget(
                    DialogSelect::new(title, query, options, *selected)
                        .with_current(current_value.as_deref())
                        .with_footer(footer_hint.as_deref()),
                    full,
                );
            }
            Some(ModalKind::Details { title, rows }) => {
                frame.render_widget(DetailsDialog::new(title, rows), full);
            }
            Some(ModalKind::Input { title, prompt, buffer, .. }) => {
                frame.render_widget(InputDialog::new(title, prompt, buffer), full);
            }
            Some(ModalKind::Question(qa)) => {
                frame.render_widget(crate::tui::widgets::question_dialog::QuestionDialog { qa }, full);
            }
            Some(ModalKind::QuitConfirm) => {}
            None => {}
        }
    }
}

impl Default for Renderer {
    fn default() -> Self { Self }
}
