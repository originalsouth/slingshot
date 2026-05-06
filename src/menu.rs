//! Port of `src/slingshot/menu.py`. Five flavours of menu (Standard, Numeric,
//! Confirm, Welcome, Help) all live in one `Menu` struct via a kind tag.

use macroquad::prelude::*;
include!(concat!(env!("OUT_DIR"), "/version.rs"));

use crate::assets::Assets;
use crate::settings::{MENU_FONT_SIZE, MENU_LINEFEED, VERSION};

// Standard panel geometry (used by Standard/Numeric/Confirm). Centred at
// (MENU_CX, MENU_CY) in the 800x600 source coords.
const STD_PANEL_W: f32 = 350.0;
const STD_PANEL_H: f32 = 500.0;
const MENU_CX: f32 = 399.0;
const MENU_CY: f32 = 299.0;

/// Result of hit-testing a click position against a menu - driven by
/// `Menu::hit_test`, dispatched in `game::handle_menu_input`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    None,
    /// Standard / Confirm: row index to select+activate.
    Item(usize),
    /// Numeric: − pressed.
    NumDec,
    /// Numeric: + pressed.
    NumInc,
    /// Numeric: OK pressed.
    NumConfirm,
    /// Welcome / Help: any click activates.
    Splash,
}

fn point_in_rect(p: Vec2, x: f32, y: f32, w: f32, h: f32) -> bool {
    p.x >= x && p.x <= x + w && p.y >= y && p.y <= y + h
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    /// Title + items list. Possibly with copyright footer.
    Standard,
    /// Single integer with min/max/step. Up/down adjusts.
    Numeric,
    /// Yes/No prompt with up to three lines of title text.
    Confirm,
    /// Splash screen, advances on Space/Return.
    Welcome,
    /// help.png, single press dismisses.
    Help,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub label: String,
    pub is_toggle: bool,
    pub value: bool,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct Menu {
    pub kind: MenuKind,
    pub title_lines: Vec<String>,
    pub items: Vec<MenuItem>,
    pub selected: usize,
    /// Last value returned by `select`. For standard menus this is the
    /// label of the chosen item. For numeric, the integer as string. For
    /// confirm, "Yes"/"No". For welcome, "Start". For help, "Back".
    pub choice: Option<String>,
    pub show_copyright: bool,

    // Animation counter for the cycling-blue selected highlight.
    pub anim_count: i32,
    pub anim_inc: i32,

    // Numeric-only state.
    pub num_value: i32,
    pub num_step: i32,
    pub num_min: i32,
    pub num_max: i32,
    pub num_infinity_label: String,
}

impl Menu {
    pub fn standard(title: &str, copyright: bool) -> Self {
        Self::base(MenuKind::Standard, vec![title.to_string()], copyright)
    }

    pub fn numeric(title: &str, init: i32, step: i32, max: i32, min: i32, infinity: &str) -> Self {
        let mut m = Self::base(MenuKind::Numeric, vec![title.to_string()], false);
        m.num_value = init;
        m.num_step = step;
        m.num_min = min;
        m.num_max = max;
        m.num_infinity_label = infinity.to_string();
        m
    }

    pub fn confirm(lines: &[&str]) -> Self {
        let lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        let mut m = Self::base(MenuKind::Confirm, lines, false);
        m.add("Yes");
        m.add("No");
        m
    }

    pub fn welcome() -> Self {
        Self::base(MenuKind::Welcome, vec!["".into()], false)
    }

    pub fn help() -> Self {
        Self::base(MenuKind::Help, vec!["".into()], false)
    }

    fn base(kind: MenuKind, title_lines: Vec<String>, show_copyright: bool) -> Self {
        Self {
            kind,
            title_lines,
            items: Vec::new(),
            selected: 0,
            choice: None,
            show_copyright,
            anim_count: 0,
            anim_inc: 15,
            num_value: 0,
            num_step: 1,
            num_min: 0,
            num_max: 1,
            num_infinity_label: "0".into(),
        }
    }

    pub fn add(&mut self, label: &str) {
        self.items.push(MenuItem {
            label: label.to_string(),
            is_toggle: false,
            value: false,
            active: true,
        });
    }

    pub fn add_option(&mut self, label: &str, value: bool, active: bool) {
        self.items.push(MenuItem {
            label: label.to_string(),
            is_toggle: true,
            value,
            active,
        });
    }

    pub fn set_option_active(&mut self, label: &str, active: bool) {
        for i in &mut self.items {
            if i.label == label {
                i.active = active;
            }
        }
    }

    /// Whether to dim the underlying scene when this menu is shown.
    pub fn dim_bg(&self) -> bool {
        // Pygame's Help has dim=False (menu.py:174 - second arg). Welcome
        // is dim=True (default). Everything else is dim=True.
        self.kind != MenuKind::Help
    }

    pub fn up(&mut self) {
        match self.kind {
            MenuKind::Numeric => {
                self.num_value = (self.num_value + self.num_step).min(self.num_max);
            }
            MenuKind::Welcome | MenuKind::Help => {}
            _ => self.move_selected(-1),
        }
    }

    pub fn down(&mut self) {
        match self.kind {
            MenuKind::Numeric => {
                self.num_value = (self.num_value - self.num_step).max(self.num_min);
            }
            MenuKind::Welcome | MenuKind::Help => {}
            _ => self.move_selected(1),
        }
    }

    pub fn left(&mut self) {
        self.up();
    }
    pub fn right(&mut self) {
        self.down();
    }

    fn move_selected(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }
        let n = self.items.len() as i32;
        // Skip inactive items.
        for _ in 0..n {
            let new = (self.selected as i32 + delta).rem_euclid(n) as usize;
            self.selected = new;
            if self.items[self.selected].active {
                return;
            }
            // else continue stepping in the same direction
            self.selected =
                (self.selected as i32 + (delta - delta.signum())).rem_euclid(n) as usize;
        }
    }

    /// User pressed Space/Enter. Captures the choice string.
    pub fn select(&mut self) {
        match self.kind {
            MenuKind::Standard | MenuKind::Confirm => {
                if let Some(item) = self.items.get_mut(self.selected) {
                    if item.is_toggle {
                        item.value = !item.value;
                    }
                    self.choice = Some(item.label.clone());
                }
            }
            MenuKind::Numeric => {
                self.choice = Some(self.num_value.to_string());
            }
            MenuKind::Welcome => {
                self.choice = Some("Start".into());
            }
            MenuKind::Help => {
                self.choice = Some("Back".into());
            }
        }
    }

    /// Drain the captured choice (if any). Same shape as `Menu.get_choice`
    /// in pygame: returns once, then resets.
    pub fn take_choice(&mut self) -> Option<String> {
        self.choice.take()
    }

    /// Render the menu centred at (399, 299) in the source coords.
    pub fn draw(&mut self, assets: &Assets) {
        match self.kind {
            MenuKind::Welcome => self.draw_welcome(assets),
            MenuKind::Help => self.draw_help(assets),
            MenuKind::Confirm => self.draw_confirm(assets),
            MenuKind::Numeric => self.draw_numeric(assets),
            MenuKind::Standard => self.draw_standard(assets),
        }

        // Animation tick (menu.py:164-167). Only the standard/confirm
        // colour cycle uses it but it's cheap enough to always update.
        self.anim_count += self.anim_inc;
        if self.anim_count > 255 || self.anim_count < 0 {
            self.anim_inc *= -1;
            self.anim_count += 2 * self.anim_inc;
        }
    }

    fn draw_panel_bg(&self, assets: &Assets, w: f32, h: f32, x: f32, y: f32) {
        draw_texture_ex(
            &assets.menu_bg,
            x,
            y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                ..Default::default()
            },
        );
    }

    fn draw_text_centered(&self, assets: &Assets, text: &str, cx: f32, top_y: f32, size: u16) {
        let dims = measure_text(text, Some(&assets.font), size, 1.0);
        draw_text_ex(
            text,
            cx - dims.width / 2.0,
            top_y + dims.offset_y,
            TextParams {
                font: Some(&assets.font),
                font_size: size,
                color: WHITE,
                ..Default::default()
            },
        );
    }

    /// Top-left + size of the standard 350×500 panel (Standard/Numeric/Confirm).
    fn panel_rect(&self) -> (f32, f32, f32, f32) {
        let x = MENU_CX - STD_PANEL_W / 2.0;
        let y = MENU_CY - STD_PANEL_H / 2.0;
        (x, y, STD_PANEL_W, STD_PANEL_H)
    }

    /// Top-y of the i'th item row in a Standard menu.
    fn std_row_y(&self, i: usize) -> f32 {
        let (_, py, _, _) = self.panel_rect();
        py + 2.5 * MENU_LINEFEED + (i as f32) * MENU_LINEFEED
    }

    /// Top-y of the Yes/No row in a Confirm menu. Mirrors the offset logic
    /// in `draw_confirm` so hit_test can't drift from rendering.
    fn confirm_row_y(&self) -> f32 {
        let (_, py, _, _) = self.panel_rect();
        let mut offset = 0.0;
        for (i, line) in self.title_lines.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            if i > 0 {
                offset += MENU_LINEFEED;
            } else {
                offset = MENU_LINEFEED;
            }
        }
        py + 3.0 * MENU_LINEFEED + offset
    }

    /// Numeric-menu button rects, in order [dec, inc, ok], each (x, y, w, h).
    fn numeric_buttons(&self) -> [(f32, f32, f32, f32); 3] {
        let (px, py, pw, _) = self.panel_rect();
        let cx = px + pw / 2.0;
        // Vertical centre of the value row matches draw_numeric's top_y + ~13.
        let value_cy = py + 2.5 * MENU_LINEFEED + (MENU_FONT_SIZE as f32) / 2.0;
        let bw = 56.0;
        let bh = 56.0;
        let dec = (cx - 90.0 - bw / 2.0, value_cy - bh / 2.0, bw, bh);
        let inc = (cx + 90.0 - bw / 2.0, value_cy - bh / 2.0, bw, bh);
        let ok_w = 120.0;
        let ok_h = 40.0;
        let ok = (cx - ok_w / 2.0, value_cy + bh / 2.0 + 24.0, ok_w, ok_h);
        [dec, inc, ok]
    }

    /// Map a click position to a menu action. See `MenuHit`.
    pub fn hit_test(&self, p: Vec2) -> MenuHit {
        match self.kind {
            MenuKind::Welcome | MenuKind::Help => MenuHit::Splash,
            MenuKind::Standard => {
                let (px, _, pw, _) = self.panel_rect();
                for (i, item) in self.items.iter().enumerate() {
                    if !item.active {
                        continue;
                    }
                    let row_y = self.std_row_y(i);
                    if point_in_rect(p, px, row_y - 6.0, pw, MENU_LINEFEED) {
                        return MenuHit::Item(i);
                    }
                }
                MenuHit::None
            }
            MenuKind::Confirm => {
                let (px, py, pw, ph) = self.panel_rect();
                if !point_in_rect(p, px, py, pw, ph) {
                    return MenuHit::None;
                }
                // Anywhere from the actual Yes/No row down to the panel bottom
                // splits left = Yes (item 0), right = No (item 1). Above the
                // row is the title block, non-interactive.
                let row_y = self.confirm_row_y();
                if p.y < row_y - 8.0 {
                    return MenuHit::None;
                }
                let panel_cx = px + pw / 2.0;
                if p.x < panel_cx {
                    MenuHit::Item(0)
                } else {
                    MenuHit::Item(1)
                }
            }
            MenuKind::Numeric => {
                let [dec, inc, ok] = self.numeric_buttons();
                if point_in_rect(p, dec.0, dec.1, dec.2, dec.3) {
                    MenuHit::NumDec
                } else if point_in_rect(p, inc.0, inc.1, inc.2, inc.3) {
                    MenuHit::NumInc
                } else if point_in_rect(p, ok.0, ok.1, ok.2, ok.3) {
                    MenuHit::NumConfirm
                } else {
                    MenuHit::None
                }
            }
        }
    }

    fn draw_button(&self, assets: &Assets, label: &str, rect: (f32, f32, f32, f32), font_size: u16) {
        let (x, y, w, h) = rect;
        draw_rectangle(x, y, w, h, Color::from_rgba(0, 0, 80, 180));
        draw_rectangle_lines(x, y, w, h, 2.0, Color::from_rgba(0, 0, 200, 255));
        let dims = measure_text(label, Some(&assets.font), font_size, 1.0);
        let text_x = x + (w - dims.width) / 2.0;
        let text_y = y + h / 2.0 + dims.offset_y / 2.0;
        draw_text_ex(
            label,
            text_x,
            text_y,
            TextParams {
                font: Some(&assets.font),
                font_size,
                color: WHITE,
                ..Default::default()
            },
        );
    }

    fn draw_standard(&self, assets: &Assets) {
        let (x, y, w, h) = self.panel_rect();

        self.draw_panel_bg(assets, w, h, x, y);

        // Title.
        self.draw_text_centered(
            assets,
            &self.title_lines[0],
            x + w / 2.0,
            y + MENU_LINEFEED,
            MENU_FONT_SIZE,
        );

        // Items.
        let highlight_chan = self.anim_count.clamp(0, 255) as u8;
        for (i, item) in self.items.iter().enumerate() {
            let color = if i == self.selected {
                Color::from_rgba(highlight_chan, highlight_chan, 255, 255)
            } else if item.active {
                Color::from_rgba(0, 0, 255, 255)
            } else {
                Color::from_rgba(75, 75, 75, 255)
            };
            let row_y = y + 2.5 * MENU_LINEFEED + (i as f32) * MENU_LINEFEED;
            let mut text_x = x + 25.0;
            if item.is_toggle {
                // Checkbox area
                draw_texture_ex(
                    &assets.box_tex,
                    x + 25.0,
                    row_y - 8.0,
                    WHITE,
                    Default::default(),
                );
                if item.value {
                    let tex = if item.active {
                        &assets.tick
                    } else {
                        &assets.tick_inactive
                    };
                    draw_texture_ex(tex, x + 25.0, row_y - 8.0, WHITE, Default::default());
                }
                text_x += 35.0;
            }
            draw_text_ex(
                &item.label,
                text_x,
                row_y + MENU_FONT_SIZE as f32 * 0.85,
                TextParams {
                    font: Some(&assets.font),
                    font_size: MENU_FONT_SIZE,
                    color,
                    ..Default::default()
                },
            );
        }

        // Border.
        draw_rectangle_lines(x, y, w, h, 1.0, Color::from_rgba(0, 0, 200, 255));

        if self.show_copyright {
            self.draw_copyright(assets, x, y);
        }
    }

    fn draw_copyright(&self, assets: &Assets, x: f32, y: f32) {
        let semver_line = format!("Rust port {}: Stanton edition", semver());
        let lines = [
            "Slingshot is:",
            "    Copyright (C) 2007 Jonathan Musther",
            "    Copyright (C) 2007 Bart Mak",
            "    Copyright (C) 2009 Marcus Dreier",
            "    Copyright (C) 2010 Ryan Kavanagh",
            "    Downright (D) 2026 B.C. van Zuiden",
            "",
            &semver_line,
            "",
            "Slingshot is free software; you can redistribute it",
            "and/or modify it under the terms of the GNU General",
            "Public License as published by the Free Software",
            "Foundation; version 2 or (at your option) any later",
            "version.",
            "",
            "Slingshot is distributed in the hope that it will be",
            "useful, but WITHOUT ANY WARRANTY.  See the GPL for",
            "more details.",
            "",
            "github.com/ryanakca/slingshot",
            "github.com/originalsouth/slingshot",
        ];
        let mut row_y = y + 305.0;
        for line in lines {
            draw_text_ex(
                line,
                x + 20.0,
                row_y,
                TextParams {
                    font: Some(&assets.font),
                    font_size: 8,
                    color: Color::from_rgba(10, 10, 10, 255),
                    ..Default::default()
                },
            );
            row_y += 9.0;
        }
        let version = format!("Version {}", VERSION);
        let dims = measure_text(&version, Some(&assets.font), 8, 1.0);
        draw_text_ex(
            &version,
            x + 345.0 - dims.width,
            y + 11.0,
            TextParams {
                font: Some(&assets.font),
                font_size: 8,
                color: Color::from_rgba(230, 230, 230, 255),
                ..Default::default()
            },
        );
    }

    fn draw_numeric(&self, assets: &Assets) {
        let (x, y, w, h) = self.panel_rect();
        self.draw_panel_bg(assets, w, h, x, y);

        self.draw_text_centered(
            assets,
            &self.title_lines[0],
            x + w / 2.0,
            y + MENU_LINEFEED,
            MENU_FONT_SIZE,
        );

        let display = if self.num_value == 0 {
            self.num_infinity_label.clone()
        } else {
            self.num_value.to_string()
        };
        self.draw_text_centered(
            assets,
            &display,
            x + w / 2.0,
            y + 2.5 * MENU_LINEFEED,
            MENU_FONT_SIZE,
        );

        // Touch / mouse affordances: − / + flank the value, OK below.
        let [dec, inc, ok] = self.numeric_buttons();
        self.draw_button(assets, "-", dec, MENU_FONT_SIZE);
        self.draw_button(assets, "+", inc, MENU_FONT_SIZE);
        self.draw_button(assets, "OK", ok, MENU_FONT_SIZE);

        draw_rectangle_lines(x, y, w, h, 1.0, Color::from_rgba(0, 0, 200, 255));
    }

    fn draw_confirm(&self, assets: &Assets) {
        let (x, y, w, h) = self.panel_rect();
        self.draw_panel_bg(assets, w, h, x, y);

        let mut offset = 0.0;
        for (i, line) in self.title_lines.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            self.draw_text_centered(
                assets,
                line,
                x + w / 2.0,
                y + MENU_LINEFEED + offset,
                MENU_FONT_SIZE,
            );
            if i > 0 {
                offset += MENU_LINEFEED;
            } else {
                // first line is at MENU_LINEFEED; subsequent lines stack
                offset = MENU_LINEFEED;
            }
        }

        let highlight_chan = self.anim_count.clamp(0, 255) as u8;
        for (i, item) in self.items.iter().take(2).enumerate() {
            let color = if i == self.selected {
                Color::from_rgba(highlight_chan, highlight_chan, 255, 255)
            } else {
                Color::from_rgba(0, 0, 255, 255)
            };
            let row_y = self.confirm_row_y();
            let dims = measure_text(&item.label, Some(&assets.font), MENU_FONT_SIZE, 1.0);
            let cx = if i == 0 {
                x + w / 2.0 - MENU_LINEFEED - dims.width
            } else {
                x + w / 2.0 + MENU_LINEFEED
            };
            draw_text_ex(
                &item.label,
                cx,
                row_y + MENU_FONT_SIZE as f32 * 0.85,
                TextParams {
                    font: Some(&assets.font),
                    font_size: MENU_FONT_SIZE,
                    color,
                    ..Default::default()
                },
            );
        }

        draw_rectangle_lines(x, y, w, h, 1.0, Color::from_rgba(0, 0, 200, 255));
    }

    fn draw_welcome(&self, assets: &Assets) {
        let w: f32 = 600.0;
        let h: f32 = 300.0;
        let x = 399.0 - w / 2.0;
        let y = 299.0 - h / 2.0;

        self.draw_text_centered(assets, "Welcome to Slingshot!", x + w / 2.0, y + 10.0, 40);
        self.draw_text_centered(
            assets,
            "Press space to play or escape for the menu and help!",
            x + w / 2.0,
            y + 80.0,
            15,
        );

        let semver_line = format!("Rust port {}: Stanton edition", semver());
        let lines = [
            "Slingshot is:",
            "    Copyright (C) 2007 Jonathan Musther",
            "    Copyright (C) 2007 Bart Mak",
            "    Copyright (C) 2009 Marcus Dreier",
            "    Copyright (C) 2010 Ryan Kavanagh",
            "    Downright (D) 2026 B.C. van Zuiden",
            "",
            &semver_line,
        ];
        let mut row_y = y + 130.0;
        for line in lines {
            draw_text_ex(
                line,
                x + 100.0,
                row_y,
                TextParams {
                    font: Some(&assets.font),
                    font_size: 14,
                    color: Color::from_rgba(150, 150, 150, 255),
                    ..Default::default()
                },
            );
            row_y += 16.0;
        }
    }

    fn draw_help(&self, assets: &Assets) {
        // Render help.png centred on screen at its native size (640x480 ish).
        let w = assets.help.width();
        let h = assets.help.height();
        let x = 399.0 - w / 2.0;
        let y = 299.0 - h / 2.0;
        draw_texture_ex(
            &assets.help,
            x,
            y,
            WHITE,
            Default::default(),
        );
    }
}
