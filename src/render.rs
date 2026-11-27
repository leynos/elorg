//! Software 2D pixel-art renderer for the 480x270 `pixels` RGBA framebuffer.

use crate::assets::{Assets, Sprite};
use crate::font::{GLYPH_W, glyph, measure_text};
use crate::game::{
    AppScreen, Board, BoardPhase, COLS, Cell, CutIn, DEATH_COL, DEATH_ROW, Game, GameMode,
    PuyoColor, TOTAL_ROWS, VISIBLE_ROWS,
};
use crate::lore::{CharacterId, Expression, tier_for_cleared};

pub const WIDTH: u32 = 480;
pub const HEIGHT: u32 = 270;
const CELL_PX: i32 = 16;

pub struct Canvas<'a> {
    buf: &'a mut [u8],
    w: i32,
    h: i32,
}

impl<'a> Canvas<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self {
            buf,
            w: WIDTH as i32,
            h: HEIGHT as i32,
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let idx = ((y * self.w + x) * 4) as usize;
        self.buf[idx] = rgb[0];
        self.buf[idx + 1] = rgb[1];
        self.buf[idx + 2] = rgb[2];
        self.buf[idx + 3] = 255;
    }

    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || rgba[3] == 0 {
            return;
        }
        let idx = ((y * self.w + x) * 4) as usize;
        let a = rgba[3] as u32;
        if a == 255 {
            self.buf[idx] = rgba[0];
            self.buf[idx + 1] = rgba[1];
            self.buf[idx + 2] = rgba[2];
            self.buf[idx + 3] = 255;
            return;
        }
        let inv = 255 - a;
        self.buf[idx] = ((rgba[0] as u32 * a + self.buf[idx] as u32 * inv) / 255) as u8;
        self.buf[idx + 1] = ((rgba[1] as u32 * a + self.buf[idx + 1] as u32 * inv) / 255) as u8;
        self.buf[idx + 2] = ((rgba[2] as u32 * a + self.buf[idx + 2] as u32 * inv) / 255) as u8;
        self.buf[idx + 3] = 255;
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: [u8; 3]) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w);
        let y1 = (y + h).min(self.h);
        for py in y0..y1 {
            for px in x0..x1 {
                self.set_pixel(px, py, rgb);
            }
        }
    }

    pub fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgba: [u8; 4]) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w);
        let y1 = (y + h).min(self.h);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_pixel(px, py, rgba);
            }
        }
    }

    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: [u8; 3]) {
        for px in x..x + w {
            self.set_pixel(px, y, rgb);
            self.set_pixel(px, y + h - 1, rgb);
        }
        for py in y..y + h {
            self.set_pixel(x, py, rgb);
            self.set_pixel(x + w - 1, py, rgb);
        }
    }

    pub fn draw_panel(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        bg: [u8; 4],
        border: [u8; 3],
        inner_hi: [u8; 3],
    ) {
        self.blend_rect(x + 1, y + 1, w - 2, h - 2, bg);
        // Rounded 1px corners
        for px in x + 1..x + w - 1 {
            self.set_pixel(px, y, border);
            self.set_pixel(px, y + h - 1, border);
        }
        for py in y + 1..y + h - 1 {
            self.set_pixel(x, py, border);
            self.set_pixel(x + w - 1, py, border);
        }
        // Subtle inner top/left highlight
        for px in x + 2..x + w - 2 {
            self.blend_pixel(px, y + 1, [inner_hi[0], inner_hi[1], inner_hi[2], 140]);
        }
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, rgba: [u8; 4]) {
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.blend_pixel(cx + dx, cy + dy, rgba);
                }
            }
        }
    }

    pub fn draw_star(&mut self, cx: i32, cy: i32, r: i32, rgb: [u8; 3]) {
        for d in -r..=r {
            self.set_pixel(cx + d, cy, rgb);
            self.set_pixel(cx, cy + d, rgb);
        }
        if r >= 2 {
            self.set_pixel(cx - 1, cy - 1, rgb);
            self.set_pixel(cx + 1, cy - 1, rgb);
            self.set_pixel(cx - 1, cy + 1, rgb);
            self.set_pixel(cx + 1, cy + 1, rgb);
        }
    }

    pub fn blit_sprite(&mut self, sprite: &Sprite, x: i32, y: i32) {
        self.blit_sprite_ex(sprite, x, y, [255, 255, 255], 255, false);
    }

    pub fn blit_sprite_ex(
        &mut self,
        sprite: &Sprite,
        x: i32,
        y: i32,
        tint: [u8; 3],
        alpha: u8,
        flip_x: bool,
    ) {
        let sw = sprite.width as i32;
        let sh = sprite.height as i32;
        for sy in 0..sh {
            let dy = y + sy;
            if dy < 0 || dy >= self.h {
                continue;
            }
            for sx in 0..sw {
                let dx = x + if flip_x { sw - 1 - sx } else { sx };
                if dx < 0 || dx >= self.w {
                    continue;
                }
                let sidx = ((sy * sw + sx) * 4) as usize;
                let sa = (sprite.rgba[sidx + 3] as u32 * alpha as u32 / 255) as u8;
                if sa == 0 {
                    continue;
                }
                let r = (sprite.rgba[sidx] as u32 * tint[0] as u32 / 255) as u8;
                let g = (sprite.rgba[sidx + 1] as u32 * tint[1] as u32 / 255) as u8;
                let b = (sprite.rgba[sidx + 2] as u32 * tint[2] as u32 / 255) as u8;
                self.blend_pixel(dx, dy, [r, g, b, sa]);
            }
        }
    }

    pub fn draw_text(&mut self, s: &str, x: i32, y: i32, scale: i32, rgb: [u8; 3]) {
        let mut cursor_x = x;
        for ch in s.chars() {
            let bits = glyph(ch);
            for (row, &line) in bits.iter().enumerate() {
                for col in 0..GLYPH_W {
                    if (line >> (4 - col)) & 1 != 0 {
                        let px = cursor_x + col * scale;
                        let py = y + row as i32 * scale;
                        if scale == 1 {
                            self.set_pixel(px, py, rgb);
                        } else {
                            self.fill_rect(px, py, scale, scale, rgb);
                        }
                    }
                }
            }
            cursor_x += (GLYPH_W + 1) * scale;
        }
    }

    pub fn draw_text_outlined(
        &mut self,
        s: &str,
        x: i32,
        y: i32,
        scale: i32,
        rgb: [u8; 3],
        outline: [u8; 3],
    ) {
        let offsets = [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1)];
        for (ox, oy) in offsets {
            self.draw_text(s, x + ox, y + oy, scale, outline);
        }
        self.draw_text(s, x, y, scale, rgb);
    }

    pub fn draw_text_centered(
        &mut self,
        s: &str,
        cx: i32,
        y: i32,
        scale: i32,
        rgb: [u8; 3],
        outline: [u8; 3],
    ) {
        let w = measure_text(s, scale);
        self.draw_text_outlined(s, cx - w / 2, y, scale, rgb, outline);
    }
}

pub fn render(game: &Game, assets: &Assets, frame: &mut [u8]) {
    let mut canvas = Canvas::new(frame);

    match game.screen {
        AppScreen::Title => render_title(&mut canvas, game, assets),
        AppScreen::Playing | AppScreen::Paused | AppScreen::MatchResult => {
            render_gameplay(&mut canvas, game, assets);
            if game.screen == AppScreen::Paused {
                render_pause_overlay(&mut canvas);
            } else if game.screen == AppScreen::MatchResult {
                render_result_overlay(&mut canvas, game);
            }
        }
    }
}

