use stynx_core::Conversation;

pub enum CommandAction {
    Output(String),
    ReplaceConversation(Conversation),
    SendToEngine(String, Vec<String>),
    Quit,
    Continue,
}
