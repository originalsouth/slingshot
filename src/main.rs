use macroquad::prelude::*;

mod assets;
mod game;
mod input;
mod menu;
mod missile;
mod particle;
mod persistence;
mod planet;
mod player;
mod settings;

use assets::Assets;
use game::Game;

fn window_conf() -> Conf {
    Conf {
        window_title: "Slingshot".to_owned(),
        window_width: 800,
        window_height: 600,
        fullscreen: false,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Show a loading screen for a couple of frames so users know something's
    // happening while textures decode. The default font is bitmap so we use
    // ASCII-only text.
    for _ in 0..2 {
        clear_background(Color::from_rgba(20, 20, 40, 255));
        draw_text("Loading...", 320.0, 300.0, 32.0, WHITE);
        next_frame().await;
    }

    let assets = match Assets::load().await {
        Ok(a) => a,
        Err(e) => {
            loop {
                clear_background(Color::from_rgba(80, 0, 0, 255));
                draw_text(
                    &format!("Asset load failed: {:?}", e),
                    20.0,
                    40.0,
                    20.0,
                    WHITE,
                );
                next_frame().await;
            }
        }
    };

    // Seed quad_rand from wall-clock time so the first map is not identical
    // across runs. miniquad::date::now() returns Unix-epoch seconds and works
    // on both native and wasm32-unknown-unknown targets.
    quad_rand::srand(miniquad::date::now().to_bits());

    let mut game = Game::new(assets);
    while !game.quit {
        let dt = get_frame_time();
        game.update(dt);
        game.draw();
        next_frame().await;
    }

    // After quit: idle on a "thanks for playing" screen.
    loop {
        clear_background(BLACK);
        draw_text("Thanks for playing!", 280.0, 290.0, 28.0, WHITE);
        next_frame().await;
    }
}