fn render_title(canvas: &mut Canvas, game: &Game, assets: &Assets) {
    // 1. Full pastel Soviet PDP-11 anime laboratory art background
    canvas.blit_sprite(&assets.title_bg, 0, 0);

    // Subtle animated sparkles over the sky
    let t = game.time;
    for i in 0..14 {
        let fi = i as f32;
        let sx = ((fi * 73.0 + t * (10.0 + (i % 4) as f32 * 4.0)) as i32) % (WIDTH as i32);
        let sy = 16 + ((fi * 37.0) as i32) % 130;
        let twinkle = ((t * 4.5 + fi).sin() * 0.5 + 0.5) > 0.45;
        if twinkle {
            canvas.draw_star(sx, sy, if i % 3 == 0 { 2 } else { 1 }, [255, 255, 240]);
        }
    }

    // 2. Top retro Soviet ELORG header strip
    canvas.blend_rect(0, 0, WIDTH as i32, 14, [24, 34, 48, 215]);
    canvas.fill_rect(0, 14, WIDTH as i32, 1, [82, 232, 178]);
    canvas.draw_text_centered(
        "ELORG // ELEKTRONIKA BK-0010 & DVK-3 // OCTAL 177560",
        WIDTH as i32 / 2,
        4,
        1,
        [152, 255, 208],
        [14, 24, 30],
    );

    // 3. Flanking animated rival portrait cards (Beka-chan left, DVK-senpai right)
    let bob_l = (t * 2.6).sin() * 3.0;
    let bob_r = (t * 2.6 + 1.5).sin() * 3.0;

    let lx = 18;
    let ly = 72 + bob_l as i32;
    canvas.draw_panel(lx - 4, ly - 4, 80, 118, [26, 42, 48, 225], [255, 255, 255], [140, 255, 218]);
    canvas.blit_sprite(&assets.beka_portrait, lx, ly);
    canvas.stroke_rect(lx, ly, 72, 96, [44, 188, 140]);
    canvas.draw_text_centered("BEKA-CHAN", lx + 36, ly + 99, 1, [160, 255, 216], [16, 40, 36]);
    canvas.draw_text_centered("BK-0010", lx + 36, ly + 108, 1, [255, 240, 180], [16, 40, 36]);

    let rx = WIDTH as i32 - 18 - 72;
    let ry = 72 + bob_r as i32;
    canvas.draw_panel(rx - 4, ry - 4, 80, 118, [54, 28, 46, 225], [255, 255, 255], [255, 210, 150]);
    canvas.blit_sprite(&assets.dvk_portrait, rx, ry);
    canvas.stroke_rect(rx, ry, 72, 96, [242, 156, 62]);
    canvas.draw_text_centered("DVK-SENPAI", rx + 36, ry + 99, 1, [255, 218, 140], [48, 18, 30]);
    canvas.draw_text_centered("DVK-3M", rx + 36, ry + 108, 1, [255, 178, 198], [48, 18, 30]);

    // 4. Bouncy glossy Compile / Aiky style Title Logo!
    let logo_y = 26 + ((t * 3.2).sin() * 2.0) as i32;
    canvas.draw_panel(
        118,
        logo_y - 4,
        244,
        56,
        [255, 244, 252, 218],
        [232, 92, 162],
        [255, 255, 255],
    );
    // Colorful individual letters for "ELORG☆POP!"
    let title_str = "ELORG☆POP!";
    let scale = 3;
    let total_w = measure_text(title_str, scale);
    let mut cx = WIDTH as i32 / 2 - total_w / 2;
    let letter_colors = [
        [242, 68, 108],
        [255, 162, 42],
        [60, 206, 158],
        [82, 156, 248],
        [206, 98, 240],
        [255, 224, 48], // ☆
        [242, 68, 108],
        [60, 206, 158],
        [255, 162, 42],
        [206, 98, 240],
    ];
    for (idx, ch) in title_str.chars().enumerate() {
        let wave = ((t * 5.0 + idx as f32 * 0.6).sin() * 2.5) as i32;
        let s = ch.to_string();
        let col = letter_colors[idx % letter_colors.len()];
        canvas.draw_text_outlined(&s, cx, logo_y + 4 + wave, scale, col, [58, 24, 68]);
        cx += (GLYPH_W + 1) * scale;
    }
    canvas.draw_text_centered(
        "~ELEKTRONIKA Q-BUS FEVER~",
        WIDTH as i32 / 2,
        logo_y + 34,
        1,
        [62, 44, 96],
        [255, 255, 255],
    );
    canvas.draw_text_centered(
        "COMPILE / AIKY STYLE PUZZLE",
        WIDTH as i32 / 2,
        logo_y + 43,
        1,
        [218, 66, 134],
        [255, 246, 252],
    );

    // 5. Mode Selector Panel in lower-center sky
    let mx = 132;
    let my = 112;
    let mw = 216;
    let mh = 104;
    canvas.draw_panel(mx, my, mw, mh, [32, 26, 58, 224], [255, 226, 146], [255, 255, 255]);

    let diff_item = format!("CPU LEVEL: {}", game.difficulty.label());
    let items = [
        "1P VS CPU (DVK-3M)",
        "2P LOCAL VERSUS",
        "ENDLESS (BK-0010)",
        diff_item.as_str(),
    ];

    for (i, label) in items.iter().enumerate() {
        let iy = my + 12 + i as i32 * 21;
        let selected = game.title_cursor == i;
        if selected {
            let pulse = ((t * 7.0).sin() * 22.0) as i32;
            let bar_col = [
                (235 + pulse / 2).clamp(0, 255) as u8,
                (108 + pulse).clamp(0, 255) as u8,
                (176 + pulse / 2).clamp(0, 255) as u8,
                235,
            ];
            canvas.blend_rect(mx + 8, iy - 3, mw - 16, 15, bar_col);
            canvas.stroke_rect(mx + 8, iy - 3, mw - 16, 15, [255, 250, 210]);
            canvas.draw_text_outlined("☆", mx + 14, iy + 1, 1, [255, 246, 120], [72, 24, 58]);
            canvas.draw_text_outlined(label, mx + 26, iy + 1, 1, [255, 255, 255], [72, 24, 58]);
        } else {
            canvas.draw_text_outlined(label, mx + 26, iy + 1, 1, [214, 222, 246], [24, 18, 42]);
        }
    }

    // Floating cute decorative puyos near menu corners
    draw_puyo_blob(canvas, mx - 8, my + 82, PuyoColor::Ruby, 0, 0.0, t, false, false, false);
    draw_puyo_blob(canvas, mx + mw - 8, my + 82, PuyoColor::Mint, 0, 0.0, t + 1.0, false, false, false);

    // 6. Footer Controls Strip
    canvas.blend_rect(0, HEIGHT as i32 - 36, WIDTH as i32, 36, [26, 22, 48, 220]);
    canvas.fill_rect(0, HEIGHT as i32 - 36, WIDTH as i32, 1, [242, 148, 206]);
    canvas.draw_text_centered(
        "P1: A/D OR ARROWS = MOVE   W/S = DROP   Z/X OR Q/E = ROTATE",
        WIDTH as i32 / 2,
        HEIGHT as i32 - 28,
        1,
        [182, 255, 226],
        [18, 16, 36],
    );
    canvas.draw_text_centered(
        "ENTER / SPACE: START   LEFT/RIGHT: CPU LEVEL   ESC: PAUSE",
        WIDTH as i32 / 2,
        HEIGHT as i32 - 16,
        1,
        [255, 232, 164],
        [18, 16, 36],
    );
}

