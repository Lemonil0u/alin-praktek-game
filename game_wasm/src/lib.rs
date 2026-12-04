mod linalg;

use linalg::{trainer_can_see, Vec2};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

const WIDTH: usize = 240;
const HEIGHT: usize = 160;
const BTN_UP: u8 = 1 << 0;
const BTN_DOWN: u8 = 1 << 1;
const BTN_LEFT: u8 = 1 << 2;
const BTN_RIGHT: u8 = 1 << 3;

// 0 = Rumput, 1 = Dinding, 2 = Lantai Es, 3 = Zona Angin / Arus Sungai
const WIND_FORCE: Vec2 = Vec2 { x: 0.7, y: 0.0 };
const PATROL_P1: Vec2 = Vec2 { x: 176.0, y: 96.0 };
const PATROL_P2: Vec2 = Vec2 { x: 112.0, y: 96.0 };
const PATROL_SPEED: f32 = 0.5;

const MAP: [[u8; 15]; 10] = [
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 2, 2, 2, 2, 2, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 2, 2, 2, 2, 2, 0, 0, 1, 1, 0, 0, 1],
    [1, 0, 0, 2, 2, 2, 2, 2, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 1, 1, 3, 3, 3, 3, 3, 3, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 3, 3, 3, 3, 3, 3, 0, 0, 0, 1],
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
];

#[allow(dead_code)]
#[derive(Serialize, Deserialize)]
pub struct SaveState {
    pub pos_x: f32,
    pub pos_y: f32,
    pub map_id: String,
}

#[wasm_bindgen]
pub struct GameEngine {
    buffer: Vec<u8>,
    player_pos: Vec2,
    player_vel: Vec2,
    player_dir: Vec2,
    trainer_pos: Vec2,
    trainer_dir: Vec2,
    patrol_to_p2: bool,
    spotted: bool,
    spotted_count: u32,
    was_seen: bool,
    input_mask: u8,
}

