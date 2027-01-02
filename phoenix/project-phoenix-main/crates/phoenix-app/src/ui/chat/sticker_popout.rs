pub use phoenix_chat_ui::sticker_popout::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::chat::emoji_popout::parse_guild;
    use crate::{media::StickerFormat, model::Id};

    #[test]
    fn demo_sticker_is_a_guild_sticker() {
        let id = crate::mock_showcase::WUMPUS_WAVE;
        let i = parse_info(&crate::mock_showcase::sticker_json(id, false)).unwrap();
        assert_eq!(
            (i.pack, i.data.guild, i.data.format),
            (None, Some(Id(9002)), StickerFormat::Lottie)
        );
        let g = parse_guild(&crate::mock_showcase::sticker_json(id, true)).unwrap();
        assert_eq!(g.name.as_ref(), "Secret Garden");
    }
}