fn render_gameplay(canvas: &mut Canvas, game: &Game, assets: &Assets) {
    let any_fever = game.p1.in_fever || (game.mode != GameMode::Endless && game.p2.in_fever);
    draw_gameplay_background(canvas, game.time, any_fever);

    // Top Retro ELORG Header Strip
    canvas.fill_rect(0, 0, WIDTH as i32, 15, [28, 24, 52]);
    canvas.fill_rect(0, 15, WIDTH as i32, 1, if any_fever { [255, 230, 92] } else { [102, 238, 188] });

    match game.mode {
        GameMode::VsCpu | GameMode::Vs2P => {
            let mode_str = if game.mode == GameMode::VsCpu {
                format!("ELORG☆POP!  VS CPU: {}  OCTAL CSR:177560", game.difficulty.label())
            } else {
                "ELORG☆POP!  2P Q-BUS VERSUS  OCTAL CSR:177560".to_string()
            };
            canvas.draw_text_centered(&mode_str, WIDTH as i32 / 2, 4, 1, [190, 255, 228], [16, 14, 34]);

            // Left P1 Panel (x=6..84)
            draw_character_panel(canvas, &game.p1, assets, 6, 20, game.time, "1P");

            // P1 Board (x=88..184, y=38..230)
            draw_board(canvas, &game.p1, 88, 38, game.time);

            // Center Console (x=188..292)
            draw_vs_center_console(canvas, game, 188, 20);

            // P2 Board (x=296..392, y=38..230)
            draw_board(canvas, &game.p2, 296, 38, game.time);

            // Right P2 Panel (x=396..474)
            let p2_tag = if game.mode == GameMode::VsCpu { "CPU" } else { "2P" };
            draw_character_panel(canvas, &game.p2, assets, 396, 20, game.time, p2_tag);

            // Bottom control bar under boards
            canvas.blend_rect(88, 236, 96, 26, [24, 24, 48, 210]);
            canvas.stroke_rect(88, 236, 96, 26, [82, 220, 174]);
            if game.mode == GameMode::Vs2P {
                canvas.draw_text_centered("A/D:MOVE S:DROP", 136, 241, 1, [196, 255, 232], [12, 18, 30]);
                canvas.draw_text_centered("Q/E OR Z/X:ROT", 136, 251, 1, [255, 236, 174], [12, 18, 30]);
            } else {
                canvas.draw_text_centered("ARROWS/WASD:MV", 136, 241, 1, [196, 255, 232], [12, 18, 30]);
                canvas.draw_text_centered("Z/X:ROT SPC:DRP", 136, 251, 1, [255, 236, 174], [12, 18, 30]);
            }

            canvas.blend_rect(296, 236, 96, 26, [44, 24, 44, 210]);
            canvas.stroke_rect(296, 236, 96, 26, [248, 166, 86]);
            if game.mode == GameMode::Vs2P {
                canvas.draw_text_centered("ARROWS:MV/DROP", 344, 241, 1, [255, 224, 164], [24, 14, 28]);
                canvas.draw_text_centered(",/. OR N/M:ROT", 344, 251, 1, [255, 186, 210], [24, 14, 28]);
            } else {
                canvas.draw_text_centered("DVK-3M AI CORE", 344, 241, 1, [255, 224, 164], [24, 14, 28]);
                canvas.draw_text_centered("RAFOS / RT-11", 344, 251, 1, [255, 186, 210], [24, 14, 28]);
            }

            // Anime Chain Cut-In Overlays!
            if let Some(ref ci) = game.p1.cutin {
                draw_cutin_banner(canvas, ci, assets, 6, 96, 232, false, game.time);
            }
            if let Some(ref ci) = game.p2.cutin {
                draw_cutin_banner(canvas, ci, assets, 242, 96, 232, true, game.time);
            }
        }
        GameMode::Endless => {
            let tier = tier_for_cleared(game.p1.cleared_total);
            let hdr = format!(
                "ELORG☆POP! ENDLESS // LV.{} {} ({}) // HI:{}",
                tier.level, tier.model, tier.year, game.high_score_endless
            );
            canvas.draw_text_centered(&hdr, WIDTH as i32 / 2, 4, 1, [186, 255, 224], [16, 14, 34]);

            // Left Character Panel (x=14..92)
            draw_character_panel(canvas, &game.p1, assets, 14, 20, game.time, "1P");

            // Main Board (x=104..200, y=38..230)
            draw_board(canvas, &game.p1, 104, 38, game.time);

            // NEXT queue column (x=208..258)
            draw_next_box(canvas, &game.p1, 208, 38, game.time, [72, 224, 168]);

            // Right Soviet PDP-11 Hardware Diagnostics Panel (x=266..468)
            draw_endless_diagnostics(canvas, game, 266, 24);

            // Bottom hint under board
            canvas.blend_rect(104, 236, 96, 26, [24, 24, 48, 210]);
            canvas.stroke_rect(104, 236, 96, 26, [82, 220, 174]);
            canvas.draw_text_centered("ARROWS/WASD:MV", 152, 241, 1, [196, 255, 232], [12, 18, 30]);
            canvas.draw_text_centered("Z/X:ROT SPC:DRP", 152, 251, 1, [255, 236, 174], [12, 18, 30]);

            if let Some(ref ci) = game.p1.cutin {
                draw_cutin_banner(canvas, ci, assets, 18, 96, 244, false, game.time);
            }
        }
    }
}

fn draw_gameplay_background(canvas: &mut Canvas, time: f32, fever: bool) {
    let shift = (time * if fever { 36.0 } else { 14.0 }) as i32;
    for y in 0..HEIGHT as i32 {
        let t_y = y as f32 / HEIGHT as f32;
        for x in 0..WIDTH as i32 {
            let stripe = (((x + y + shift) / 14) & 1) == 0;
            let rgb = if fever {
                let hue = (x as f32 * 0.015 + y as f32 * 0.01 + time * 1.4).sin() * 0.5 + 0.5;
                let r = (232.0 + hue * 23.0) as u8;
                let g = (188.0 + (1.0 - t_y) * 46.0) as u8;
                let b = (224.0 - hue * 38.0) as u8;
                if stripe {
                    [r, g, b]
                } else {
                    [r.saturating_sub(14), g.saturating_sub(12), b.saturating_sub(10)]
                }
            } else {
                // Compile / Puyo Puyo pastel periwinkle-to-peach candy stripes
                let r = (182.0 + t_y * 64.0) as u8;
                let g = (196.0 + t_y * 26.0) as u8;
                let b = (242.0 - t_y * 16.0) as u8;
                if stripe {
                    [r, g, b]
                } else {
                    [r.saturating_sub(12), g.saturating_sub(10), b.saturating_sub(8)]
                }
            };
            canvas.set_pixel(x, y, rgb);
        }
    }

    // Floating twinkling background stars
    for i in 0..20 {
        let fi = i as f32;
        let sx = ((fi * 97.0 + time * 8.0) as i32) % (WIDTH as i32);
        let sy = 20 + ((fi * 53.0) as i32) % (HEIGHT as i32 - 30);
        if ((time * 3.0 + fi).sin()) > 0.2 {
            canvas.draw_star(sx, sy, 1, [255, 255, 248]);
        }
    }
}

