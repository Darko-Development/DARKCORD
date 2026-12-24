use gpui::{Context, Window};
use phoenix_host::AppHost;
use phoenix_model::Id;

pub trait PopoutHost: AppHost {
    fn lurk_guild(&mut self, guild: u64, cx: &mut Context<Self>);
    fn open_guild(&mut self, guild: Id, cx: &mut Context<Self>);
    fn open_nitro_upsell(&mut self, cx: &mut Context<Self>);
    fn load_sticker_packs(&mut self, cx: &mut Context<Self>);
    fn open_sticker_picker(&mut self, window: &mut Window, cx: &mut Context<Self>);
}
