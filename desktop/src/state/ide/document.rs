use gpui_kit::component::diff::DiffState;
use gpui_kit::component::input::EditorState;
use gpui_kit::{Entity, Subscription};

pub struct Document {
    pub editor: Entity<EditorState>,
    pub fingerprint: String,
    pub disk_fingerprint: Option<String>,
    pub reloaded_text: Option<String>,
    pub version: i64,
    pub(super) _subscription: Subscription,
}

pub enum TabContent {
    Text(Document),
    Diff(Entity<DiffState>),
    Binary,
    Large,
}

pub struct Tab {
    pub key: String,
    pub path: String,
    pub name: String,
    pub content: TabContent,
    pub dirty: bool,
    pub conflict: bool,
}

impl Tab {
    pub fn document(&self) -> Option<&Document> {
        match &self.content {
            TabContent::Text(document) => Some(document),
            _ => None,
        }
    }
}
