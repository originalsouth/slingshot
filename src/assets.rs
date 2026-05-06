//! Asset loader. Mirrors the Python `general.load_image` behaviour: nearly
//! every sprite was loaded with colorkey=(0,0,0), so we convert black pixels
//! to fully transparent at load time.

use macroquad::prelude::*;

pub struct Assets {
    pub backdrop: Texture2D,
    pub red_ship: Texture2D,
    pub blue_ship: Texture2D,
    pub explosion: Texture2D,
    pub explosion_5: Texture2D,
    pub explosion_10: Texture2D,
    pub planets: [Texture2D; 8],
    pub menu_bg: Texture2D,
    pub box_tex: Texture2D,
    pub tick: Texture2D,
    pub tick_inactive: Texture2D,
    pub help: Texture2D,
    pub shot: Texture2D,
    pub font: Font,
}

impl Assets {
    pub async fn load() -> Result<Self, macroquad::Error> {
        // Sprites that used pygame colorkey=(0,0,0): convert black → alpha 0.
        let backdrop = load_texture("assets/backdrop.png").await?;
        backdrop.set_filter(FilterMode::Linear);

        let red_ship = load_keyed("assets/red_ship.png").await?;
        let blue_ship = load_keyed("assets/blue_ship.png").await?;
        let explosion = load_keyed("assets/explosion.png").await?;
        let explosion_5 = load_keyed("assets/explosion-5.png").await?;
        let explosion_10 = load_keyed("assets/explosion-10.png").await?;

        let mut planets: [Option<Texture2D>; 8] = Default::default();
        for i in 0..8 {
            let path = format!("assets/planet_{}.png", i + 1);
            planets[i] = Some(load_keyed(&path).await?);
        }
        let planets = planets.map(|p| p.unwrap());

        let menu_bg = load_keyed("assets/menu.png").await?;
        let box_tex = load_keyed("assets/box.png").await?;
        let tick = load_keyed("assets/tick.png").await?;
        let tick_inactive = load_keyed("assets/tick_inactive.png").await?;
        let help = load_keyed("assets/help.png").await?;
        let shot = load_keyed("assets/shot.png").await?;

        let font = load_ttf_font("assets/FreeSansBold.ttf").await?;

        Ok(Self {
            backdrop,
            red_ship,
            blue_ship,
            explosion,
            explosion_5,
            explosion_10,
            planets,
            menu_bg,
            box_tex,
            tick,
            tick_inactive,
            help,
            shot,
            font,
        })
    }
}

async fn load_keyed(path: &str) -> Result<Texture2D, macroquad::Error> {
    let mut img = load_image(path).await?;
    apply_colorkey_black(&mut img);
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest);
    Ok(tex)
}

/// Pygame's `set_colorkey((0,0,0))`: pure-black pixels become transparent.
fn apply_colorkey_black(img: &mut Image) {
    for px in img.bytes.chunks_mut(4) {
        if px[0] == 0 && px[1] == 0 && px[2] == 0 {
            px[3] = 0;
        }
    }
}
