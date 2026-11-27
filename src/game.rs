//! Core Compile / Aiky Puyo Puyo Fever falling-block puzzle engine.

use rand::Rng;
use std::collections::VecDeque;

use crate::ai::CpuAi;
use crate::lore::{CharacterId, Expression, tier_for_cleared};

pub const COLS: usize = 6;
pub const TOTAL_ROWS: usize = 13; // row 0 = hidden top buffer; rows 1..=12 = visible board
pub const VISIBLE_ROWS: usize = 12;
pub const DEATH_COL: usize = 2;
pub const DEATH_ROW: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PuyoColor {
    Ruby,   // Elektronika-60 red
    Mint,   // BK-0010 phosphor mint-cyan
    Amber,  // DVK-3 terminal amber-gold
    Rose,   // Compile Heart pastel violet-pink
    Cobalt, // SM-1420 deep sky-blue (Endless Lv6+)
}

impl PuyoColor {
    pub const FOUR: [PuyoColor; 4] = [
        PuyoColor::Ruby,
        PuyoColor::Mint,
        PuyoColor::Amber,
        PuyoColor::Rose,
    ];
    pub const FIVE: [PuyoColor; 5] = [
        PuyoColor::Ruby,
        PuyoColor::Mint,
        PuyoColor::Amber,
        PuyoColor::Rose,
        PuyoColor::Cobalt,
    ];

