use gpui::SharedString;
use phoenix_model::Id;

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub channel: Id,
    pub user: Id,
    pub sound: Option<Id>,
    pub sound_volume: f32,
    pub emoji_id: Option<Id>,
    pub emoji_name: Option<SharedString>,
    pub emoji_animated: bool,
    pub animation: Option<(u8, u32)>,
}
