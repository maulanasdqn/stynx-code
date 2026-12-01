mod actions;
mod badges;
mod view;

use gpui_kit::{App, Context, Entity, Subscription, UniformListScrollHandle};

use crate::state::ide::IdeState;

const ROW_HEIGHT: f32 = 24.;
const INDENT: f32 = 14.;

#[derive(Clone)]
struct Row {
    path: String,
    name: String,
    is_dir: bool,
    depth: usize,
    open: bool,
}

pub struct Explorer {
    ide: Entity<IdeState>,
    scroll: UniformListScrollHandle,
    _subscription: Subscription,
}

impl Explorer {
    pub fn new(ide: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&ide, |_, _, cx| cx.notify());
        Self { ide, scroll: UniformListScrollHandle::new(), _subscription: subscription }
    }

    fn flatten_tree(&self, cx: &App) -> Vec<Row> {
        fn walk(ide: &IdeState, dir: &str, depth: usize, rows: &mut Vec<Row>) {
            let Some(children) = ide.find_children(dir) else { return };
            for node in children {
                let open = node.is_dir && ide.is_expanded(&node.path);
                rows.push(Row { path: node.path.clone(), name: node.name.clone(), is_dir: node.is_dir, depth, open });
                if open {
                    walk(ide, &node.path, depth + 1, rows);
                }
            }
        }
        let mut rows = Vec::new();
        walk(self.ide.read(cx), "", 0, &mut rows);
        rows
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.ide.update(cx, |ide, cx| {
            let dirs: Vec<String> = std::iter::once(String::new())
                .chain(list_loaded_dirs(ide))
                .collect();
            for dir in dirs {
                ide.load_dir(dir, cx);
            }
            ide.refresh_git(cx);
        });
    }
}

fn list_loaded_dirs(ide: &IdeState) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut queue = vec![String::new()];
    while let Some(dir) = queue.pop() {
        if let Some(children) = ide.find_children(&dir) {
            for node in children.iter().filter(|node| node.is_dir && ide.find_children(&node.path).is_some()) {
                dirs.push(node.path.clone());
                queue.push(node.path.clone());
            }
        }
    }
    dirs
}
