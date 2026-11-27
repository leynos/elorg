//! CPU rival AI for DVK-senpai (evaluates placements for chains, adjacency, and safety).

use crate::game::{ActivePair, Board, BoardPhase, COLS, Cell, CpuDifficulty, DEATH_COL, PlayerInput, TOTAL_ROWS};

pub struct CpuAi {
    pub difficulty: CpuDifficulty,
    target: Option<(i32, u8)>, // (target_pivot_x, target_rot)
    think_timer: f32,
    action_timer: f32,
    last_pair_signature: Option<(u8, u8, u32)>,
}

impl CpuAi {
    pub fn new(difficulty: CpuDifficulty) -> Self {
        Self {
            difficulty,
            target: None,
            think_timer: 0.2,
            action_timer: 0.0,
            last_pair_signature: None,
        }
    }

    pub fn update(&mut self, dt: f32, board: &Board) -> PlayerInput {
        let mut out = PlayerInput::default();
        if board.phase != BoardPhase::Falling {
            self.target = None;
            self.last_pair_signature = None;
            return out;
        }

        let Some(pair) = board.active else { return out };
        let sig = (
            pair.colors.pivot as u8,
            pair.colors.sat as u8,
            board.cleared_total,
        );

        if self.target.is_none() || self.last_pair_signature != Some(sig) {
            self.last_pair_signature = Some(sig);
            self.target = Some(self.choose_best_move(board, pair));
            self.think_timer = match self.difficulty {
                CpuDifficulty::Easy => 0.34,
                CpuDifficulty::Normal => 0.18,
                CpuDifficulty::Hard => 0.07,
            };
            self.action_timer = 0.0;
        }

        if self.think_timer > 0.0 {
            self.think_timer -= dt;
            return out;
        }

        self.action_timer -= dt;
        if self.action_timer > 0.0 {
            return out;
        }

        let step_delay = match self.difficulty {
            CpuDifficulty::Easy => 0.14,
            CpuDifficulty::Normal => 0.085,
            CpuDifficulty::Hard => 0.045,
        };

        let (tx, trot) = self.target.unwrap();
        if pair.rot != trot {
            let cw_dist = (trot + 4 - pair.rot) & 3;
            if cw_dist <= 2 {
                out.rot_cw = true;
            } else {
                out.rot_ccw = true;
            }
            self.action_timer = step_delay;
        } else if pair.pivot_x < tx {
            out.right = true;
            self.action_timer = step_delay;
        } else if pair.pivot_x > tx {
            out.left = true;
            self.action_timer = step_delay;
        } else {
            // Aligned! Soft drop (or gentle drop on Easy)
            out.down = match self.difficulty {
                CpuDifficulty::Easy => pair.pivot_y > 3.5,
                CpuDifficulty::Normal | CpuDifficulty::Hard => true,
            };
        }

        out
    }

    fn choose_best_move(&self, board: &Board, pair: ActivePair) -> (i32, u8) {
        let mut best_move = (DEATH_COL as i32, 0u8);
        let mut best_score = f32::NEG_INFINITY;

        for rot in 0..4u8 {
            let (dx, dy) = ActivePair::sat_offset(rot);
            for px in 0..COLS as i32 {
                let sx = px + dx;
                if sx < 0 || sx >= COLS as i32 {
                    continue;
                }
                if let Some(score) = self.evaluate_placement(board, pair, px as usize, sx as usize, dy) {
                    if score > best_score {
                        best_score = score;
                        best_move = (px, rot);
                    }
                }
            }
        }
        best_move
    }