fn draw_character_panel(
    canvas: &mut Canvas,
    board: &Board,
    assets: &Assets,
    x: i32,
    y: i32,
    time: f32,
    badge: &str,
) {
    let info = board.character.info();
    let exp = board.expression();
    let w = 78;

    // Outer pastel card
    let frame_border = match exp {
        Expression::Panic => {
            if ((time * 10.0) as i32 & 1) == 0 {
                [255, 86, 102]
            } else {
                [255, 224, 128]
            }
        }
        Expression::Attack | Expression::Victory => [255, 236, 118],
        _ => info.accent_rgb,
    };

    canvas.draw_panel(x, y, w, 242, [30, 24, 52, 220], frame_border, [255, 255, 255]);

    // Top badge + character name (right-aligned model tag so it never collides with 1P/2P/CPU)
    canvas.fill_rect(x + 3, y + 3, w - 6, 13, info.dark_rgb);
    canvas.draw_text_outlined(badge, x + 6, y + 6, 1, [255, 242, 132], [12, 10, 24]);
    let mw = measure_text(info.model_tag, 1);
    canvas.draw_text_outlined(
        info.model_tag,
        x + w - mw - 5,
        y + 6,
        1,
        info.light_rgb,
        [12, 10, 24],
    );

    // Portrait box (72x96)
    let px = x + 3;
    let py = y + 18;
    let shake_px = if exp == Expression::Panic {
        ((time * 28.0).sin() * 1.3) as i32
    } else {
        0
    };
    let tint = match exp {
        Expression::Defeat => [150, 145, 175],
        Expression::Panic => [255, 228, 228],
        Expression::Attack => [255, 255, 232],
        _ => [255, 255, 255],
    };
    canvas.blit_sprite_ex(assets.portrait(board.character), px + shake_px, py, tint, 255, false);
    canvas.stroke_rect(px, py, 72, 96, frame_border);

    // Cute dynamic anime emotion overlay icon on portrait corner!
    match exp {
        Expression::Panic => {
            // Classic anime sweatdrop + "!"
            canvas.fill_circle(px + 62, py + 12, 5, [118, 212, 255, 235]);
            canvas.fill_circle(px + 61, py + 10, 2, [235, 252, 255, 255]);
            canvas.draw_text_outlined("!", px + 60, py + 20, 1, [255, 86, 102], [255, 255, 255]);
        }
        Expression::Attack | Expression::Happy | Expression::Victory => {
            let sp = ((time * 8.0).sin() * 2.0) as i32;
            canvas.draw_star(px + 10, py + 10 + sp, 3, [255, 248, 128]);
            canvas.draw_star(px + 62, py + 14 - sp, 2, [255, 180, 230]);
        }
        Expression::Defeat => {
            canvas.blend_rect(px, py + 36, 72, 18, [26, 16, 44, 215]);
            canvas.draw_text_centered("HALT!!", px + 36, py + 42, 1, [255, 118, 134], [18, 8, 22]);
        }
        Expression::Neutral => {}
    }

    // Character Nameplate
    canvas.draw_text_centered(info.name, x + w / 2, py + 99, 1, info.light_rgb, [18, 14, 34]);
    canvas.draw_text_centered(info.cpu_tag, x + w / 2, py + 108, 1, [202, 212, 240], [18, 14, 34]);

    // FEVER / OVERCLOCK GAUGE (7 Orbs!)
    let fy = py + 121;
    canvas.fill_rect(x + 4, fy, w - 8, 26, [20, 18, 38]);
    canvas.stroke_rect(x + 4, fy, w - 8, 26, if board.in_fever { [255, 236, 102] } else { [108, 96, 152] });
    if board.in_fever {
        canvas.draw_text_centered("FEVER!!", x + w / 2, fy + 3, 1, [255, 244, 110], [88, 24, 62]);
        let ratio = (board.fever_timer / 15.0).clamp(0.0, 1.0);
        let bw = ((w - 16) as f32 * ratio) as i32;
        canvas.fill_rect(x + 8, fy + 13, w - 16, 8, [48, 24, 66]);
        canvas.fill_rect(x + 8, fy + 13, bw, 8, [255, 198, 54]);
        let t_str = format!("{:.1}S", board.fever_timer);
        canvas.draw_text_centered(&t_str, x + w / 2, fy + 14, 1, [255, 255, 255], [44, 16, 42]);
    } else {
        canvas.draw_text_centered("OVERCLOCK", x + w / 2, fy + 3, 1, [176, 248, 226], [12, 16, 30]);
        for i in 0..7 {
            let ox = x + 11 + i as i32 * 9;
            let oy = fy + 17;
            let filled = i < board.fever_orbs;
            let col = if filled {
                let rainbow = [
                    [255, 92, 128],
                    [255, 184, 68],
                    [255, 242, 94],
                    [78, 236, 168],
                    [88, 194, 255],
                    [196, 124, 255],
                    [255, 134, 220],
                ];
                let c = rainbow[i as usize];
                [c[0], c[1], c[2], 255]
            } else {
                [56, 52, 86, 255]
            };
            canvas.fill_circle(ox, oy, 3, col);
            if filled {
                canvas.set_pixel(ox - 1, oy - 1, [255, 255, 255]);
            }
        }
    }

    // Score Readout (Decimal + Authentic PDP-11 OCTAL!)
    let sy = fy + 31;
    canvas.fill_rect(x + 4, sy, w - 8, 36, [14, 26, 28]);
    canvas.stroke_rect(x + 4, sy, w - 8, 36, [54, 174, 132]);
    canvas.draw_text("SCORE", x + 8, sy + 3, 1, [120, 220, 186]);
    let dec = format!("{:07}", board.score.min(9_999_999));
    canvas.draw_text(&dec, x + 8, sy + 12, 1, [176, 255, 214]);
    let oct = format!("O:{:06o}", board.score & 0o777_777);
    canvas.draw_text(&oct, x + 8, sy + 24, 1, [255, 204, 96]);

    // Max Chain / Cleared mini strip
    let my = sy + 40;
    let max_c = format!("MAX:{}CH", board.max_chain);
    canvas.draw_text_centered(&max_c, x + w / 2, my, 1, [255, 230, 148], [18, 14, 34]);
    let clr = format!("POP:{}", board.cleared_total);
    canvas.draw_text_centered(&clr, x + w / 2, my + 10, 1, [188, 224, 255], [18, 14, 34]);
}

