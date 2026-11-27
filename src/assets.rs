//! Embedded processed RGBA anime art assets.

use crate::lore::CharacterId;

pub struct Sprite {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Sprite {
    fn from_png_bytes(bytes: &[u8]) -> Self {
        let img = image::load_from_memory(bytes)
            .expect("embedded PNG asset must decode")
            .to_rgba8();
        let (width, height) = img.dimensions();
        Self {
            width,
            height,
            rgba: img.into_raw(),
        }
    }
}

pub struct Assets {
    pub title_bg: Sprite,
    pub beka_portrait: Sprite,
    pub dvk_portrait: Sprite,
    pub beka_cutin: Sprite,
    pub dvk_cutin: Sprite,
}

impl Assets {
    pub fn load() -> Self {
        Self {
            title_bg: Sprite::from_png_bytes(include_bytes!("../assets/title_bg.png")),
            beka_portrait: Sprite::from_png_bytes(include_bytes!("../assets/beka_portrait.png")),
            dvk_portrait: Sprite::from_png_bytes(include_bytes!("../assets/dvk_portrait.png")),
            beka_cutin: Sprite::from_png_bytes(include_bytes!("../assets/beka_cutin.png")),
            dvk_cutin: Sprite::from_png_bytes(include_bytes!("../assets/dvk_cutin.png")),
        }
    }

    pub fn portrait(&self, ch: CharacterId) -> &Sprite {
        match ch {
            CharacterId::Beka => &self.beka_portrait,
            CharacterId::Dvk => &self.dvk_portrait,
        }
    }

    pub fn cutin(&self, ch: CharacterId) -> &Sprite {
        match ch {
            CharacterId::Beka => &self.beka_cutin,
            CharacterId::Dvk => &self.dvk_cutin,
        }
    }
}
