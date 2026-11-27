//! ELORG☆POP! — Compile / Aiky style falling-block puzzle game with `pixels` + `winit`.

mod ai;
mod assets;
mod font;
mod game;
mod lore;
mod render;

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pixels::{Pixels, SurfaceTexture};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::assets::Assets;
use crate::game::{AppScreen, Cell, CutIn, Game, GameMode, PlayerInput, PuyoColor};
use crate::lore::CharacterId;
use crate::render::{HEIGHT, WIDTH};

const FIXED_DT: f32 = 1.0 / 60.0;

struct App {
    window: Option<Arc<Window>>,
    pixels: Option<Pixels<'static>>,
    assets: Assets,
    game: Game,
    held_keys: HashSet<KeyCode>,
    last_frame: Instant,
    accumulator: f32,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            pixels: None,
            assets: Assets::load(),
            game: Game::new(),
            held_keys: HashSet::new(),
            last_frame: Instant::now(),
            accumulator: 0.0,
        }
    }

    fn p1_input(&self) -> PlayerInput {
        let has = |k: KeyCode| self.held_keys.contains(&k);
        if self.game.mode == GameMode::Vs2P {
            PlayerInput {
                left: has(KeyCode::KeyA),
                right: has(KeyCode::KeyD),
                down: has(KeyCode::KeyS),
                rot_cw: has(KeyCode::KeyE) || has(KeyCode::KeyX) || has(KeyCode::KeyC),
                rot_ccw: has(KeyCode::KeyQ) || has(KeyCode::KeyZ),
                hard_drop: has(KeyCode::KeyW) || has(KeyCode::Space),
            }
        } else {
            PlayerInput {
                left: has(KeyCode::ArrowLeft) || has(KeyCode::KeyA),
                right: has(KeyCode::ArrowRight) || has(KeyCode::KeyD),
                down: has(KeyCode::ArrowDown) || has(KeyCode::KeyS),
                rot_cw: has(KeyCode::KeyX) || has(KeyCode::KeyE) || has(KeyCode::ArrowUp),
                rot_ccw: has(KeyCode::KeyZ) || has(KeyCode::KeyQ),
                hard_drop: has(KeyCode::Space) || has(KeyCode::KeyW),
            }
        }
    }

    fn p2_input(&self) -> PlayerInput {
        let has = |k: KeyCode| self.held_keys.contains(&k);
        PlayerInput {
            left: has(KeyCode::ArrowLeft),
            right: has(KeyCode::ArrowRight),
            down: has(KeyCode::ArrowDown),
            rot_cw: has(KeyCode::Period) || has(KeyCode::KeyM) || has(KeyCode::ArrowUp),
            rot_ccw: has(KeyCode::Comma) || has(KeyCode::KeyN),
            hard_drop: has(KeyCode::Slash) || has(KeyCode::Enter),
        }
    }

    fn handle_key_press(&mut self, code: KeyCode, event_loop: &ActiveEventLoop) {
        match self.game.screen {
            AppScreen::Title => match code {
                KeyCode::ArrowUp | KeyCode::KeyW => {
                    self.game.title_cursor = (self.game.title_cursor + 3) % 4;
                }
                KeyCode::ArrowDown | KeyCode::KeyS => {
                    self.game.title_cursor = (self.game.title_cursor + 1) % 4;
                }
                KeyCode::ArrowLeft | KeyCode::KeyA | KeyCode::ArrowRight | KeyCode::KeyD => {
                    if self.game.title_cursor == 3 {
                        self.game.difficulty = self.game.difficulty.next();
                    }
                }
                KeyCode::Enter | KeyCode::Space | KeyCode::KeyZ | KeyCode::KeyX => {
                    match self.game.title_cursor {
                        0 => self.game.start_mode(GameMode::VsCpu),
                        1 => self.game.start_mode(GameMode::Vs2P),
                        2 => self.game.start_mode(GameMode::Endless),
                        3 => self.game.difficulty = self.game.difficulty.next(),
                        _ => {}
                    }
                }
                KeyCode::Escape => event_loop.exit(),
                _ => {}
            },
            AppScreen::Playing => match code {
                KeyCode::Escape | KeyCode::KeyP => {
                    self.game.screen = AppScreen::Paused;
                }
                KeyCode::KeyR => {
                    self.game.start_round();
                }
                _ => {}
            },
            AppScreen::Paused => match code {
                KeyCode::Escape | KeyCode::Enter | KeyCode::KeyP => {
                    self.game.screen = AppScreen::Playing;
                    self.last_frame = Instant::now();
                }
                KeyCode::KeyR => {
                    self.game.start_round();
                    self.last_frame = Instant::now();
                }
                KeyCode::KeyT | KeyCode::Backspace => {
                    self.game.screen = AppScreen::Title;
                }
                _ => {}
            },
            AppScreen::MatchResult => match code {
                KeyCode::Enter | KeyCode::Space | KeyCode::KeyR => {
                    self.game.start_round();
                    self.last_frame = Instant::now();
                }
                KeyCode::Escape | KeyCode::KeyT | KeyCode::Backspace => {
                    self.game.screen = AppScreen::Title;
                }
                _ => {}
            },
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("ELORG☆POP! ~Elektronika Q-Bus Fever~")
            .with_inner_size(LogicalSize::new((WIDTH * 2) as f64, (HEIGHT * 2) as f64))
            .with_min_inner_size(LogicalSize::new(WIDTH as f64, HEIGHT as f64));

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );
        let size = window.inner_size();
        let surface_texture = SurfaceTexture::new(size.width.max(1), size.height.max(1), window.clone());
        let pixels = Pixels::new(WIDTH, HEIGHT, surface_texture)
            .expect("failed to initialize pixels surface");

        self.window = Some(window);
        self.pixels = Some(pixels);
        self.last_frame = Instant::now();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if let Some(pixels) = self.pixels.as_mut() {
                    if new_size.width > 0 && new_size.height > 0 {
                        let _ = pixels.resize_surface(new_size.width, new_size.height);
                    }
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat,
                        ..
                    },
                ..
            } => match state {
                ElementState::Pressed => {
                    self.held_keys.insert(code);
                    if !repeat {
                        self.handle_key_press(code, event_loop);
                    }
                }
                ElementState::Released => {
                    self.held_keys.remove(&code);
                }
            },
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.05);
                self.last_frame = now;
                self.accumulator += dt;

                while self.accumulator >= FIXED_DT {
                    let p1_in = self.p1_input();
                    let p2_in = self.p2_input();
                    self.game.update(FIXED_DT, p1_in, p2_in);
                    self.accumulator -= FIXED_DT;
                }

                if let Some(pixels) = self.pixels.as_mut() {
                    render::render(&self.game, &self.assets, pixels.frame_mut());
                    if let Err(err) = pixels.render() {
                        eprintln!("pixels.render() error: {err}");
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// Renders headless PNG preview frames for visual verification (no display server needed).
fn render_preview_screenshots(out_dir: &Path) {
    std::fs::create_dir_all(out_dir).expect("create preview dir");
    let assets = Assets::load();
    let mut frame = vec![0u8; (WIDTH * HEIGHT * 4) as usize];

    let save = |name: &str, buf: &[u8]| {
        let img = image::RgbaImage::from_raw(WIDTH, HEIGHT, buf.to_vec()).unwrap();
        let path = out_dir.join(name);
        img.save(&path).expect("save screenshot");
        println!("Rendered {}", path.display());
    };

    // 1. Title screen
    let mut g = Game::new();
    g.time = 1.4;
    render::render(&g, &assets, &mut frame);
    save("01_title.png", &frame);

    // 2. VS CPU Gameplay with active chain cut-in, pending garbage, and connected puyos!
    g.start_mode(GameMode::VsCpu);
    g.time = 4.2;
    g.p1.score = 18420;
    g.p1.max_chain = 4;
    g.p1.cleared_total = 42;
    g.p1.fever_orbs = 5;
    g.p1.incoming_garbage = 8;
    g.p1.load_fever_seed(5);
    g.p1.cutin = Some(CutIn {
        character: CharacterId::Beka,
        headline: "3 CHAIN!!".to_string(),
        spell: CharacterId::Beka.chain_spell(3).to_string(),
        timer: 0.65,
        duration: 1.15,
        is_fever: false,
    });
    // Populate P2 board with colorful connected blobs + garbage
    let sample_colors = [PuyoColor::Ruby, PuyoColor::Mint, PuyoColor::Amber, PuyoColor::Rose];
    for r in 8..13 {
        for c in 0..6 {
            g.p2.grid[r][c] = if r == 8 && c % 2 == 0 {
                Cell::Garbage
            } else {
                Cell::Puyo(sample_colors[(r + c / 2) % 4])
            };
        }
    }
    g.p2.score = 12960;
    g.p2.max_chain = 3;
    g.p2.cleared_total = 31;
    g.p2.fever_orbs = 6;
    g.p2.incoming_garbage = 37;
    // Step 1 frame so active pairs spawn
    for _ in 0..18 {
        g.p1.update(FIXED_DT, PlayerInput::default(), GameMode::VsCpu);
        g.p2.update(FIXED_DT, PlayerInput::default(), GameMode::VsCpu);
    }
    // Re-attach cut-in at peak visibility
    g.p1.cutin = Some(CutIn {
        character: CharacterId::Beka,
        headline: "3 CHAIN!!".to_string(),
        spell: CharacterId::Beka.chain_spell(3).to_string(),
        timer: 0.65,
        duration: 1.15,
        is_fever: false,
    });
    render::render(&g, &assets, &mut frame);
    save("02_vs_cutin.png", &frame);

    // 3. Fever Mode VS screen!
    g.p1.cutin = None;
    g.p1.in_fever = true;
    g.p1.fever_timer = 12.4;
    g.p1.load_fever_seed(6);
    render::render(&g, &assets, &mut frame);
    save("03_fever_mode.png", &frame);

    // 4. Endless Mode (BK-0010 Hardware Diagnostics)
    let mut ge = Game::new();
    ge.start_mode(GameMode::Endless);
    ge.time = 6.5;
    ge.p1.score = 42650;
    ge.high_score_endless = 42650;
    ge.p1.cleared_total = 104; // Tier 4: BK-0010-01!
    ge.p1.max_chain = 5;
    ge.p1.fever_orbs = 4;
    ge.p1.load_fever_seed(4);
    for _ in 0..16 {
        ge.p1.update(FIXED_DT, PlayerInput::default(), GameMode::Endless);
    }
    render::render(&ge, &assets, &mut frame);
    save("04_endless_bk0010.png", &frame);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--render-preview" {
        render_preview_screenshots(Path::new(&args[2]));
        return;
    }

    let event_loop = EventLoop::new().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("event loop error");
}