fn draw_board(canvas: &mut Canvas, board: &Board, bx: i32, by: i32, time: f32) {
    let bw = COLS as i32 * CELL_PX; // 96
    let bh = VISIBLE_ROWS as i32 * CELL_PX; // 192

    let (sx, sy) = if board.shake_timer > 0.0 {
        let amp = (board.shake_timer * 12.0).min(4.0);
        (
            ((time * 55.0).sin() * amp) as i32,
            ((time * 67.0).cos() * amp) as i32,
        )
    } else {
        (0, 0)
    };
    let bx = bx + sx;
    let by = by + sy;

    // 1. Ojama / Parity-Error Warning Tray directly above board (y = by - 18..by - 2)
    draw_warning_tray(canvas, board.incoming_garbage, bx, by - 18, bw, time);

    // 2. Board Outer Bezel & Interior
    let border = if board.in_fever {
        [255, 224, 78]
    } else if board.is_in_danger() && ((time * 8.0) as i32 & 1) == 0 {
        [255, 86, 108]
    } else {
        board.character.info().accent_rgb
    };
    canvas.draw_panel(bx - 2, by - 2, bw + 4, bh + 4, [24, 20, 44, 232], border, [255, 255, 255]);

    // Subtle board interior checkerboard + Fever sparkle shimmer
    for r in 0..VISIBLE_ROWS as i32 {
        for c in 0..COLS as i32 {
            let cx = bx + c * CELL_PX;
            let cy = by + r * CELL_PX;
            let dark = ((r + c) & 1) == 0;
            let tile = if board.in_fever {
                if dark { [48, 28, 72] } else { [58, 34, 86] }
            } else if dark {
                [26, 24, 48]
            } else {
                [32, 30, 56]
            };
            canvas.fill_rect(cx, cy, CELL_PX, CELL_PX, tile);
            // Tiny CRT grid dot at corner
            canvas.set_pixel(cx, cy, [52, 52, 84]);
        }
    }

    // 3. Classic Puyo Death X Marker at (DEATH_COL, DEATH_ROW)
    {
        let dx = bx + DEATH_COL as i32 * CELL_PX;
        let dy = by + (DEATH_ROW as i32 - 1) * CELL_PX;
        let pulse = ((time * 6.0).sin() * 0.5 + 0.5) as f32;
        let xcol = [
            255,
            (72.0 + pulse * 60.0) as u8,
            (92.0 + pulse * 40.0) as u8,
            210,
        ];
        for i in 3..13 {
            canvas.blend_pixel(dx + i, dy + i, xcol);
            canvas.blend_pixel(dx + i + 1, dy + i, xcol);
            canvas.blend_pixel(dx + 15 - i, dy + i, xcol);
            canvas.blend_pixel(dx + 14 - i, dy + i, xcol);
        }
    }

    // 4. Ghost landing preview when active pair is falling
    if board.phase == BoardPhase::Falling {
        if let (Some(pair), Some(((px, pr), (sx_c, sr)))) =
            (board.active, board.ghost_landing_rows())
        {
            if pr >= 1 && pr < TOTAL_ROWS {
                draw_ghost_blob(
                    canvas,
                    bx + px as i32 * CELL_PX,
                    by + (pr as i32 - 1) * CELL_PX,
                    pair.colors.pivot,
                );
            }
            if sr >= 1 && sr < TOTAL_ROWS {
                draw_ghost_blob(
                    canvas,
                    bx + sx_c as i32 * CELL_PX,
                    by + (sr as i32 - 1) * CELL_PX,
                    pair.colors.sat,
                );
            }
        }
    }

    let danger = board.is_in_danger();
    let drop_y_off = if board.phase == BoardPhase::GameOver {
        board.game_over_drop_y as i32
    } else {
        0
    };

    // 5. Grid Cells (connected Puyo blobs + Garbage Parity Errors)
    for r in 1..TOTAL_ROWS {
        for c in 0..COLS {
            let cell = board.grid[r][c];
            if cell == Cell::Empty {
                continue;
            }
            let cx = bx + c as i32 * CELL_PX;
            let cy = by + (r as i32 - 1) * CELL_PX + drop_y_off;
            if cy >= by + bh {
                continue;
            }
            let popping = board.pop_mask[r][c];
            match cell {
                Cell::Puyo(color) => {
                    let mut mask = 0u8;
                    if !popping {
                        if r > 1 && board.grid[r - 1][c] == Cell::Puyo(color) && !board.pop_mask[r - 1][c] {
                            mask |= 1; // Up
                        }
                        if r + 1 < TOTAL_ROWS && board.grid[r + 1][c] == Cell::Puyo(color) && !board.pop_mask[r + 1][c] {
                            mask |= 2; // Down
                        }
                        if c > 0 && board.grid[r][c - 1] == Cell::Puyo(color) && !board.pop_mask[r][c - 1] {
                            mask |= 4; // Left
                        }
                        if c + 1 < COLS && board.grid[r][c + 1] == Cell::Puyo(color) && !board.pop_mask[r][c + 1] {
                            mask |= 8; // Right
                        }
                    }
                    let blink = ((time * 2.1 + (r * 7 + c * 13) as f32).sin()) > 0.96;
                    draw_puyo_blob(
                        canvas,
                        cx,
                        cy,
                        color,
                        mask,
                        board.squish[r][c],
                        time,
                        blink,
                        danger,
                        popping,
                    );
                }
                Cell::Garbage => {
                    draw_garbage_blob(canvas, cx, cy, board.squish[r][c], popping, time);
                }
                Cell::Empty => {}
            }
        }
    }

    // 6. Settling / Falling individual blobs
    for blob in &board.falling_blobs {
        if blob.y < 0.2 {
            continue;
        }
        let cx = bx + blob.col as i32 * CELL_PX;
        let cy = by + ((blob.y - 1.0) * CELL_PX as f32) as i32;
        if cy < by - 8 || cy >= by + bh {
            continue;
        }
        match blob.cell {
            Cell::Puyo(color) => {
                draw_puyo_blob(canvas, cx, cy, color, 0, 0.0, time, false, danger, false);
            }
            Cell::Garbage => {
                draw_garbage_blob(canvas, cx, cy, 0.0, false, time);
            }
            Cell::Empty => {}
        }
    }

    // 7. Active Falling Pair
    if let Some(pair) = board.active {
        let px = bx + pair.pivot_x * CELL_PX;
        let py = by + ((pair.pivot_y - 1.0) * CELL_PX as f32) as i32;
        let (sx_c, sy_f) = pair.sat_pos();
        let spx = bx + sx_c * CELL_PX;
        let spy = by + ((sy_f - 1.0) * CELL_PX as f32) as i32;

        if spy >= by - 12 {
            draw_puyo_blob(canvas, spx, spy, pair.colors.sat, 0, 0.0, time, false, false, false);
        }
        if py >= by - 12 {
            draw_puyo_blob(canvas, px, py, pair.colors.pivot, 0, 0.0, time, false, false, false);
            // Subtle white pivot indicator ring so player immediately knows which blob is pivot!
            let pulse = ((time * 8.0).sin() * 0.5 + 0.5) > 0.35;
            if pulse {
                canvas.set_pixel(px + 7, py + 1, [255, 255, 255]);
                canvas.set_pixel(px + 8, py + 1, [255, 255, 255]);
            }
        }
    }

    // 8. Fever Transition Rainbow Wipe Curtain
    if let BoardPhase::FeverTransition { entering } = board.phase {
        let p = (1.0 - (board.phase_timer / 0.55)).clamp(0.0, 1.0);
        let stripe_h = ((1.0 - (p * 2.0 - 1.0).abs()) * bh as f32) as i32;
        let y0 = by + (bh - stripe_h) / 2;
        canvas.blend_rect(bx, y0, bw, stripe_h, [255, 240, 128, 175]);
        let txt = if entering { "FEVER START!" } else { "FEVER END!" };
        canvas.draw_text_centered(txt, bx + bw / 2, by + bh / 2 - 4, 1, [255, 255, 255], [148, 36, 112]);
    }

    // 9. Particles
    for p in &board.particles {
        let px = bx + p.x as i32;
        let py = by + p.y as i32;
        if px < bx || px >= bx + bw || py < by || py >= by + bh {
            continue;
        }
        if p.is_star {
            canvas.draw_star(px, py, p.size as i32, p.rgb);
        } else {
            canvas.fill_rect(px, py, p.size as i32, p.size as i32, p.rgb);
        }
    }

    // 10. Floating Chain & Score Popups
    for pop in &board.popups {
        let px = bx + pop.x as i32;
        let py = by + pop.y as i32;
        canvas.draw_text_centered(&pop.text, px, py, 1, pop.rgb, [32, 12, 48]);
        if let Some(ref sub) = pop.subtext {
            canvas.draw_text_centered(sub, px, py + 9, 1, [255, 255, 255], [76, 18, 86]);
        }
    }
}

fn draw_warning_tray(canvas: &mut Canvas, incoming: u32, x: i32, y: i32, w: i32, time: f32) {
    canvas.draw_panel(
        x,
        y,
        w,
        15,
        [22, 18, 40, 220],
        if incoming > 0 { [255, 112, 134] } else { [92, 86, 136] },
        [255, 255, 255],
    );

    if incoming == 0 {
        canvas.draw_text_centered("BUS CLEAR", x + w / 2, y + 4, 1, [118, 188, 172], [12, 14, 28]);
        return;
    }

    // Iconic Puyo warning icons: Crown(180), Star(30), Big(6), Small(1)
    let mut rem = incoming;
    let mut cx = x + 6;
    let cy = y + 7;
    let bob = ((time * 9.0).sin() * 1.2) as i32;

    while rem >= 180 && cx < x + w - 26 {
        canvas.fill_circle(cx, cy + bob, 4, [255, 212, 54, 255]);
        canvas.draw_star(cx, cy + bob, 3, [255, 255, 220]);
        rem -= 180;
        cx += 11;
    }
    while rem >= 30 && cx < x + w - 26 {
        canvas.fill_circle(cx, cy + bob, 4, [255, 92, 118, 255]);
        canvas.set_pixel(cx - 1, cy - 1 + bob, [255, 224, 232]);
        rem -= 30;
        cx += 10;
    }
    while rem >= 6 && cx < x + w - 26 {
        canvas.fill_circle(cx, cy + bob, 3, [255, 198, 72, 255]);
        canvas.set_pixel(cx - 1, cy - 1 + bob, [255, 255, 224]);
        rem -= 6;
        cx += 8;
    }
    while rem >= 1 && cx < x + w - 26 {
        canvas.fill_circle(cx, cy + bob, 2, [202, 224, 228, 255]);
        rem -= 1;
        cx += 6;
    }

    let num = format!("x{}", incoming);
    let nw = measure_text(&num, 1);
    canvas.draw_text_outlined(&num, x + w - nw - 4, y + 4, 1, [255, 224, 134], [58, 14, 34]);
}