#[wasm_bindgen]
impl GameEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(pos_x: f32, pos_y: f32) -> Self {
        let mut engine = Self {
            buffer: vec![0; WIDTH * HEIGHT * 4],
            player_pos: Vec2::new(pos_x, pos_y),
            player_vel: Vec2::new(0.0, 0.0),
            player_dir: Vec2::new(0.0, 1.0),
            trainer_pos: PATROL_P1,
            trainer_dir: Vec2::new(-1.0, 0.0),
            patrol_to_p2: true,
            spotted: false,
            spotted_count: 0,
            was_seen: false,
            input_mask: 0,
        };
        engine.render();
        engine
    }

    pub fn set_input(&mut self, mask: u8) {
        self.input_mask = mask;
    }

    pub fn get_buffer_ptr(&self) -> *const u8 {
        self.buffer.as_ptr()
    }

    pub fn is_spotted(&self) -> bool {
        self.spotted
    }

    pub fn in_wind_zone(&self) -> bool {
        self.tile_at(self.player_pos.x + 8.0, self.player_pos.y + 8.0) == 3
    }

    pub fn spotted_count(&self) -> u32 {
        self.spotted_count
    }

    pub fn set_spotted_count(&mut self, count: u32) {
        self.spotted_count = count;
    }

    pub fn get_pos_x(&self) -> f32 {
        self.player_pos.x
    }

    pub fn get_pos_y(&self) -> f32 {
        self.player_pos.y
    }

    pub fn get_player_dir_x(&self) -> f32 {
        self.player_dir.x
    }

    pub fn get_player_dir_y(&self) -> f32 {
        self.player_dir.y
    }

    pub fn get_trainer_x(&self) -> f32 {
        self.trainer_pos.x
    }

    pub fn get_trainer_y(&self) -> f32 {
        self.trainer_pos.y
    }

    pub fn get_trainer_dir_x(&self) -> f32 {
        self.trainer_dir.x
    }

    pub fn get_trainer_dir_y(&self) -> f32 {
        self.trainer_dir.y
    }

    pub fn get_tile(&self, tx: usize, ty: usize) -> u8 {
        if ty < 10 && tx < 15 {
            MAP[ty][tx]
        } else {
            1
        }
    }

    pub fn update(&mut self) {
        let mut input = Vec2::new(0.0, 0.0);
        if self.input_mask & BTN_UP != 0 {
            input.y -= 1.0;
        }
        if self.input_mask & BTN_DOWN != 0 {
            input.y += 1.0;
        }
        if self.input_mask & BTN_LEFT != 0 {
            input.x -= 1.0;
        }
        if self.input_mask & BTN_RIGHT != 0 {
            input.x += 1.0;
        }

        if input.norm() > 0.0 {
            self.player_dir = input.normalize();
        }

        let tile = self.tile_at(self.player_pos.x + 8.0, self.player_pos.y + 8.0);
        if tile == 2 {
            if input.norm() > 0.0 {
                let target = input.normalize().scale(1.6);
                self.player_vel = self.player_vel.add(target.sub(self.player_vel).scale(0.1));
            }
        } else if tile == 3 {
            // Zona Angin / Arus Sungai: penjumlahan vektor kecepatan + gaya dorong konstan (u + w)
            self.player_vel = input.normalize().scale(1.5).add(WIND_FORCE);
        } else {
            self.player_vel = input.normalize().scale(1.5);
        }

        let mut next = self.player_pos.add(self.player_vel);
        if self.hits_wall(next.x, self.player_pos.y) {
            self.player_vel = self.player_vel.slide_along_wall(Vec2::new(1.0, 0.0));
            next.x = self.player_pos.x;
        }
        if self.hits_wall(next.x, next.y) {
            self.player_vel = self.player_vel.slide_along_wall(Vec2::new(0.0, 1.0));
            next.y = self.player_pos.y;
        }
        self.player_pos = next;

        // Patroli NPC Trainer bolak-balik antara patrol p1 dan p2
        let target = if self.patrol_to_p2 {
            PATROL_P2
        } else {
            PATROL_P1
        };
        let delta = target.sub(self.trainer_pos);
        if delta.norm() <= PATROL_SPEED {
            self.trainer_pos = target;
            self.patrol_to_p2 = !self.patrol_to_p2;
            let next_target = if self.patrol_to_p2 {
                PATROL_P2
            } else {
                PATROL_P1
            };
            self.trainer_dir = next_target.sub(self.trainer_pos).normalize();
        } else {
            self.trainer_dir = delta.normalize();
            self.trainer_pos = self.trainer_pos.add(self.trainer_dir.scale(PATROL_SPEED));
        }

        self.spotted = trainer_can_see(
            self.trainer_pos,
            self.trainer_dir,
            self.player_pos,
            72.0,
            60.0,
        );
        if self.spotted && !self.was_seen {
            self.spotted_count += 1;
        }
        self.was_seen = self.spotted;
        self.render();
    }

    fn tile_at(&self, px: f32, py: f32) -> u8 {
        let tx = (px.floor() as i32).div_euclid(16).clamp(0, 14) as usize;
        let ty = (py.floor() as i32).div_euclid(16).clamp(0, 9) as usize;
        MAP[ty][tx]
    }

    fn is_solid(&self, px: f32, py: f32) -> bool {
        self.tile_at(px, py) == 1
    }

    fn hits_wall(&self, x: f32, y: f32) -> bool {
        let min_x = x + 2.0;
        let max_x = x + 13.9;
        let min_y = y + 2.0;
        let max_y = y + 13.9;
        self.is_solid(min_x, min_y)
            || self.is_solid(max_x, min_y)
            || self.is_solid(min_x, max_y)
            || self.is_solid(max_x, max_y)
    }

    fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgba: [u8; 4]) {
        for dy in 0..h {
            for dx in 0..w {
                let (px, py) = (x + dx, y + dy);
                if px >= 0 && px < WIDTH as i32 && py >= 0 && py < HEIGHT as i32 {
                    let idx = ((py as usize) * WIDTH + (px as usize)) * 4;
                    self.buffer[idx..idx + 4].copy_from_slice(&rgba);
                }
            }
        }
    }

    fn render(&mut self) {
        for ty in 0..10 {
            for tx in 0..15 {
                let c = match MAP[ty][tx] {
                    1 => [45, 90, 55, 255],
                    2 => [165, 225, 250, 255],
                    3 => [60, 155, 225, 255],
                    _ => [130, 200, 100, 255],
                };
                let px = tx as i32 * 16;
                let py = ty as i32 * 16;
                self.draw_rect(px, py, 16, 16, c);
                if MAP[ty][tx] == 3 {
                    // Garis & ujung panah arah arus angin ke kanan (+x)
                    self.draw_rect(px + 3, py + 7, 8, 2, [210, 245, 255, 255]);
                    self.draw_rect(px + 9, py + 5, 2, 2, [210, 245, 255, 255]);
                    self.draw_rect(px + 11, py + 7, 2, 2, [210, 245, 255, 255]);
                    self.draw_rect(px + 9, py + 9, 2, 2, [210, 245, 255, 255]);
                }
            }
        }
        let (tx, ty) = (self.trainer_pos.x as i32, self.trainer_pos.y as i32);
        self.draw_rect(tx + 2, ty + 2, 12, 12, [40, 80, 220, 255]);
        // Indikator arah hadap Trainer
        let face_x = tx + 7 + (self.trainer_dir.x * 4.0) as i32;
        let face_y = ty + 7 + (self.trainer_dir.y * 4.0) as i32;
        self.draw_rect(face_x, face_y, 2, 2, [255, 235, 120, 255]);

        if self.spotted {
            self.draw_rect(tx + 6, ty - 12, 4, 8, [255, 50, 50, 255]);
            self.draw_rect(tx + 6, ty - 2, 4, 2, [255, 50, 50, 255]);
        }
        self.draw_rect(
            self.player_pos.x as i32 + 2,
            self.player_pos.y as i32 + 2,
            12,
            12,
            [225, 55, 55, 255],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spotted_count_increments_only_when_visibility_starts() {
        let mut engine = GameEngine::new(110.0, 96.0);

        engine.update();
        assert_eq!(engine.spotted_count(), 1);

        engine.update();
        assert_eq!(engine.spotted_count(), 1);

        engine.player_pos = Vec2::new(200.0, 96.0);
        engine.update();
        assert_eq!(engine.spotted_count(), 1);

        engine.player_pos = Vec2::new(110.0, 96.0);
        engine.update();
        assert_eq!(engine.spotted_count(), 2);
    }

    #[test]
    fn wind_zone_adds_constant_force_vector() {
        let mut engine = GameEngine::new(80.0, 112.0); // Tile (5, 7) = Zona Angin (3)
        assert!(engine.in_wind_zone());

        engine.update();
        assert!((engine.get_pos_x() - 80.7).abs() < 1e-4);
        assert!((engine.get_pos_y() - 112.0).abs() < 1e-4);
    }

    #[test]
    fn trainer_patrol_moves_and_reverses_direction() {
        let mut engine = GameEngine::new(32.0, 112.0);
        engine.update();
        assert!((engine.trainer_pos.x - 175.5).abs() < 1e-4);
        assert!((engine.trainer_dir.x + 1.0).abs() < 1e-4);

        for _ in 0..127 {
            engine.update();
        }
        assert!((engine.trainer_pos.x - PATROL_P2.x).abs() < 1e-4);
        assert!((engine.trainer_dir.x - 1.0).abs() < 1e-4);

        engine.update();
        assert!((engine.trainer_pos.x - (PATROL_P2.x + PATROL_SPEED)).abs() < 1e-4);
    }
}