    fn evaluate_placement(
        &self,
        board: &Board,
        pair: ActivePair,
        px: usize,
        sx: usize,
        dy: i32,
    ) -> Option<f32> {
        let mut g = board.grid;

        let drop_into = |grid: &mut [[Cell; COLS]; TOTAL_ROWS], col: usize, cell: Cell| -> Option<usize> {
            for r in (0..TOTAL_ROWS).rev() {
                if grid[r][col] == Cell::Empty {
                    grid[r][col] = cell;
                    return Some(r);
                }
            }
            None
        };

        // Drop lower blob first if vertical
        if px == sx && dy > 0 {
            drop_into(&mut g, sx, Cell::Puyo(pair.colors.sat))?;
            drop_into(&mut g, px, Cell::Puyo(pair.colors.pivot))?;
        } else {
            drop_into(&mut g, px, Cell::Puyo(pair.colors.pivot))?;
            drop_into(&mut g, sx, Cell::Puyo(pair.colors.sat))?;
        }

        let (chains, popped) = simulate_chains(&mut g);

        // Compute column heights & color adjacency after resolution
        let mut heights = [0i32; COLS];
        let mut adj_score = 0.0f32;
        for c in 0..COLS {
            for r in 0..TOTAL_ROWS {
                if g[r][c] != Cell::Empty {
                    heights[c] = (TOTAL_ROWS - r) as i32;
                    break;
                }
            }
            for r in 1..TOTAL_ROWS {
                if let Cell::Puyo(col) = g[r][c] {
                    if r + 1 < TOTAL_ROWS && g[r + 1][c] == Cell::Puyo(col) {
                        adj_score += 3.2;
                    }
                    if c + 1 < COLS && g[r][c + 1] == Cell::Puyo(col) {
                        adj_score += 3.6;
                    }
                }
            }
        }

        let max_h = *heights.iter().max().unwrap_or(&0) as f32;
        let death_h = heights[DEATH_COL] as f32;
        let urgent = board.incoming_garbage >= 6 || max_h >= 8.0 || board.in_fever;

        let mut score = 0.0f32;
        // Avoid instant death
        if g[1][DEATH_COL] != Cell::Empty {
            score -= 5000.0;
        }

        // Chain rewards (higher difficulty prefers building multi-chains unless urgent!)
        let chain_weight = match self.difficulty {
            CpuDifficulty::Easy => 22.0,
            CpuDifficulty::Normal => if urgent { 95.0 } else { 55.0 },
            CpuDifficulty::Hard => if urgent { 130.0 } else { 75.0 },
        };

        if chains >= 2 {
            score += (chains as f32).powf(2.2) * chain_weight + popped as f32 * 8.0;
        } else if chains == 1 {
            score += if urgent || self.difficulty == CpuDifficulty::Easy {
                45.0 + popped as f32 * 5.0
            } else {
                // On Hard, avoid wasting small 1-chains when building a bigger setup
                10.0 + popped as f32 * 2.0
            };
        }

        // Adjacency bonus (setting up 2s and 3s)
        let adj_weight = match self.difficulty {
            CpuDifficulty::Easy => 0.4,
            CpuDifficulty::Normal => 1.0,
            CpuDifficulty::Hard => 1.5,
        };
        score += adj_score * adj_weight;

        // Keep center death column lower than outer columns (classic U-shape!)
        score -= death_h * 4.5;
        score -= max_h * 1.8;
        score -= ((heights[0] - heights[5]).abs() as f32) * 0.6;

        // Slight edge bonus for clean stacking
        score += (heights[0] as f32 + heights[5] as f32) * 0.45;

        Some(score)
    }
}

fn simulate_chains(g: &mut [[Cell; COLS]; TOTAL_ROWS]) -> (u32, u32) {
    let mut chains = 0u32;
    let mut total_popped = 0u32;

    loop {
        let mut visited = [[false; COLS]; TOTAL_ROWS];
        let mut pop = [[false; COLS]; TOTAL_ROWS];
        let mut any = false;

        for r in 1..TOTAL_ROWS {
            for c in 0..COLS {
                if visited[r][c] {
                    continue;
                }
                if let Cell::Puyo(color) = g[r][c] {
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
                                if !visited[nr][nc] && g[nr][nc] == Cell::Puyo(color) {
                                    visited[nr][nc] = true;
                                    stack.push((nr, nc));
                                }
                            }
                        }
                    }
                    if comp.len() >= 4 {
                        any = true;
                        total_popped += comp.len() as u32;
                        for (pr, pc) in comp {
                            pop[pr][pc] = true;
                        }
                    }
                }
            }
        }

        if !any {
            break;
        }
        chains += 1;

        // Clear popping puyos and adjacent garbage
        for r in 1..TOTAL_ROWS {
            for c in 0..COLS {
                if pop[r][c] {
                    g[r][c] = Cell::Empty;
                    for (dr, dc) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        if nr >= 1 && nr < TOTAL_ROWS as i32 && nc >= 0 && nc < COLS as i32 {
                            if g[nr as usize][nc as usize] == Cell::Garbage {
                                g[nr as usize][nc as usize] = Cell::Empty;
                            }
                        }
                    }
                }
            }
        }

        // Apply gravity
        for c in 0..COLS {
            let mut write = TOTAL_ROWS - 1;
            for r in (0..TOTAL_ROWS).rev() {
                if g[r][c] != Cell::Empty {
                    let cell = g[r][c];
                    g[r][c] = Cell::Empty;
                    g[write][c] = cell;
                    if write > 0 {
                        write -= 1;
                    }
                }
            }
        }
    }

    (chains, total_popped)
}