    /// Main body, highlight, shadow, outline RGB
    pub const fn palette(self) -> ([u8; 3], [u8; 3], [u8; 3], [u8; 3]) {
        match self {
            PuyoColor::Ruby => ([242, 68, 92], [255, 168, 180], [176, 30, 56], [88, 16, 36]),
            PuyoColor::Mint => ([54, 218, 176], [178, 255, 232], [24, 146, 122], [14, 72, 68]),
            PuyoColor::Amber => ([255, 198, 52], [255, 242, 168], [204, 128, 18], [98, 54, 12]),
            PuyoColor::Rose => ([210, 114, 242], [246, 200, 255], [140, 58, 184], [66, 22, 92]),
            PuyoColor::Cobalt => ([76, 152, 255], [184, 220, 255], [38, 86, 194], [18, 42, 102]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Empty,
    Puyo(PuyoColor),
    Garbage, // Parity-Error / Bad-Bit slime (Ojama)
}

#[derive(Debug, Clone, Copy)]
pub struct PairColors {
    pub pivot: PuyoColor,
    pub sat: PuyoColor,
}

#[derive(Debug, Clone, Copy)]
pub struct ActivePair {
    pub pivot_x: i32,
    pub pivot_y: f32, // 0.0 = hidden row, 12.0 = bottom row
    pub rot: u8,      // 0=Up, 1=Right, 2=Down, 3=Left
    pub colors: PairColors,
    pub lock_timer: f32,
    pub quick_flip_timer: f32,
    pub soft_drop_cells: u32,
}

impl ActivePair {
    pub fn sat_offset(rot: u8) -> (i32, i32) {
        match rot & 3 {
            0 => (0, -1),
            1 => (1, 0),
            2 => (0, 1),
            _ => (-1, 0),
        }
    }

    pub fn sat_pos(&self) -> (i32, f32) {
        let (dx, dy) = Self::sat_offset(self.rot);
        (self.pivot_x + dx, self.pivot_y + dy as f32)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FallingBlob {
    pub col: usize,
    pub y: f32,
    pub target_y: f32,
    pub vy: f32,
    pub cell: Cell,
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f32, // board-local pixels (0..96)
    pub y: f32, // board-local pixels (0..192)
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub rgb: [u8; 3],
    pub size: u8,
    pub is_star: bool,
}

#[derive(Debug, Clone)]
pub struct FloatingText {
    pub x: f32, // board-local pixels
    pub y: f32,
    pub text: String,
    pub subtext: Option<String>,
    pub rgb: [u8; 3],
    pub timer: f32,
}

#[derive(Debug, Clone)]
pub struct CutIn {
    pub character: CharacterId,
    pub headline: String,
    pub spell: String,
    pub timer: f32,
    pub duration: f32,
    pub is_fever: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardPhase {
    Spawning,
    Falling,
    Settling,
    Popping,
    DroppingGarbage,
    FeverTransition { entering: bool },
    GameOver,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerInput {
    pub left: bool,
    pub right: bool,
    pub down: bool,
    pub rot_cw: bool,
    pub rot_ccw: bool,
    pub hard_drop: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InputEdge {
    pub prev: PlayerInput,
    pub das_dir: i32,
    pub das_timer: f32,
    pub arr_timer: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    VsCpu,
    Vs2P,
    Endless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppScreen {
    Title,
    Playing,
    Paused,
    MatchResult,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuDifficulty {
    Easy,
    Normal,
    Hard,
}

impl CpuDifficulty {
    pub const fn label(self) -> &'static str {
        match self {
            CpuDifficulty::Easy => "E-60 (EASY)",
            CpuDifficulty::Normal => "DVK-3 (NORMAL)",
            CpuDifficulty::Hard => "SM-1420 (HARD)",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            CpuDifficulty::Easy => CpuDifficulty::Normal,
            CpuDifficulty::Normal => CpuDifficulty::Hard,
            CpuDifficulty::Hard => CpuDifficulty::Easy,
        }
    }
}

pub struct Board {
    pub character: CharacterId,
    pub grid: [[Cell; COLS]; TOTAL_ROWS],
    pub squish: [[f32; COLS]; TOTAL_ROWS],
    pub pop_mask: [[bool; COLS]; TOTAL_ROWS],
    pub active: Option<ActivePair>,
    pub queue: VecDeque<PairColors>,
    pub falling_blobs: Vec<FallingBlob>,
    pub phase: BoardPhase,
    pub phase_timer: f32,

    pub score: u32,
    pub cleared_total: u32,
    pub current_chain: u32,
    pub max_chain: u32,
    pub all_clear_bonus: bool,

    // Nuisance / Ojama system
    pub incoming_garbage: u32,
    pub outgoing_garbage: u32, // drained by Game each tick to send to opponent
    pub nuisance_remainder: u32,

    // Aiky Fever Mode system
    pub fever_orbs: u8, // 0..=7
    pub in_fever: bool,
    pub fever_timer: f32,
    pub fever_chain_level: u32, // starts at 4, escalates as you clear seeds!
    pub pending_fever: bool,
    pub saved_grid: Option<[[Cell; COLS]; TOTAL_ROWS]>,

    // Visual FX & expressions
    pub particles: Vec<Particle>,
    pub popups: Vec<FloatingText>,
    pub cutin: Option<CutIn>,
    pub shake_timer: f32,
    pub expression_timer: f32,
    pub expression_override: Option<Expression>,
    pub game_over_drop_y: f32,
    pub five_colors: bool,

    pub input_edge: InputEdge,
}

impl Board {
    pub fn new(character: CharacterId) -> Self {
        let mut board = Self {
            character,
            grid: [[Cell::Empty; COLS]; TOTAL_ROWS],
            squish: [[0.0; COLS]; TOTAL_ROWS],
            pop_mask: [[false; COLS]; TOTAL_ROWS],
            active: None,
            queue: VecDeque::new(),
            falling_blobs: Vec::new(),
            phase: BoardPhase::Spawning,
            phase_timer: 0.25,
            score: 0,
            cleared_total: 0,
            current_chain: 0,
            max_chain: 0,
            all_clear_bonus: false,
            incoming_garbage: 0,
            outgoing_garbage: 0,
            nuisance_remainder: 0,
            fever_orbs: 0,
            in_fever: false,
            fever_timer: 0.0,
            fever_chain_level: 4,
            pending_fever: false,
            saved_grid: None,
            particles: Vec::new(),
            popups: Vec::new(),
            cutin: None,
            shake_timer: 0.0,
            expression_timer: 0.0,
            expression_override: None,
            game_over_drop_y: 0.0,
            five_colors: false,
            input_edge: InputEdge::default(),
        };
        board.refill_queue();
        board
    }

    pub fn refill_queue(&mut self) {
        let mut rng = rand::rng();
        let palette: &[PuyoColor] = if self.five_colors {
            &PuyoColor::FIVE
        } else {
            &PuyoColor::FOUR
        };
        while self.queue.len() < 4 {
            let pivot = palette[rng.random_range(0..palette.len())];
            let sat = palette[rng.random_range(0..palette.len())];
            self.queue.push_back(PairColors { pivot, sat });
        }
    }

    pub fn expression(&self) -> Expression {
        if self.phase == BoardPhase::GameOver {
            return Expression::Defeat;
        }
        if let Some(exp) = self.expression_override {
            if self.expression_timer > 0.0 {
                return exp;
            }
        }
        if self.is_in_danger() || self.incoming_garbage >= 12 {
            return Expression::Panic;
        }
        if self.in_fever {
            return Expression::Happy;
        }
        Expression::Neutral
    }

    pub fn is_in_danger(&self) -> bool {
        // Any block in row 1..=3 near the death column
        for r in 1..=3 {
            for c in 1..=4 {
                if self.grid[r][c] != Cell::Empty {
                    return true;
                }
            }
        }
        false
    }

    pub fn fall_speed(&self, mode: GameMode) -> f32 {
        if self.in_fever {
            return 2.0;
        }
        match mode {
            GameMode::Endless => tier_for_cleared(self.cleared_total).fall_speed,
            GameMode::VsCpu | GameMode::Vs2P => {
                (1.75 + (self.cleared_total as f32 / 140.0)).min(4.2)
            }
        }
    }

    fn set_expression(&mut self, exp: Expression, duration: f32) {
        self.expression_override = Some(exp);
        self.expression_timer = duration;
    }

    pub fn is_cell_free(&self, col: i32, row: i32) -> bool {
        if col < 0 || col >= COLS as i32 || row >= TOTAL_ROWS as i32 {
            return false;
        }
        if row < 0 {
            return true;
        }
        self.grid[row as usize][col as usize] == Cell::Empty
    }

    fn can_place_pair(&self, px: i32, py: f32, rot: u8) -> bool {
        let (dx, dy) = ActivePair::sat_offset(rot);
        let sx = px + dx;
        let sy = py + dy as f32;

        let check_blob = |x: i32, y: f32| -> bool {
            let r_top = y.floor() as i32;
            let r_bot = if y.fract() > 0.04 {
                y.ceil() as i32
            } else {
                r_top
            };
            self.is_cell_free(x, r_top) && self.is_cell_free(x, r_bot)
        };

        check_blob(px, py) && check_blob(sx, sy)
    }

    pub fn column_floor(&self, col: usize) -> i32 {
        for r in 0..TOTAL_ROWS {
            if self.grid[r][col] != Cell::Empty {
                return r as i32 - 1;
            }
        }
        TOTAL_ROWS as i32 - 1
    }

    /// Computes where pivot and satellite will land individually for ghost preview.
    pub fn ghost_landing_rows(&self) -> Option<((usize, usize), (usize, usize))> {
        let pair = self.active?;
        let px = pair.pivot_x as usize;
        let (sx_i, _) = pair.sat_pos();
        let sx = sx_i as usize;
        let (_, dy) = ActivePair::sat_offset(pair.rot);

        let p_floor = self.column_floor(px).max(0) as usize;
        let s_floor = self.column_floor(sx).max(0) as usize;

        if px == sx {
            // Vertical pair: lower blob lands on floor, upper blob lands 1 above it
            if dy > 0 {
                // sat is below pivot
                Some(((px, s_floor.saturating_sub(1)), (sx, s_floor)))
            } else {
                // pivot is below sat
                Some(((px, p_floor), (sx, p_floor.saturating_sub(1))))
            }
        } else {
            Some(((px, p_floor), (sx, s_floor)))
        }
    }

    fn max_pair_y(&self, px: i32, rot: u8) -> f32 {
        let (dx, dy) = ActivePair::sat_offset(rot);
        let sx = px + dx;
        let p_floor = self.column_floor(px as usize);
        let s_floor = self.column_floor(sx as usize);
        let max_from_p = p_floor;
        let max_from_s = s_floor - dy;
        max_from_p.min(max_from_s).max(0) as f32
    }

    fn try_rotate(&mut self, dir: i32) {
        let Some(mut pair) = self.active else { return };
        let new_rot = ((pair.rot as i32 + dir).rem_euclid(4)) as u8;
        let (ndx, ndy) = ActivePair::sat_offset(new_rot);

        // Kick candidates: in place, horizontal kick away from obstruction, floor kick up, diagonal kick
        let kicks = [
            (0, 0.0),
            (-ndx, 0.0),
            (0, -1.0),
            (-ndx, -1.0),
            (0, -0.5),
        ];

        for &(kx, ky) in &kicks {
            let nx = pair.pivot_x + kx;
            let ny = pair.pivot_y + ky;
            if self.can_place_pair(nx, ny, new_rot) {
                pair.pivot_x = nx;
                pair.pivot_y = ny;
                pair.rot = new_rot;
                pair.quick_flip_timer = 0.0;
                // Slightly refresh lock timer on floor kick for responsive feel
                if ndy == 1 && ky < 0.0 {
                    pair.lock_timer = (pair.lock_timer - 0.12).max(0.0);
                }
                self.active = Some(pair);
                return;
            }
        }

        // Authentic Puyo Puyo 180-degree double-tap quick-flip when trapped in a 1-wide well!
        if pair.quick_flip_timer > 0.0 {
            let flip_rot = (pair.rot + 2) & 3;
            let (_, fdy) = ActivePair::sat_offset(flip_rot);
            let ny = if fdy == 1 && !self.can_place_pair(pair.pivot_x, pair.pivot_y, flip_rot) {
                pair.pivot_y - 1.0
            } else {
                pair.pivot_y
            };
            if self.can_place_pair(pair.pivot_x, ny, flip_rot) {
                pair.pivot_y = ny;
                pair.rot = flip_rot;
                pair.quick_flip_timer = 0.0;
                self.active = Some(pair);
            }
        } else {
            pair.quick_flip_timer = 0.28;
            self.active = Some(pair);
        }
    }

    fn lock_active_pair(&mut self) {
        let Some(pair) = self.active.take() else { return };
        let px = pair.pivot_x.clamp(0, COLS as i32 - 1) as usize;
        let py = pair.pivot_y.round().clamp(0.0, (TOTAL_ROWS - 1) as f32) as usize;
        let (sx_i, sy_f) = pair.sat_pos();
        let sx = sx_i.clamp(0, COLS as i32 - 1) as usize;
        let sy = sy_f.round().clamp(0.0, (TOTAL_ROWS - 1) as f32) as usize;

        if self.grid[py][px] == Cell::Empty {
            self.grid[py][px] = Cell::Puyo(pair.colors.pivot);
        }
        if self.grid[sy][sx] == Cell::Empty {
            self.grid[sy][sx] = Cell::Puyo(pair.colors.sat);
        }

        self.score = self.score.saturating_add(pair.soft_drop_cells);
        self.current_chain = 0;
        self.begin_settling();
    }

    fn begin_settling(&mut self) {
        self.falling_blobs.clear();
        for col in 0..COLS {
            let mut write_row = TOTAL_ROWS - 1;
            for r in (0..TOTAL_ROWS).rev() {
                let cell = self.grid[r][col];
                if cell != Cell::Empty {
                    if r < write_row {
                        self.grid[r][col] = Cell::Empty;
                        self.falling_blobs.push(FallingBlob {
                            col,
                            y: r as f32,
                            target_y: write_row as f32,
                            vy: 6.0,
                            cell,
                        });
                    } else {
                        // Already resting; give a little squish if newly locked
                        self.squish[r][col] = self.squish[r][col].max(0.45);
                    }
                    if write_row > 0 {
                        write_row -= 1;
                    }
                }
            }
        }

        if self.falling_blobs.is_empty() {
            self.check_matches_or_advance();
        } else {
            self.phase = BoardPhase::Settling;
            self.phase_timer = 0.0;
        }
    }

    fn check_matches_or_advance(&mut self) {
        self.pop_mask = [[false; COLS]; TOTAL_ROWS];
        let mut visited = [[false; COLS]; TOTAL_ROWS];
        let mut groups: Vec<(PuyoColor, Vec<(usize, usize)>)> = Vec::new();

        // Only visible rows (1..TOTAL_ROWS) participate in matching
        for r in 1..TOTAL_ROWS {
            for c in 0..COLS {
                if visited[r][c] {
                    continue;
                }
                if let Cell::Puyo(color) = self.grid[r][c] {
                    let mut stack = vec![(r, c)];
                    let mut comp = Vec::new();
                    visited[r][c] = true;
                    while let Some((cr, cc)) = stack.pop() {
                        comp.push((cr, cc));
                        for (dr, dc) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                            let nr = cr as i32 + dr;
                            let nc = cc as i32 + dc;
                            if nr >= 1 && nr < TOTAL_ROWS as i32 && nc >= 0 && nc < COLS as i32 {
                                let (nr, nc) = (nr as usize, nc as usize);
                                if !visited[nr][nc] && self.grid[nr][nc] == Cell::Puyo(color) {
                                    visited[nr][nc] = true;
                                    stack.push((nr, nc));
                                }
                            }
                        }
                    }
                    if comp.len() >= 4 {
                        for &(pr, pc) in &comp {
                            self.pop_mask[pr][pc] = true;
                        }
                        groups.push((color, comp));
                    }
                }
            }
        }

        if groups.is_empty() {
            self.finish_resolution();
            return;
        }

        // Also pop orthogonally adjacent Garbage blocks!
        let mut garbage_popped = 0u32;
        for r in 1..TOTAL_ROWS {
            for c in 0..COLS {
                if self.grid[r][c] == Cell::Garbage {
                    let touches = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .any(|(dr, dc)| {
                            let nr = r as i32 + dr;
                            let nc = c as i32 + dc;
                            nr >= 1
                                && nr < TOTAL_ROWS as i32
                                && nc >= 0
                                && nc < COLS as i32
                                && self.pop_mask[nr as usize][nc as usize]
                                && matches!(self.grid[nr as usize][nc as usize], Cell::Puyo(_))
                        });
                    if touches {
                        self.pop_mask[r][c] = true;
                        garbage_popped += 1;
                    }
                }
            }
        }

        self.current_chain += 1;
        if self.current_chain > self.max_chain {
            self.max_chain = self.current_chain;
        }

        // Authentic Compile / Aiky chain scoring
        let mut total_puyos = 0u32;
        let mut distinct_colors = Vec::new();
        let mut group_bonus = 0u32;
        let mut center_x = 0.0f32;
        let mut center_y = 0.0f32;

        for (color, comp) in &groups {
            let sz = comp.len() as u32;
            total_puyos += sz;
            if !distinct_colors.contains(color) {
                distinct_colors.push(*color);
            }
            group_bonus += match sz {
                0..=4 => 0,
                5 => 2,
                6 => 3,
                7 => 4,
                8 => 5,
                9 => 6,
                10 => 7,
                _ => 10,
            };
            for &(r, c) in comp {
                center_x += c as f32 * 16.0 + 8.0;
                center_y += (r - 1) as f32 * 16.0 + 8.0;
            }
        }

        if total_puyos > 0 {
            center_x /= total_puyos as f32;
            center_y /= total_puyos as f32;
        }

        let chain_power: u32 = match self.current_chain {
            1 => 0,
            2 => 8,
            3 => 16,
            4 => 32,
            5 => 64,
            6 => 96,
            7 => 128,
            8 => 160,
            9 => 192,
            10 => 224,
            n => 224 + (n - 10) * 32,
        };
        let color_bonus: u32 = match distinct_colors.len() {
            0 | 1 => 0,
            2 => 3,
            3 => 6,
            4 => 12,
            _ => 24,
        };

        let mult = (chain_power + color_bonus + group_bonus).clamp(1, 999);
        let fever_mult = if self.in_fever { 2 } else { 1 };
        let step_score = 10 * total_puyos * mult * fever_mult;

        self.score = self.score.saturating_add(step_score);
        self.cleared_total = self.cleared_total.saturating_add(total_puyos + garbage_popped);

        // Nuisance / Ojama calculation + Offsetting (Sousai) + Fever Orbs
        let raw_nuisance = (step_score + self.nuisance_remainder) / 70;
        self.nuisance_remainder = (step_score + self.nuisance_remainder) % 70;
        let bonus_nuisance = if self.all_clear_bonus {
            self.all_clear_bonus = false;
            30
        } else {
            0
        };
        let total_nuisance = raw_nuisance + bonus_nuisance;

        let mut offset_happened = false;
        if total_nuisance > 0 {
            let canceled = total_nuisance.min(self.incoming_garbage);
            if canceled > 0 {
                self.incoming_garbage -= canceled;
                offset_happened = true;
                if !self.in_fever {
                    self.add_fever_orb(1);
                }
            }
            let sent = total_nuisance - canceled;
            if sent > 0 {
                self.outgoing_garbage += sent;
            }
        }

        // In Fever mode, chaining extends the Fever timer!
        if self.in_fever {
            let ext = if self.current_chain >= 3 { 1.25 } else { 0.75 };
            self.fever_timer = (self.fever_timer + ext).min(24.0);
        } else if self.current_chain >= 2 {
            // Reward multi-chains with Fever gauge charge too!
            self.add_fever_orb(1);
        }

        // Visual flair: floating chain popup + anime character cut-in!
        let info = self.character.info();
        let chain_label = if self.current_chain >= 2 {
            format!("{} CHAIN!", self.current_chain)
        } else if offset_happened {
            info.offset_shout.to_string()
        } else {
            format!("+{}", step_score)
        };
        let sub = if self.current_chain >= 2 {
            Some(self.character.chain_spell(self.current_chain).to_string())
        } else {
            None
        };

        self.popups.push(FloatingText {
            x: center_x.clamp(22.0, 74.0),
            y: center_y.clamp(16.0, 172.0),
            text: chain_label,
            subtext: sub,
            rgb: if self.current_chain >= 3 {
                [255, 240, 110]
            } else {
                info.light_rgb
            },
            timer: 1.05,
        });

        if self.current_chain >= 2 {
            self.cutin = Some(CutIn {
                character: self.character,
                headline: format!("{} CHAIN!!", self.current_chain),
                spell: self.character.chain_spell(self.current_chain).to_string(),
                timer: 1.15,
                duration: 1.15,
                is_fever: self.in_fever,
            });
            self.set_expression(Expression::Attack, 1.4);
            self.shake_timer = (0.12 + 0.04 * self.current_chain as f32).min(0.4);
        } else {
            self.set_expression(Expression::Happy, 0.75);
        }

        self.phase = BoardPhase::Popping;
        self.phase_timer = 0.34;
    }

    fn add_fever_orb(&mut self, amount: u8) {
        if self.in_fever {
            return;
        }
        self.fever_orbs = (self.fever_orbs + amount).min(7);
        if self.fever_orbs >= 7 {
            self.pending_fever = true;
        }
    }

    fn execute_pop(&mut self) {
        let mut rng = rand::rng();
        for r in 1..TOTAL_ROWS {
            for c in 0..COLS {
                if self.pop_mask[r][c] {
                    let rgb = match self.grid[r][c] {
                        Cell::Puyo(col) => col.palette().0,
                        Cell::Garbage => [210, 224, 220],
                        Cell::Empty => [255, 255, 255],
                    };
                    let cx = c as f32 * 16.0 + 8.0;
                    let cy = (r - 1) as f32 * 16.0 + 8.0;
                    for i in 0..7 {
                        let angle = (i as f32 / 7.0) * std::f32::consts::TAU
                            + rng.random_range(-0.3..0.3);
                        let speed = rng.random_range(28.0..74.0);
                        self.particles.push(Particle {
                            x: cx,
                            y: cy,
                            vx: angle.cos() * speed,
                            vy: angle.sin() * speed - 18.0,
                            life: rng.random_range(0.32..0.58),
                            rgb: if i % 3 == 0 { [255, 255, 245] } else { rgb },
                            size: if i % 2 == 0 { 3 } else { 2 },
                            is_star: i % 3 == 0,
                        });
                    }
                    self.grid[r][c] = Cell::Empty;
                    self.pop_mask[r][c] = false;
                }
            }
        }
        self.begin_settling();
    }

    fn is_board_empty(&self) -> bool {
        for r in 0..TOTAL_ROWS {
            for c in 0..COLS {
                if self.grid[r][c] != Cell::Empty {
                    return false;
                }
            }
        }
        true
    }

    fn finish_resolution(&mut self) {
        // Check All Clear!
        if self.current_chain > 0 && self.is_board_empty() {
            self.score = self.score.saturating_add(2100);
            self.all_clear_bonus = true;
            self.popups.push(FloatingText {
                x: 48.0,
                y: 72.0,
                text: "ALL CLEAR!!".to_string(),
                subtext: Some("000000 OCTAL!".to_string()),
                rgb: [255, 244, 128],
                timer: 1.5,
            });
            if !self.in_fever {
                self.add_fever_orb(2);
            }
        }

        // In Fever Mode: if a chain happened, drop the next Fever seed!
        if self.in_fever {
            if self.fever_timer <= 0.0 {
                // Exit Fever back to saved board
                self.phase = BoardPhase::FeverTransition { entering: false };
                self.phase_timer = 0.45;
                return;
            }
            if self.current_chain > 0 {
                // Escalate seed difficulty if we popped >= 2 chains!
                if self.current_chain >= 2 {
                    self.fever_chain_level = (self.fever_chain_level + 1).min(7);
                }
                self.load_fever_seed(self.fever_chain_level);
                self.current_chain = 0;
                self.phase = BoardPhase::Spawning;
                self.phase_timer = 0.22;
                return;
            }
        }

        // Enter Fever Mode if 7 orbs reached!
        if self.pending_fever && !self.in_fever {
            self.pending_fever = false;
            self.fever_orbs = 0;
            self.saved_grid = Some(self.grid);
            self.phase = BoardPhase::FeverTransition { entering: true };
            self.phase_timer = 0.55;
            self.cutin = Some(CutIn {
                character: self.character,
                headline: "FEVER MODE!!".to_string(),
                spell: self.character.info().fever_shout.to_string(),
                timer: 1.35,
                duration: 1.35,
                is_fever: true,
            });
            self.set_expression(Expression::Happy, 2.0);
            return;
        }

        // Drop incoming nuisance blocks if we did NOT chain this turn (and not in Fever)
        if !self.in_fever && self.current_chain == 0 && self.incoming_garbage > 0 {
            self.drop_garbage_wave();
            return;
        }

        // Check Death Condition at (DEATH_COL, DEATH_ROW)
        if self.grid[DEATH_ROW][DEATH_COL] != Cell::Empty {
            if self.in_fever {
                // Topping out in Fever simply refreshes a fresh seed!
                self.load_fever_seed(self.fever_chain_level.max(4));
            } else {
                self.phase = BoardPhase::GameOver;
                self.phase_timer = 0.0;
                self.game_over_drop_y = 0.0;
                self.shake_timer = 0.45;
                return;
            }
        }

        self.phase = BoardPhase::Spawning;
        self.phase_timer = 0.12;
    }

    fn drop_garbage_wave(&mut self) {
        let wave = self.incoming_garbage.min(30); // max 5 rows per wave
        self.incoming_garbage -= wave;
        if wave == 0 {
            self.phase = BoardPhase::Spawning;
            self.phase_timer = 0.12;
            return;
        }

        let full_rows = (wave / COLS as u32) as usize;
        let rem = (wave % COLS as u32) as usize;
        let mut rng = rand::rng();

        let mut col_counts = [full_rows; COLS];
        let mut cols: Vec<usize> = (0..COLS).collect();
        for _ in 0..rem {
            let idx = rng.random_range(0..cols.len());
            let c = cols.remove(idx);
            col_counts[c] += 1;
        }

        self.falling_blobs.clear();
        for (c, &count) in col_counts.iter().enumerate() {
            let mut floor = self.column_floor(c);
            for i in 0..count {
                if floor < 0 {
                    break;
                }
                self.falling_blobs.push(FallingBlob {
                    col: c,
                    y: -(i as f32) - 1.0 - rng.random_range(0.0..0.4),
                    target_y: floor as f32,
                    vy: 9.0,
                    cell: Cell::Garbage,
                });
                floor -= 1;
            }
        }

        self.shake_timer = (0.1 + wave as f32 * 0.01).min(0.35);
        self.set_expression(Expression::Panic, 0.9);
        self.phase = BoardPhase::DroppingGarbage;
        self.phase_timer = 0.0;
    }

    /// Loads a mathematically verified staircase Fever Chain Seed (4..=7 chain!).
    /// Dropping 1 matching blob on column 0 (matching the color at (0, 12)) ignites the full cascade!
    pub fn load_fever_seed(&mut self, target_chain: u32) {
        self.grid = [[Cell::Empty; COLS]; TOTAL_ROWS];
        self.squish = [[0.0; COLS]; TOTAL_ROWS];
        self.pop_mask = [[false; COLS]; TOTAL_ROWS];
        self.falling_blobs.clear();

        let mut rng = rand::rng();
        let mut colors = PuyoColor::FOUR;
        // Fisher-Yates shuffle
        for i in (1..colors.len()).rev() {
            let j = rng.random_range(0..=i);
            colors.swap(i, j);
        }
        let c0 = colors[0];
        let c1 = colors[1];
        let c2 = colors[2];
        let c3 = colors[3];

        // Verified right-moving staircase:
        // Col 0: (12)=c0, (11)=c0  [needs 1 c0 on col 0 to combine with (1,12)=c0!]
        // Col 1: (12)=c0, (11)=c1, (10)=c1, (9)=c1
        // Col 2: (12)=c1, (11)=c2, (10)=c2, (9)=c2
        // Col 3: (12)=c2, (11)=c3, (10)=c3, (9)=c3
        // Col 4: (12)=c3, ...
        let chain_len = target_chain.clamp(4, 7) as usize;
        let seq = [c0, c1, c2, c3, c0, c1, c2];

        // Col 0 base: 2 of seq[0]
        self.grid[12][0] = Cell::Puyo(seq[0]);
        self.grid[11][0] = Cell::Puyo(seq[0]);

        // Columns 1..=min(chain_len, 5):
        // Step k (1..=5) pops seq[k-1] when col (k-1)'s 3 blobs drop to join (k, 12).
        let steps_bottom = chain_len.min(5);
        for col in 1..=steps_bottom {
            let base_c = seq[col - 1];
            self.grid[12][col] = Cell::Puyo(base_c);
            if col < chain_len && col < 5 {
                let top_c = seq[col];
                self.grid[11][col] = Cell::Puyo(top_c);
                self.grid[10][col] = Cell::Puyo(top_c);
                self.grid[9][col] = Cell::Puyo(top_c);
            }
        }

        // Step 6 return: (5,11..10)=seq[5] & (4,8..7)=seq[5] meet at (4..5, 12..11) after step 5!
        if chain_len >= 6 {
            self.grid[11][5] = Cell::Puyo(seq[5]);
            self.grid[10][5] = Cell::Puyo(seq[5]);
            self.grid[8][4] = Cell::Puyo(seq[5]);
            self.grid[7][4] = Cell::Puyo(seq[5]);
        }
        // Step 7 return: (3,8..7)=seq[6] waits at (3,12..11) after step 4, then (4,6..5)=seq[6]
        // lands at (4,12..11) right after step 6 pops!
        if chain_len >= 7 {
            let c7 = seq[6];
            self.grid[8][3] = Cell::Puyo(c7);
            self.grid[7][3] = Cell::Puyo(c7);
            self.grid[6][4] = Cell::Puyo(c7);
            self.grid[5][4] = Cell::Puyo(c7);
        }

        // Guarantee next pair contains trigger color c0 so the player can pop right away!
        self.queue.push_front(PairColors {
            pivot: c0,
            sat: colors[rng.random_range(0..4)],
        });
        while self.queue.len() > 4 {
            self.queue.pop_back();
        }
    }

    pub fn update(&mut self, dt: f32, input: PlayerInput, mode: GameMode) {
        if mode == GameMode::Endless {
            self.five_colors = tier_for_cleared(self.cleared_total).five_colors;
        } else {
            self.five_colors = false;
        }

        // Update timers & FX
        if self.shake_timer > 0.0 {
            self.shake_timer = (self.shake_timer - dt).max(0.0);
        }
        if self.expression_timer > 0.0 {
            self.expression_timer = (self.expression_timer - dt).max(0.0);
        }
        if let Some(ref mut ci) = self.cutin {
            ci.timer -= dt;
            if ci.timer <= 0.0 {
                self.cutin = None;
            }
        }
        for r in 0..TOTAL_ROWS {
            for c in 0..COLS {
                if self.squish[r][c] > 0.0 {
                    self.squish[r][c] = (self.squish[r][c] - dt * 3.8).max(0.0);
                }
            }
        }
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 120.0 * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);

        for pop in &mut self.popups {
            pop.y -= 18.0 * dt;
            pop.timer -= dt;
        }
        self.popups.retain(|p| p.timer > 0.0);

        // Fever countdown runs during active play phases
        if self.in_fever && matches!(self.phase, BoardPhase::Falling | BoardPhase::Spawning) {
            self.fever_timer = (self.fever_timer - dt).max(0.0);
            if self.fever_timer <= 0.0 && self.phase == BoardPhase::Spawning {
                self.phase = BoardPhase::FeverTransition { entering: false };
                self.phase_timer = 0.45;
                return;
            }
        }

        match self.phase {
            BoardPhase::Spawning => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.refill_queue();
                    let colors = self.queue.pop_front().unwrap();
                    self.refill_queue();
                    let pair = ActivePair {
                        pivot_x: DEATH_COL as i32,
                        pivot_y: 1.0,
                        rot: 0,
                        colors,
                        lock_timer: 0.0,
                        quick_flip_timer: 0.0,
                        soft_drop_cells: 0,
                    };
                    if self.grid[DEATH_ROW][DEATH_COL] != Cell::Empty {
                        if self.in_fever {
                            self.load_fever_seed(self.fever_chain_level.max(4));
                        } else {
                            self.phase = BoardPhase::GameOver;
                            self.shake_timer = 0.4;
                            return;
                        }
                    }
                    self.active = Some(pair);
                    self.phase = BoardPhase::Falling;
                }
            }
            BoardPhase::Falling => {
                self.update_falling(dt, input, mode);
            }
            BoardPhase::Settling | BoardPhase::DroppingGarbage => {
                let mut still_falling = false;
                for blob in &mut self.falling_blobs {
                    blob.vy = (blob.vy + 46.0 * dt).min(28.0);
                    blob.y += blob.vy * dt;
                    if blob.y >= blob.target_y {
                        blob.y = blob.target_y;
                        let r = blob.target_y as usize;
                        if r < TOTAL_ROWS {
                            self.grid[r][blob.col] = blob.cell;
                            self.squish[r][blob.col] = 1.0;
                        }
                    } else {
                        still_falling = true;
                    }
                }
                self.falling_blobs.retain(|b| b.y < b.target_y);
                if !still_falling {
                    if self.phase == BoardPhase::DroppingGarbage {
                        if self.grid[DEATH_ROW][DEATH_COL] != Cell::Empty {
                            self.phase = BoardPhase::GameOver;
                            self.shake_timer = 0.45;
                        } else {
                            self.phase = BoardPhase::Spawning;
                            self.phase_timer = 0.14;
                        }
                    } else {
                        self.check_matches_or_advance();
                    }
                }
            }
            BoardPhase::Popping => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.execute_pop();
                }
            }
            BoardPhase::FeverTransition { entering } => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    if entering {
                        self.in_fever = true;
                        self.fever_timer = 15.0;
                        self.fever_chain_level = 4;
                        self.load_fever_seed(4);
                        self.phase = BoardPhase::Spawning;
                        self.phase_timer = 0.18;
                    } else {
                        self.in_fever = false;
                        self.fever_timer = 0.0;
                        if let Some(saved) = self.saved_grid.take() {
                            self.grid = saved;
                        }
                        self.active = None;
                        self.phase = BoardPhase::Spawning;
                        self.phase_timer = 0.2;
                    }
                }
            }
            BoardPhase::GameOver => {
                self.phase_timer += dt;
                self.game_over_drop_y += (120.0 + self.phase_timer * 260.0) * dt;
            }
        }

        self.input_edge.prev = input;
    }

    fn update_falling(&mut self, dt: f32, input: PlayerInput, mode: GameMode) {
        let rot_cw_pressed = input.rot_cw && !self.input_edge.prev.rot_cw;
        let rot_ccw_pressed = input.rot_ccw && !self.input_edge.prev.rot_ccw;
        let hard_drop_pressed = input.hard_drop && !self.input_edge.prev.hard_drop;

        // Horizontal movement with crisp arcade DAS / ARR
        let move_dir = if input.left && !input.right {
            -1
        } else if input.right && !input.left {
            1
        } else {
            0
        };

        let mut step_x = 0;
        if move_dir == 0 {
            self.input_edge.das_dir = 0;
            self.input_edge.das_timer = 0.0;
            self.input_edge.arr_timer = 0.0;
        } else if move_dir != self.input_edge.das_dir {
            self.input_edge.das_dir = move_dir;
            self.input_edge.das_timer = 0.0;
            self.input_edge.arr_timer = 0.0;
            step_x = move_dir;
        } else {
            self.input_edge.das_timer += dt;
            if self.input_edge.das_timer >= 0.16 {
                self.input_edge.arr_timer += dt;
                if self.input_edge.arr_timer >= 0.055 {
                    self.input_edge.arr_timer -= 0.055;
                    step_x = move_dir;
                }
            }
        }

        if step_x != 0 {
            if let Some(pair) = self.active {
                if self.can_place_pair(pair.pivot_x + step_x, pair.pivot_y, pair.rot) {
                    self.active.as_mut().unwrap().pivot_x += step_x;
                }
            }
        }

        if rot_cw_pressed {
            self.try_rotate(1);
        } else if rot_ccw_pressed {
            self.try_rotate(-1);
        }

        if hard_drop_pressed {
            if let Some(mut pair) = self.active {
                let max_y = self.max_pair_y(pair.pivot_x, pair.rot);
                let dropped = (max_y - pair.pivot_y).max(0.0) as u32;
                pair.pivot_y = max_y;
                pair.soft_drop_cells += dropped * 2;
                self.active = Some(pair);
                self.lock_active_pair();
                return;
            }
        }

        let base_speed = self.fall_speed(mode);
        let speed = if input.down {
            base_speed.max(13.5)
        } else {
            base_speed
        };

        if let Some(mut pair) = self.active {
            if pair.quick_flip_timer > 0.0 {
                pair.quick_flip_timer = (pair.quick_flip_timer - dt).max(0.0);
            }

            let old_row = pair.pivot_y.floor() as i32;
            let max_y = self.max_pair_y(pair.pivot_x, pair.rot);
            let next_y = pair.pivot_y + speed * dt;

            if next_y >= max_y {
                pair.pivot_y = max_y;
                pair.lock_timer += dt;
                let lock_threshold = if input.down { 0.05 } else { 0.36 };
                if pair.lock_timer >= lock_threshold {
                    self.active = Some(pair);
                    self.lock_active_pair();
                    return;
                }
            } else {
                pair.pivot_y = next_y;
                pair.lock_timer = 0.0;
                if input.down {
                    let new_row = pair.pivot_y.floor() as i32;
                    if new_row > old_row {
                        pair.soft_drop_cells += (new_row - old_row) as u32;
                    }
                }
            }
            self.active = Some(pair);
        }
    }
}

pub struct Game {
    pub screen: AppScreen,
    pub mode: GameMode,
    pub difficulty: CpuDifficulty,
    pub title_cursor: usize, // 0=VS CPU, 1=2P VS, 2=ENDLESS, 3=DIFFICULTY
    pub time: f32,

