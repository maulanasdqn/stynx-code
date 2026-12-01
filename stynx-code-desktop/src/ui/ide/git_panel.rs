use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::application::git::ops;
use crate::domain::ide_git::GitEntry;
use crate::state::ide::{IdeState, name_of, parent_of};
use crate::ui::TooltipText as _;
use crate::ui::dialogs::confirm_destructive;
use crate::ui::theme::{self, Palette};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Conflicted,
    Staged,
    Unstaged,
}

/// Source Control: branch, commit box, and staged / unstaged changes.
pub struct GitPanel {
    ide: Entity<IdeState>,
    message: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
}

impl GitPanel {
    pub fn new(ide: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(2, 6).placeholder("Message (⌘↵ to commit)")
        });
        let subscriptions = vec![
            cx.observe(&ide, |_, _, cx| cx.notify()),
            cx.subscribe_in(&message, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { secondary: true, .. } => this.commit(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        Self { ide, message, _subscriptions: subscriptions }
    }

    fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.message.read(cx).value().trim().to_string();
        if text.is_empty() || self.ide.read(cx).git().staged.is_empty() {
            return;
        }
        self.message.update(cx, |message, cx| message.set_value("", window, cx));
        self.ide.update(cx, |ide, cx| {
            ide.git_action(move |root| ops::commit(root, &text), cx);
            ide.set_message("Committed", cx);
        });
    }

    fn stage(ide: &Entity<IdeState>, paths: Vec<String>, cx: &mut App) {
        ide.update(cx, |ide, cx| ide.git_action(move |root| ops::stage(root, &paths), cx));
    }

    fn unstage(ide: &Entity<IdeState>, paths: Vec<String>, cx: &mut App) {
        ide.update(cx, |ide, cx| ide.git_action(move |root| ops::unstage(root, &paths), cx));
    }

    fn discard(ide: Entity<IdeState>, paths: Vec<String>, window: &mut Window, cx: &mut App) {
        let label = match paths.as_slice() {
            [one] => format!("\"{}\"", name_of(one)),
            many => format!("{} files", many.len()),
        };
        confirm_destructive(
            window,
            cx,
            &format!("Discard changes in {label}?"),
            "Your uncommitted changes will be lost. Untracked files are deleted.",
            "Discard",
            move |cx| ide.update(cx, |ide, cx| ide.git_action(move |root| ops::discard(root, &paths), cx)),
        );
    }

    /// Workspace-relative path for a repo-relative `path`, when the file
    /// lies inside the workspace.
    fn workspace_path(prefix: &str, path: &str) -> Option<String> {
        if prefix.is_empty() {
            return Some(path.to_string());
        }
        path.strip_prefix(&format!("{prefix}/")).map(str::to_string)
    }

    fn render_row(&self, entry: &GitEntry, section: Section, prefix: &str, palette: Palette) -> AnyElement {
        let status = entry.status.chars().next().unwrap_or('M');
        let color = match status {
            'M' => palette.orange,
            'A' | '?' => palette.green,
            'D' | 'U' => palette.red,
            'R' => palette.accent,
            _ => palette.secondary,
        };
        let path = entry.path.clone();
        let workspace_path = Self::workspace_path(prefix, &path);
        let deleted = status == 'D';
        let title = match &entry.orig_path {
            Some(orig) => format!("{orig} → {path}"),
            None => path.clone(),
        };
        let ide = self.ide.clone();
        let show_path = path.clone();
        let show_workspace = workspace_path.clone();
        let mut actions = h_flex().gap_0p5();
        if let Some(open) = workspace_path.clone().filter(|_| !deleted) {
            let ide = ide.clone();
            actions = actions.child(
                Button::new(SharedString::from(format!("git-open-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::FileText)
                    .tooltip("Open File")
                    .on_click(move |_, window, cx| {
                        let open = open.clone();
                        ide.update(cx, |ide, cx| ide.open_file(open, window, cx))
                    }),
            );
        }
        if section == Section::Unstaged {
            let ide = ide.clone();
            let paths = vec![path.clone()];
            actions = actions.child(
                Button::new(SharedString::from(format!("git-discard-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Undo2)
                    .tooltip("Discard Changes")
                    .on_click(move |_, window, cx| Self::discard(ide.clone(), paths.clone(), window, cx)),
            );
        }
        {
            let ide = ide.clone();
            let paths = vec![path.clone()];
            actions = actions.child(if section == Section::Staged {
                Button::new(SharedString::from(format!("git-unstage-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Minus)
                    .tooltip("Unstage")
                    .on_click(move |_, _, cx| Self::unstage(&ide, paths.clone(), cx))
            } else {
                Button::new(SharedString::from(format!("git-stage-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip("Stage")
                    .on_click(move |_, _, cx| Self::stage(&ide, paths.clone(), cx))
            });
        }

        h_flex()
            .id(SharedString::from(format!("git-{section:?}-{path}", section = section as u8)))
            .gap_1p5()
            .pl_3()
            .pr_2()
            .py_0p5()
            .cursor_pointer()
            .hover(move |style| style.bg(palette.hover))
            .tooltip_text(title)
            .on_click(move |_, window, cx| {
                let conflicted = section == Section::Conflicted;
                if conflicted || deleted {
                    if let Some(open) = show_workspace.clone().filter(|_| !deleted) {
                        ide.update(cx, |ide, cx| ide.open_file(open, window, cx));
                    }
                    return;
                }
                let path = show_path.clone();
                ide.update(cx, |ide, cx| ide.open_diff(path, section == Section::Staged, cx));
            })
            .child(
                div()
                    .text_sm()
                    .truncate()
                    .when(deleted, |name| name.line_through())
                    .child(name_of(&path).to_string()),
            )
            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.tertiary).child(parent_of(&path).to_string()))
            .child(actions)
            .child(
                div()
                    .w(px(12.))
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(if status == '?' { "U".to_string() } else { status.to_string() }),
            )
            .into_any_element()
    }

    fn render_section(
        &self,
        section: Section,
        entries: &[GitEntry],
        prefix: &str,
        palette: Palette,
    ) -> impl IntoElement {
        let paths: Vec<String> = entries.iter().map(|entry| entry.path.clone()).collect();
        let title = match section {
            Section::Conflicted => "Merge Conflicts",
            Section::Staged => "Staged Changes",
            Section::Unstaged => "Changes",
        };
        let ide = self.ide.clone();
        let header = h_flex()
            .gap_2()
            .px_3()
            .pt_2()
            .pb_1()
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(palette.secondary).child(title))
            .child(
                div()
                    .px_1p5()
                    .rounded_full()
                    .bg(palette.hover)
                    .text_xs()
                    .text_color(palette.secondary)
                    .child(entries.len().to_string()),
            )
            .child(div().flex_1())
            .map(|header| match section {
                Section::Staged => {
                    let ide = ide.clone();
                    let paths = paths.clone();
                    header.child(
                        Button::new("git-unstage-all")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Minus)
                            .tooltip("Unstage All")
                            .on_click(move |_, _, cx| Self::unstage(&ide, paths.clone(), cx)),
                    )
                }
                Section::Unstaged => {
                    let (discard_ide, stage_ide) = (ide.clone(), ide.clone());
                    let (discard_paths, stage_paths) = (paths.clone(), paths.clone());
                    header
                        .child(
                            Button::new("git-discard-all")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Undo2)
                                .tooltip("Discard All")
                                .on_click(move |_, window, cx| {
                                    Self::discard(discard_ide.clone(), discard_paths.clone(), window, cx)
                                }),
                        )
                        .child(
                            Button::new("git-stage-all")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Plus)
                                .tooltip("Stage All")
                                .on_click(move |_, _, cx| Self::stage(&stage_ide, stage_paths.clone(), cx)),
                        )
                }
                Section::Conflicted => header,
            });
        v_flex()
            .child(header)
            .children(entries.iter().map(|entry| self.render_row(entry, section, prefix, palette)))
    }
}

impl Render for GitPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let ide = self.ide.read(cx);
        let status = ide.git().clone();
        let busy = ide.git_busy();
        let has_message = !self.message.read(cx).value().trim().is_empty();
        let can_commit = !busy && !status.staged.is_empty() && has_message;
        let staged_count = status.staged.len();

        let header = h_flex()
            .px_3()
            .pr_1()
            .h(px(36.))
            .border_b_1()
            .border_color(palette.separator)
            .child(div().flex_1().text_sm().font_weight(FontWeight::SEMIBOLD).child("Source Control"))
            .child({
                let ide = self.ide.clone();
                Button::new("git-refresh")
                    .ghost()
                    .xsmall()
                    .icon(IconName::RefreshCw)
                    .tooltip("Refresh")
                    .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.refresh_git(cx)))
            });

        if !status.is_repo {
            return v_flex().size_full().child(header).child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(palette.secondary)
                    .child("This workspace isn't a Git repository."),
            );
        }

        let branch = if status.detached {
            "detached HEAD".to_string()
        } else {
            status.branch.clone().unwrap_or_else(|| "no branch".into())
        };
        let sections = [
            (Section::Conflicted, &status.conflicted),
            (Section::Staged, &status.staged),
            (Section::Unstaged, &status.unstaged),
        ];
        let empty = sections.iter().all(|(_, entries)| entries.is_empty());

        v_flex()
            .size_full()
            .child(header)
            .child(
                h_flex()
                    .gap_1p5()
                    .px_3()
                    .pt_2()
                    .text_sm()
                    .child(Icon::new(IconName::GitBranch).xsmall().text_color(palette.secondary))
                    .child(div().flex_1().min_w_0().truncate().child(branch))
                    .when_some(status.ahead.filter(|n| *n > 0), |row, ahead| {
                        row.child(div().text_xs().text_color(palette.secondary).child(format!("↑{ahead}")))
                    })
                    .when_some(status.behind.filter(|n| *n > 0), |row, behind| {
                        row.child(div().text_xs().text_color(palette.secondary).child(format!("↓{behind}")))
                    }),
            )
            .child(
                v_flex()
                    .gap_2()
                    .p_2()
                    .child(Textarea::new(&self.message))
                    .child(
                        Button::new("git-commit")
                            .primary()
                            .small()
                            .w_full()
                            .loading(busy)
                            .disabled(!can_commit)
                            .label(if staged_count > 0 {
                                format!("Commit {staged_count} file{}", if staged_count == 1 { "" } else { "s" })
                            } else {
                                "Commit".to_string()
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))),
                    ),
            )
            .child(
                v_flex()
                    .id("git-changes")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .pb_2()
                    .when(empty, |list| {
                        list.child(div().px_3().py_2().text_sm().text_color(palette.secondary).child("No changes."))
                    })
                    .children(
                        sections
                            .into_iter()
                            .filter(|(_, entries)| !entries.is_empty())
                            .map(|(section, entries)| self.render_section(section, entries, &status.prefix, palette)),
                    ),
            )
    }
}