fn draw_ghost_blob(canvas: &mut Canvas, x: i32, y: i32, color: PuyoColor) {
    let (main, _, _, _) = color.palette();
    canvas.fill_circle(x + 8, y + 8, 5, [main[0], main[1], main[2], 62]);
    // Dotted ring
    for &(ox, oy) in &[
        (5, 3), (10, 3), (3, 6), (12, 6), (3, 9), (12, 9), (5, 12), (10, 12),
    ] {
        canvas.blend_pixel(x + ox, y + oy, [main[0], main[1], main[2], 165]);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_puyo_blob(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    color: PuyoColor,
    connect_mask: u8,
    squish: f32,
    time: f32,
    blink: bool,
    danger: bool,
    popping: bool,
) {
    let (main, hi, sh, out) = color.palette();

    if popping {
        let flash = ((time * 28.0) as i32 & 1) == 0;
        let col = if flash { [255, 255, 240, 255] } else { [hi[0], hi[1], hi[2], 255] };
        canvas.fill_circle(x + 8, y + 8, 7, col);
        canvas.draw_star(x + 8, y + 8, 5, [255, 244, 122]);
        // Cute "> <" popping eyes
        canvas.set_pixel(x + 4, y + 6, out);
        canvas.set_pixel(x + 5, y + 7, out);
        canvas.set_pixel(x + 4, y + 8, out);
        canvas.set_pixel(x + 11, y + 6, out);
        canvas.set_pixel(x + 10, y + 7, out);
        canvas.set_pixel(x + 11, y + 8, out);
        return;
    }

    let sq_y = (squish * 2.0) as i32;
    let cy = y + 8 + sq_y / 2;

    // Draw directional squishy connection bridges FIRST so outlines blend seamlessly
    if connect_mask & 1 != 0 {
        // Up
        canvas.fill_rect(x + 3, y, 10, 8, out);
        canvas.fill_rect(x + 4, y, 8, 8, main);
    }
    if connect_mask & 2 != 0 {
        // Down
        canvas.fill_rect(x + 3, y + 8, 10, 8, out);
        canvas.fill_rect(x + 4, y + 8, 8, 8, main);
    }
    if connect_mask & 4 != 0 {
        // Left
        canvas.fill_rect(x, y + 3, 8, 10, out);
        canvas.fill_rect(x, y + 4, 8, 8, main);
    }
    if connect_mask & 8 != 0 {
        // Right
        canvas.fill_rect(x + 8, y + 3, 8, 10, out);
        canvas.fill_rect(x + 8, y + 4, 8, 8, main);
    }

    // Main round jelly body (outline -> shadow -> main -> glossy specular)
    let rx = 7 + (sq_y > 0) as i32;
    let ry = (7 - sq_y).max(5);
    for dy in -ry..=ry {
        for dx in -rx..=rx {
            let nx = dx as f32 / rx as f32;
            let ny = dy as f32 / ry as f32;
            let d2 = nx * nx + ny * ny;
            if d2 <= 1.0 {
                let px = x + 8 + dx;
                let py = cy + dy;
                if d2 > 0.76 {
                    // Skip outer border along connected edges so blobs fuse smoothly!
                    let skip = (connect_mask & 1 != 0 && dy < -3 && dx.abs() <= 3)
                        || (connect_mask & 2 != 0 && dy > 3 && dx.abs() <= 3)
                        || (connect_mask & 4 != 0 && dx < -3 && dy.abs() <= 3)
                        || (connect_mask & 8 != 0 && dx > 3 && dy.abs() <= 3);
                    canvas.set_pixel(px, py, if skip { main } else { out });
                } else if ny > 0.35 {
                    canvas.set_pixel(px, py, sh);
                } else {
                    canvas.set_pixel(px, py, main);
                }
            }
        }
    }

    // Glossy jelly highlight (upper-left)
    canvas.set_pixel(x + 5, cy - 4, hi);
    canvas.set_pixel(x + 6, cy - 4, [255, 255, 255]);
    canvas.set_pixel(x + 4, cy - 3, hi);

    // Expressive cute Compile / Puyo anime eyes!
    let ey = cy - 1;
    if blink {
        // Cute "^ ^" blink
        for ox in [4, 5, 6, 9, 10, 11] {
            canvas.set_pixel(x + ox, ey + 1, out);
        }
    } else if danger {
        // Surprised panicked "O_O" eyes
        for &ex in &[5, 10] {
            canvas.fill_rect(x + ex - 1, ey - 1, 3, 4, [255, 255, 255]);
            canvas.set_pixel(x + ex, ey + 1, out);
        }
        canvas.set_pixel(x + 7, ey + 3, out);
        canvas.set_pixel(x + 8, ey + 3, out);
    } else {
        match color {
            PuyoColor::Mint => {
                // Happy smiling cute anime eyes + rosy blush
                canvas.fill_rect(x + 4, ey, 3, 3, [255, 255, 255]);
                canvas.fill_rect(x + 9, ey, 3, 3, [255, 255, 255]);
                canvas.fill_rect(x + 5, ey + 1, 2, 2, out);
                canvas.fill_rect(x + 9, ey + 1, 2, 2, out);
                canvas.set_pixel(x + 5, ey, [255, 255, 255]);
                canvas.set_pixel(x + 9, ey, [255, 255, 255]);
                canvas.set_pixel(x + 3, ey + 3, [255, 152, 178]);
                canvas.set_pixel(x + 12, ey + 3, [255, 152, 178]);
            }
            _ => {
                // Big sparkling glossy anime eyes
                canvas.fill_rect(x + 4, ey - 1, 3, 4, [255, 255, 255]);
                canvas.fill_rect(x + 9, ey - 1, 3, 4, [255, 255, 255]);
                canvas.fill_rect(x + 5, ey, 2, 3, out);
                canvas.fill_rect(x + 9, ey, 2, 3, out);
                // Eye sparkle highlight
                canvas.set_pixel(x + 5, ey, [255, 255, 255]);
                canvas.set_pixel(x + 9, ey, [255, 255, 255]);
            }
        }
    }
}

fn draw_garbage_blob(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    squish: f32,
    popping: bool,
    time: f32,
) {
    if popping {
        canvas.fill_circle(x + 8, y + 8, 6, [245, 255, 252, 255]);
        return;
    }
    let cy = y + 8 + (squish * 1.5) as i32;
    let out = [68, 86, 94];
    let body = [194, 214, 218];
    let hi = [242, 252, 255];
    let sh = [138, 162, 170];

    canvas.fill_circle(x + 8, cy, 7, [out[0], out[1], out[2], 255]);
    canvas.fill_circle(x + 8, cy, 6, [body[0], body[1], body[2], 255]);
    canvas.blend_rect(x + 4, cy + 2, 8, 3, [sh[0], sh[1], sh[2], 180]);
    canvas.set_pixel(x + 5, cy - 4, hi);
    canvas.set_pixel(x + 6, cy - 4, hi);

    // Cute dizzy "X_X" CRT parity-error eyes!
    let flicker = ((time * 12.0) as i32 & 3) == 0;
    let eye = if flicker { [224, 68, 92] } else { [52, 62, 74] };
    // Left X
    canvas.set_pixel(x + 4, cy - 1, eye);
    canvas.set_pixel(x + 6, cy - 1, eye);
    canvas.set_pixel(x + 5, cy, eye);
    canvas.set_pixel(x + 4, cy + 1, eye);
    canvas.set_pixel(x + 6, cy + 1, eye);
    // Right X
    canvas.set_pixel(x + 9, cy - 1, eye);
    canvas.set_pixel(x + 11, cy - 1, eye);
    canvas.set_pixel(x + 10, cy, eye);
    canvas.set_pixel(x + 9, cy + 1, eye);
    canvas.set_pixel(x + 11, cy + 1, eye);
}

fn draw_next_box(
    canvas: &mut Canvas,
    board: &Board,
    x: i32,
    y: i32,
    time: f32,
    accent: [u8; 3],
) {
    canvas.draw_panel(x, y, 48, 86, [14, 28, 30, 232], accent, [210, 255, 240]);
    canvas.draw_text_centered("R6:NXT", x + 24, y + 4, 1, accent, [8, 16, 18]);

    if let Some(next1) = board.queue.front() {
        draw_puyo_blob(canvas, x + 16, y + 14, next1.sat, 0, 0.0, time, false, false, false);
        draw_puyo_blob(canvas, x + 16, y + 30, next1.pivot, 0, 0.0, time, false, false, false);
    }
    canvas.fill_rect(x + 6, y + 48, 36, 1, [48, 92, 86]);
    canvas.draw_text_centered("R7:NX2", x + 24, y + 51, 1, [164, 210, 198], [8, 16, 18]);
    if let Some(next2) = board.queue.get(1) {
        draw_mini_blob(canvas, x + 20, y + 61, next2.sat);
        draw_mini_blob(canvas, x + 20, y + 72, next2.pivot);
    }
}

fn draw_mini_blob(canvas: &mut Canvas, x: i32, y: i32, color: PuyoColor) {
    let (main, hi, _, out) = color.palette();
    canvas.fill_circle(x + 4, y + 4, 4, [out[0], out[1], out[2], 255]);
    canvas.fill_circle(x + 4, y + 4, 3, [main[0], main[1], main[2], 255]);
    canvas.set_pixel(x + 3, y + 2, hi);
    canvas.set_pixel(x + 3, y + 4, out);
    canvas.set_pixel(x + 5, y + 4, out);
}

fn draw_vs_center_console(canvas: &mut Canvas, game: &Game, x: i32, y: i32) {
    let w = 104;
    // P1 & P2 NEXT register windows side by side
    draw_next_box(canvas, &game.p1, x + 2, y + 18, game.time, [72, 224, 168]);
    draw_next_box(canvas, &game.p2, x + 54, y + 18, game.time, [255, 168, 68]);

    // VS Round Scoreboard Banner
    canvas.draw_panel(x + 2, y, w - 4, 15, [42, 22, 58, 232], [255, 224, 128], [255, 255, 255]);
    let wins = format!("★{}  VS  {}★", game.p1_wins, game.p2_wins);
    canvas.draw_text_centered(&wins, x + w / 2, y + 4, 1, [255, 244, 152], [32, 12, 42]);

    // Interactive Vintage Soviet PDP-11 / SM-4 Front Panel!!
    let py = y + 110;
    let ph = 112;
    canvas.draw_panel(x + 2, py, w - 4, ph, [226, 220, 198, 245], [76, 68, 64], [255, 252, 242]);
    // Dark burgundy/charcoal upper control face (classic SM-4 / PDP-11/70 homage!)
    canvas.fill_rect(x + 5, py + 4, w - 10, 14, [118, 38, 52]);
    canvas.draw_text_centered("ELORG SM-1420", x + w / 2, py + 8, 1, [255, 234, 196], [42, 14, 20]);

    // Octal ADDR LED bank (live binary reflection of P1+P2 score!)
    canvas.fill_rect(x + 5, py + 21, w - 10, 36, [34, 30, 38]);
    canvas.draw_text("ADDR", x + 8, py + 24, 1, [224, 198, 164]);
    let addr_bits = ((game.p1.score ^ game.p2.score) >> 2) ^ (game.time as u32 * 5);
    for i in 0..8 {
        let lx = x + 38 + i * 7;
        let on = ((addr_bits >> (7 - i)) & 1) != 0;
        let col = if on { [255, 74, 74, 255] } else { [82, 28, 34, 255] };
        canvas.fill_circle(lx, py + 27, 2, col);
        if on {
            canvas.set_pixel(lx - 1, py + 26, [255, 210, 190]);
        }
    }

    // Octal DATA LED bank (live binary reflection of chains & clock!)
    canvas.draw_text("DATA", x + 8, py + 40, 1, [164, 234, 198]);
    let data_bits = (game.p1.current_chain << 4)
        | (game.p2.current_chain & 0xF)
        | (((game.time * 8.0) as u32) & 0xFF);
    for i in 0..8 {
        let lx = x + 38 + i * 7;
        let on = ((data_bits >> (7 - i)) & 1) != 0;
        let col = if on { [72, 255, 168, 255] } else { [24, 72, 54, 255] };
        canvas.fill_circle(lx, py + 43, 2, col);
        if on {
            canvas.set_pixel(lx - 1, py + 42, [220, 255, 240]);
        }
    }

    // Classic PDP-11 Red & Cream Toggle Paddle Switches!
    canvas.draw_text_centered("Q-BUS SWITCH REG", x + w / 2, py + 61, 1, [74, 62, 58], [244, 238, 224]);
    for i in 0..8 {
        let sx = x + 10 + i * 11;
        let sy = py + 72;
        let is_red = (i / 3) % 2 == 0; // Octal 3-bit grouping!
        let up = ((addr_bits >> i) & 1) != 0;
        let sw_col = if is_red { [198, 52, 68] } else { [238, 178, 72] };
        canvas.fill_rect(sx, sy, 8, 16, [54, 48, 52]);
        if up {
            canvas.fill_rect(sx + 1, sy + 1, 6, 8, sw_col);
            canvas.fill_rect(sx + 1, sy + 9, 6, 6, [98, 86, 84]);
        } else {
            canvas.fill_rect(sx + 1, sy + 1, 6, 6, [98, 86, 84]);
            canvas.fill_rect(sx + 1, sy + 7, 6, 8, sw_col);
        }
    }

    // Live bus status footer
    let status = if game.p1.in_fever || game.p2.in_fever {
        "IRQ: FEVER!!"
    } else if game.p1.incoming_garbage > 0 || game.p2.incoming_garbage > 0 {
        "PARITY ERR!"
    } else {
        "MPI BUS: OK"
    };
    canvas.fill_rect(x + 6, py + 93, w - 12, 13, [20, 38, 34]);
    canvas.draw_text_centered(
        status,
        x + w / 2,
        py + 96,
        1,
        if game.p1.in_fever || game.p2.in_fever {
            [255, 240, 96]
        } else {
            [118, 255, 186]
        },
        [8, 18, 16],
    );

    // Pause / Restart legend below front panel
    canvas.draw_text_centered("ESC:PAUSE", x + w / 2, py + ph + 6, 1, [255, 255, 255], [46, 32, 74]);
    canvas.draw_text_centered("R:RESTART", x + w / 2, py + ph + 16, 1, [255, 232, 168], [46, 32, 74]);
}

fn draw_endless_diagnostics(canvas: &mut Canvas, game: &Game, x: i32, y: i32) {
    let w = 202;
    let h = 236;
    let tier = tier_for_cleared(game.p1.cleared_total);

    canvas.draw_panel(x, y, w, h, [224, 218, 198, 240], [72, 66, 62], [255, 252, 242]);
    // Header plate
    canvas.fill_rect(x + 5, y + 5, w - 10, 18, [28, 72, 62]);
    canvas.draw_text_centered(
        "ELEKTRONIKA HARDWARE MONITOR",
        x + w / 2,
        y + 10,
        1,
        [152, 255, 214],
        [10, 28, 24],
    );

    // Green Phosphor CRT Diagnostics Screen
    let cy = y + 28;
    canvas.fill_rect(x + 8, cy, w - 16, 86, [14, 30, 26]);
    canvas.stroke_rect(x + 8, cy, w - 16, 86, [64, 198, 148]);

    let l1 = format!("TIER {:02}: {}", tier.level, tier.model);
    let l2 = format!("{} // {}", tier.year, tier.cpu);
    let l3 = format!("SPEC: {}", tier.os_note);
    let l4 = format!("SPEED: {:.1} C/S  COLORS: {}", tier.fall_speed, if tier.five_colors { 5 } else { 4 });
    let l5 = format!("HI-SCORE: {:07}", game.high_score_endless);
    let l6 = format!("OCTAL R0: {:06o}", game.p1.score & 0o777_777);

    canvas.draw_text(&l1, x + 14, cy + 7, 1, [142, 255, 196]);
    canvas.draw_text(&l2, x + 14, cy + 19, 1, [110, 236, 178]);
    canvas.draw_text(&l3, x + 14, cy + 31, 1, [255, 232, 134]);
    canvas.draw_text(&l4, x + 14, cy + 43, 1, [142, 255, 196]);
    canvas.draw_text(&l5, x + 14, cy + 57, 1, [255, 192, 128]);
    canvas.draw_text(&l6, x + 14, cy + 70, 1, [164, 242, 255]);

    // Progress bar to next Soviet PDP-11 clone model
    let prog = (game.p1.cleared_total % 28) as f32 / 28.0;
    let py = cy + 94;
    canvas.draw_text("NEXT HARDWARE UPGRADE:", x + 10, py, 1, [64, 54, 52]);
    canvas.fill_rect(x + 10, py + 10, w - 20, 10, [48, 44, 52]);
    canvas.fill_rect(
        x + 10,
        py + 10,
        ((w - 20) as f32 * prog) as i32,
        10,
        [62, 214, 162],
    );
    canvas.stroke_rect(x + 10, py + 10, w - 20, 10, [34, 30, 38]);

    // Live PDP-11 Octal Switch Register & LEDs
    let ly = py + 28;
    canvas.fill_rect(x + 8, ly, w - 16, 46, [36, 30, 40]);
    canvas.draw_text("K1801VM1 BUS LEDS (OCTAL)", x + 14, ly + 5, 1, [255, 218, 162]);
    let bits = (game.p1.score >> 1) ^ ((game.time * 6.0) as u32);
    for i in 0..16 {
        let bx = x + 16 + i * 11;
        let on = ((bits >> (15 - i)) & 1) != 0;
        let is_amber = ((15 - i) / 3) % 2 == 1;
        let col = if on {
            if is_amber { [255, 196, 62, 255] } else { [255, 76, 86, 255] }
        } else {
            [74, 36, 42, 255]
        };
        canvas.fill_circle(bx, ly + 22, 3, col);
        // Mini toggle below
        canvas.fill_rect(bx - 3, ly + 30, 6, 10, if is_amber { [230, 174, 72] } else { [186, 52, 68] });
    }

    // Gameplay Tip Box
    let ty = ly + 52;
    canvas.fill_rect(x + 8, ty, w - 16, 30, [42, 32, 64]);
    canvas.stroke_rect(x + 8, ty, w - 16, 30, [214, 134, 242]);
    canvas.draw_text_centered("CHAIN 2+ TO CHARGE OVERCLOCK!", x + w / 2, ty + 6, 1, [255, 240, 138], [22, 14, 38]);
    canvas.draw_text_centered("7 ORBS = FEVER SEED MODE!", x + w / 2, ty + 17, 1, [168, 255, 224], [22, 14, 38]);
}

#[allow(clippy::too_many_arguments)]
fn draw_cutin_banner(
    canvas: &mut Canvas,
    ci: &CutIn,
    assets: &Assets,
    x: i32,
    y: i32,
    w: i32,
    right_side: bool,
    time: f32,
) {
    let info = ci.character.info();
    let progress = 1.0 - (ci.timer / ci.duration).clamp(0.0, 1.0);
    // Snappy anime slide-in & fade-out
    let slide = if progress < 0.14 {
        let p = 1.0 - (progress / 0.14);
        (p * p * 120.0) as i32
    } else if progress > 0.84 {
        let p = (progress - 0.84) / 0.16;
        (p * p * 120.0) as i32
    } else {
        0
    };
    let bx = if right_side { x + slide } else { x - slide };
    let bh = 58;

    // Dramatic striped anime speedline banner
    let bg = if ci.is_fever {
        [236, 78, 162, 232]
    } else {
        [info.dark_rgb[0], info.dark_rgb[1], info.dark_rgb[2], 235]
    };
    canvas.blend_rect(bx, y, w, bh, bg);
    canvas.fill_rect(bx, y, w, 2, [255, 255, 255]);
    canvas.fill_rect(bx, y + bh - 2, w, 2, [255, 238, 118]);

    // Animated speedlines across banner
    let sp_shift = (time * 240.0) as i32;
    for row in 0..5 {
        let ly = y + 6 + row * 11;
        let lx = bx + ((sp_shift + row * 47) % w);
        canvas.blend_rect(lx, ly, 36.min(bx + w - lx), 2, [255, 255, 255, 110]);
    }

    // Zoomed anime character face cut-in (112x52)
    let cutin_spr = assets.cutin(ci.character);
    let cx = if right_side { bx + w - 114 } else { bx + 2 };
    canvas.blit_sprite(cutin_spr, cx, y + 3);
    canvas.stroke_rect(cx, y + 3, 112, 52, [255, 246, 152]);

    // Chain Count + Soviet PDP-11 Spell Text!
    let tx_center = if right_side { bx + (w - 116) / 2 } else { bx + 116 + (w - 116) / 2 };
    canvas.draw_text_centered(&ci.headline, tx_center, y + 12, 2, [255, 246, 108], [62, 14, 52]);
    canvas.draw_text_centered(&ci.spell, tx_center, y + 36, 1, [255, 255, 255], [44, 14, 58]);
}

fn render_pause_overlay(canvas: &mut Canvas) {
    canvas.blend_rect(0, 0, WIDTH as i32, HEIGHT as i32, [14, 12, 30, 170]);
    let w = 216;
    let h = 92;
    let x = (WIDTH as i32 - w) / 2;
    let y = (HEIGHT as i32 - h) / 2;
    canvas.draw_panel(x, y, w, h, [30, 24, 56, 242], [116, 244, 198], [255, 255, 255]);
    canvas.draw_text_centered("HALT / PAUSED", WIDTH as i32 / 2, y + 14, 2, [255, 242, 132], [44, 16, 52]);
    canvas.draw_text_centered("ESC / ENTER : RESUME", WIDTH as i32 / 2, y + 44, 1, [196, 255, 228], [16, 14, 34]);
    canvas.draw_text_centered("R : RESTART ROUND", WIDTH as i32 / 2, y + 58, 1, [255, 226, 164], [16, 14, 34]);
    canvas.draw_text_centered("T / BACKSPACE : TITLE", WIDTH as i32 / 2, y + 72, 1, [255, 178, 206], [16, 14, 34]);
}

fn render_result_overlay(canvas: &mut Canvas, game: &Game) {
    canvas.blend_rect(0, 0, WIDTH as i32, HEIGHT as i32, [16, 12, 32, 165]);
    let w = 264;
    let h = 114;
    let x = (WIDTH as i32 - w) / 2;
    let y = (HEIGHT as i32 - h) / 2;
    canvas.draw_panel(x, y, w, h, [34, 24, 62, 245], [255, 224, 114], [255, 255, 255]);

    match game.mode {
        GameMode::Endless => {
            canvas.draw_text_centered("SYSTEM HALT!", WIDTH as i32 / 2, y + 12, 2, [255, 134, 158], [46, 14, 36]);
            let s1 = format!("FINAL SCORE: {} (OCT {:06o})", game.p1.score, game.p1.score & 0o777_777);
            let s2 = format!("MAX CHAIN: {}   CLEARED: {}", game.p1.max_chain, game.p1.cleared_total);
            canvas.draw_text_centered(&s1, WIDTH as i32 / 2, y + 42, 1, [186, 255, 224], [18, 14, 34]);
            canvas.draw_text_centered(&s2, WIDTH as i32 / 2, y + 56, 1, [255, 236, 154], [18, 14, 34]);
        }
        GameMode::VsCpu | GameMode::Vs2P => {
            let (headline, quote, col) = match game.winner {
                Some(0) => (
                    "BEKA-CHAN WINS!!",
                    CharacterId::Beka.info().win_quote,
                    [132, 255, 204],
                ),
                _ => (
                    "DVK-SENPAI WINS!!",
                    CharacterId::Dvk.info().win_quote,
                    [255, 204, 118],
                ),
            };
            canvas.draw_text_centered(headline, WIDTH as i32 / 2, y + 12, 2, col, [44, 14, 48]);
            canvas.draw_text_centered(quote, WIDTH as i32 / 2, y + 40, 1, [255, 255, 255], [32, 16, 48]);
            let sc = format!(
                "P1: {} ({}CH)   P2: {} ({}CH)",
                game.p1.score, game.p1.max_chain, game.p2.score, game.p2.max_chain
            );
            canvas.draw_text_centered(&sc, WIDTH as i32 / 2, y + 56, 1, [255, 232, 156], [20, 14, 36]);
        }
    }

    canvas.draw_text_centered(
        "ENTER / SPACE : REMATCH",
        WIDTH as i32 / 2,
        y + 78,
        1,
        [176, 255, 222],
        [18, 14, 34],
    );
    canvas.draw_text_centered(
        "ESC / T : RETURN TO TITLE",
        WIDTH as i32 / 2,
        y + 92,
        1,
        [255, 188, 214],
        [18, 14, 34],
    );
}