    pub p1: Board,
    pub p2: Board,
    pub cpu: CpuAi,

    pub p1_wins: u32,
    pub p2_wins: u32,
    pub winner: Option<usize>, // Some(0) = P1, Some(1) = P2
    pub high_score_endless: u32,
}

impl Game {
    pub fn new() -> Self {
        Self {
            screen: AppScreen::Title,
            mode: GameMode::VsCpu,
            difficulty: CpuDifficulty::Normal,
            title_cursor: 0,
            time: 0.0,
            p1: Board::new(CharacterId::Beka),
            p2: Board::new(CharacterId::Dvk),
            cpu: CpuAi::new(CpuDifficulty::Normal),
            p1_wins: 0,
            p2_wins: 0,
            winner: None,
            high_score_endless: 0,
        }
    }

    pub fn start_mode(&mut self, mode: GameMode) {
        self.mode = mode;
        self.p1_wins = 0;
        self.p2_wins = 0;
        self.start_round();
    }

    pub fn start_round(&mut self) {
        self.p1 = Board::new(CharacterId::Beka);
        self.p2 = Board::new(CharacterId::Dvk);
        self.cpu = CpuAi::new(self.difficulty);
        self.winner = None;
        self.screen = AppScreen::Playing;
    }

    pub fn update(&mut self, dt: f32, p1_input: PlayerInput, p2_input: PlayerInput) {
        self.time += dt;

        if self.screen != AppScreen::Playing {
            return;
        }

        match self.mode {
            GameMode::Endless => {
                self.p1.update(dt, p1_input, GameMode::Endless);
                self.p1.outgoing_garbage = 0; // no opponent in endless
                if self.p1.score > self.high_score_endless {
                    self.high_score_endless = self.p1.score;
                }
                if self.p1.phase == BoardPhase::GameOver && self.p1.phase_timer > 1.35 {
                    self.winner = None;
                    self.screen = AppScreen::MatchResult;
                }
            }
            GameMode::VsCpu | GameMode::Vs2P => {
                let effective_p2_input = if self.mode == GameMode::VsCpu {
                    self.cpu.update(dt, &self.p2)
                } else {
                    p2_input
                };

                self.p1.update(dt, p1_input, self.mode);
                self.p2.update(dt, effective_p2_input, self.mode);

                // Route outgoing garbage between opponents
                if self.p1.outgoing_garbage > 0 {
                    self.p2.incoming_garbage += self.p1.outgoing_garbage;
                    self.p1.outgoing_garbage = 0;
                }
                if self.p2.outgoing_garbage > 0 {
                    self.p1.incoming_garbage += self.p2.outgoing_garbage;
                    self.p2.outgoing_garbage = 0;
                }

                // Check round end
                if self.p1.phase == BoardPhase::GameOver && self.p1.phase_timer > 1.35 {
                    self.p2_wins += 1;
                    self.winner = Some(1);
                    self.p2.set_expression(Expression::Victory, 10.0);
                    self.screen = AppScreen::MatchResult;
                } else if self.p2.phase == BoardPhase::GameOver && self.p2.phase_timer > 1.35 {
                    self.p1_wins += 1;
                    self.winner = Some(0);
                    self.p1.set_expression(Expression::Victory, 10.0);
                    self.screen = AppScreen::MatchResult;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fever_seeds_trigger_exact_cascading_chains() {
        for target in 4..=7 {
            let mut b = Board::new(CharacterId::Beka);
            b.in_fever = true;
            b.fever_timer = 15.0;
            b.load_fever_seed(target);

            // Identify trigger color at (12, 0) and drop one matching blob on col 0!
            let trigger_color = match b.grid[12][0] {
                Cell::Puyo(c) => c,
                other => panic!("Expected Puyo at (12,0), got {:?}", other),
            };
            b.grid[10][0] = Cell::Puyo(trigger_color);
            b.current_chain = 0;
            b.begin_settling();

            // Step until the chain finishes and resets (or reaches Spawning)
            let mut max_seen = 0;
            for _ in 0..600 {
                b.update(1.0 / 60.0, PlayerInput::default(), GameMode::VsCpu);
                max_seen = max_seen.max(b.current_chain);
                if b.phase == BoardPhase::Spawning {
                    break;
                }
            }
            assert_eq!(
                max_seen, target,
                "Fever seed {} should trigger an exact {}-chain, got {}",
                target, target, max_seen
            );
        }
    }

    #[test]
    fn offsetting_cancels_incoming_garbage_and_charges_fever() {
        let mut b = Board::new(CharacterId::Beka);
        b.incoming_garbage = 20;
        // Build a 4-group of Ruby at bottom left
        for r in 9..=12 {
            b.grid[r][0] = Cell::Puyo(PuyoColor::Ruby);
        }
        b.check_matches_or_advance();
        assert_eq!(b.current_chain, 1);
        // 4 puyos * 10 = 40 pts -> not enough for 70 yet; test a 2-chain!
        let mut b2 = Board::new(CharacterId::Beka);
        b2.incoming_garbage = 5;
        b2.load_fever_seed(4);
        let trig = match b2.grid[12][0] {
            Cell::Puyo(c) => c,
            _ => unreachable!(),
        };
        b2.grid[10][0] = Cell::Puyo(trig);
        b2.begin_settling();
        for _ in 0..400 {
            b2.update(1.0 / 60.0, PlayerInput::default(), GameMode::VsCpu);
            if b2.phase == BoardPhase::Spawning {
                break;
            }
        }
        assert_eq!(b2.incoming_garbage, 0, "4-chain should offset all 5 garbage");
        assert!(b2.outgoing_garbage > 0, "excess nuisance should be sent to opponent");
        assert!(b2.fever_orbs > 0, "offsetting/chaining should charge fever orbs");
    }
}
