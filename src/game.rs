//! Pure game logic - no browser dependencies, testable natively.

pub const SEA: u8 = 0;
pub const LAND: u8 = 1;
pub const TRAIL: u8 = 2;

pub const EV_DEATH: u32 = 1;
pub const EV_FILL: u32 = 2;
pub const EV_LEVEL: u32 = 4;
pub const EV_GAMEOVER: u32 = 8;

const BORDER: i32 = 2;
const WIN_PERCENT: u32 = 75;
const FREEZE_TICKS: u32 = 14;
pub const FLASH_LEN: u8 = 12;

#[derive(Clone, Copy)]
pub struct Ball {
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
    pub px: i32,
    pub py: i32,
}

pub struct Game {
    pub w: i32,
    pub h: i32,
    pub grid: Vec<u8>,
    pub flash: Vec<u8>,
    pub x: i32,
    pub y: i32,
    pub px: i32,
    pub py: i32,
    dir: (i32, i32),
    pub sea: Vec<Ball>,
    pub land: Vec<Ball>,
    pub score: u32,
    pub lives: u32,
    pub level: u32,
    pub over: bool,
    pub freeze: u32,
    pending_level: bool,
    rng: u64,
}

impl Game {
    pub fn new(w: i32, h: i32, seed: u64) -> Self {
        let n = (w * h) as usize;
        let mut g = Game {
            w,
            h,
            grid: vec![SEA; n],
            flash: vec![0; n],
            x: 0,
            y: 0,
            px: 0,
            py: 0,
            dir: (0, 0),
            sea: Vec::new(),
            land: Vec::new(),
            score: 0,
            lives: 3,
            level: 0,
            over: false,
            freeze: 0,
            pending_level: false,
            rng: seed | 1,
        };
        g.setup_level();
        g
    }

    fn rand(&mut self, n: i32) -> i32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % n as u64) as i32
    }

    #[inline]
    pub fn idx(&self, x: i32, y: i32) -> usize {
        (y * self.w + x) as usize
    }

    #[inline]
    fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }

    /// Cell value; out of bounds reads as LAND.
    #[inline]
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if self.inside(x, y) {
            self.grid[self.idx(x, y)]
        } else {
            LAND
        }
    }

    fn setup_level(&mut self) {
        for y in 0..self.h {
            for x in 0..self.w {
                let border =
                    x < BORDER || y < BORDER || x >= self.w - BORDER || y >= self.h - BORDER;
                let i = self.idx(x, y);
                self.grid[i] = if border { LAND } else { SEA };
                self.flash[i] = 0;
            }
        }
        self.respawn();
        self.sea.clear();
        self.land.clear();
        let n_sea = self.level + 1;
        for _ in 0..n_sea {
            let x = BORDER + 2 + self.rand(self.w - 2 * BORDER - 4);
            let y = BORDER + 2 + self.rand(self.h - 2 * BORDER - 4);
            let dx = if self.rand(2) == 0 { -1 } else { 1 };
            let dy = if self.rand(2) == 0 { -1 } else { 1 };
            self.sea.push(Ball { x, y, dx, dy, px: x, py: y });
        }
        let n_land = if self.level == 0 { 0 } else { 1 + self.level / 3 };
        for i in 0..n_land {
            // Start on the bottom border, spread out, away from the player.
            let x = (self.w / (n_land as i32 + 1)) * (i as i32 + 1);
            let y = self.h - 1;
            let dx = if i % 2 == 0 { 1 } else { -1 };
            self.land.push(Ball { x, y, dx, dy: -1, px: x, py: y });
        }
    }

    fn respawn(&mut self) {
        self.x = self.w / 2;
        self.y = 0;
        self.px = self.x;
        self.py = self.y;
        self.dir = (0, 0);
    }

    /// Percent of the playfield interior claimed.
    pub fn percent(&self) -> u32 {
        let iw = self.w - 2 * BORDER;
        let ih = self.h - 2 * BORDER;
        let mut land = 0u32;
        for y in BORDER..self.h - BORDER {
            for x in BORDER..self.w - BORDER {
                if self.grid[self.idx(x, y)] == LAND {
                    land += 1;
                }
            }
        }
        land * 100 / (iw * ih) as u32
    }

    /// 0 = stop, 1 up, 2 right, 3 down, 4 left.
    pub fn set_dir(&mut self, d: i32) {
        let nd = match d {
            1 => (0, -1),
            2 => (1, 0),
            3 => (0, 1),
            4 => (-1, 0),
            _ => (0, 0),
        };
        let in_sea = self.at(self.x, self.y) == TRAIL;
        // In the sea you can neither stop nor reverse into your own trail.
        if in_sea && (nd == (0, 0) || (nd.0 == -self.dir.0 && nd.1 == -self.dir.1)) {
            return;
        }
        self.dir = nd;
    }

    pub fn tick(&mut self) -> u32 {
        for f in self.flash.iter_mut() {
            *f = f.saturating_sub(1);
        }
        if self.over {
            return 0;
        }
        if self.freeze > 0 {
            self.freeze -= 1;
            self.px = self.x;
            self.py = self.y;
            for b in self.sea.iter_mut().chain(self.land.iter_mut()) {
                b.px = b.x;
                b.py = b.y;
            }
            if self.freeze == 0 && self.pending_level {
                self.pending_level = false;
                self.level += 1;
                self.setup_level();
            }
            return 0;
        }
        let mut ev = self.step_player();
        if ev & EV_DEATH == 0 {
            ev |= self.step_balls();
        }
        if ev & EV_DEATH != 0 {
            ev |= self.die();
        } else if ev & EV_FILL != 0 && self.percent() >= WIN_PERCENT {
            self.score += 1000 * self.level.max(1);
            self.pending_level = true;
            self.freeze = FREEZE_TICKS * 2;
            ev |= EV_LEVEL;
        }
        ev
    }

    fn step_player(&mut self) -> u32 {
        self.px = self.x;
        self.py = self.y;
        if self.dir == (0, 0) {
            return 0;
        }
        let (nx, ny) = (self.x + self.dir.0, self.y + self.dir.1);
        if !self.inside(nx, ny) {
            self.dir = (0, 0);
            return 0;
        }
        let from = self.at(self.x, self.y);
        let to = self.at(nx, ny);
        if to == TRAIL {
            return EV_DEATH;
        }
        self.x = nx;
        self.y = ny;
        if self.land.iter().any(|b| b.x == nx && b.y == ny) {
            return EV_DEATH;
        }
        if to == SEA {
            let i = self.idx(nx, ny);
            self.grid[i] = TRAIL;
            if self.sea.iter().any(|b| b.x == nx && b.y == ny) {
                return EV_DEATH;
            }
        } else if from == TRAIL {
            self.dir = (0, 0);
            self.fill();
            return EV_FILL;
        }
        0
    }

    fn step_balls(&mut self) -> u32 {
        let mut ev = 0;
        for k in 0..self.sea.len() {
            let mut b = self.sea[k];
            b.px = b.x;
            b.py = b.y;
            let solid = |g: &Game, x, y| g.at(x, y) == LAND;
            let fx = solid(self, b.x + b.dx, b.y);
            let fy = solid(self, b.x, b.y + b.dy);
            if fx {
                b.dx = -b.dx;
            }
            if fy {
                b.dy = -b.dy;
            }
            if !fx && !fy && solid(self, b.x + b.dx, b.y + b.dy) {
                b.dx = -b.dx;
                b.dy = -b.dy;
            }
            let (tx, ty) = (b.x + b.dx, b.y + b.dy);
            match self.at(tx, ty) {
                TRAIL => {
                    ev |= EV_DEATH;
                    b.x = tx;
                    b.y = ty;
                }
                SEA => {
                    b.x = tx;
                    b.y = ty;
                }
                _ => {}
            }
            if b.x == self.x && b.y == self.y {
                ev |= EV_DEATH;
            }
            self.sea[k] = b;
        }
        for k in 0..self.land.len() {
            let mut b = self.land[k];
            b.px = b.x;
            b.py = b.y;
            let solid = |g: &Game, x, y| !g.inside(x, y) || g.at(x, y) != LAND;
            let fx = solid(self, b.x + b.dx, b.y);
            let fy = solid(self, b.x, b.y + b.dy);
            if fx {
                b.dx = -b.dx;
            }
            if fy {
                b.dy = -b.dy;
            }
            if !fx && !fy && solid(self, b.x + b.dx, b.y + b.dy) {
                b.dx = -b.dx;
                b.dy = -b.dy;
            }
            let (tx, ty) = (b.x + b.dx, b.y + b.dy);
            if !solid(self, tx, ty) {
                b.x = tx;
                b.y = ty;
            }
            if b.x == self.x && b.y == self.y {
                ev |= EV_DEATH;
            }
            self.land[k] = b;
        }
        ev
    }

    fn fill(&mut self) {
        let n = self.grid.len();
        let mut gained = 0u32;
        // flash > FLASH_LEN means "waiting": the wave reaches cells further
        // from the player later, giving a ripple outwards.
        let (ox, oy, w) = (self.x, self.y, self.w);
        let wave = |i: usize| {
            let (x, y) = (i as i32 % w, i as i32 / w);
            (FLASH_LEN as i32 + ((x - ox).abs() + (y - oy).abs()) / 2).min(250) as u8
        };
        for i in 0..n {
            if self.grid[i] == TRAIL {
                self.grid[i] = LAND;
                self.flash[i] = wave(i);
                gained += 1;
            }
        }
        let mut reach = vec![false; n];
        let mut stack: Vec<(i32, i32)> = self.sea.iter().map(|b| (b.x, b.y)).collect();
        while let Some((x, y)) = stack.pop() {
            if !self.inside(x, y) {
                continue;
            }
            let i = self.idx(x, y);
            if reach[i] || self.grid[i] != SEA {
                continue;
            }
            reach[i] = true;
            stack.extend_from_slice(&[(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
        for i in 0..n {
            if self.grid[i] == SEA && !reach[i] {
                self.grid[i] = LAND;
                self.flash[i] = wave(i);
                gained += 1;
            }
        }
        // Bigger single grabs are worth more per cell.
        self.score += gained + gained * gained / 200;
    }

    fn die(&mut self) -> u32 {
        for c in self.grid.iter_mut() {
            if *c == TRAIL {
                *c = SEA;
            }
        }
        self.lives = self.lives.saturating_sub(1);
        if self.lives == 0 {
            self.over = true;
            return EV_GAMEOVER;
        }
        self.respawn();
        self.freeze = FREEZE_TICKS;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet(w: i32, h: i32) -> Game {
        let mut g = Game::new(w, h, 42);
        g.land.clear();
        g
    }

    #[test]
    fn cutting_a_strip_fills_the_ball_free_side() {
        let mut g = quiet(20, 20);
        g.sea = vec![Ball { x: 15, y: 15, dx: 1, dy: 1, px: 15, py: 15 }];
        // Walk from top border straight down to bottom border at x=5.
        g.x = 5;
        g.y = 1;
        g.set_dir(3);
        let mut filled = false;
        for _ in 0..30 {
            g.sea[0] = Ball { x: 15, y: 15, dx: 1, dy: 1, px: 15, py: 15 };
            if g.step_player() & EV_FILL != 0 {
                g.fill();
                filled = true;
                break;
            }
        }
        assert!(filled);
        assert_eq!(g.at(3, 10), LAND, "left side claimed");
        assert_eq!(g.at(15, 10), SEA, "ball side stays sea");
        assert!(g.percent() > 10);
    }

    #[test]
    fn hitting_own_trail_kills() {
        let mut g = quiet(20, 20);
        g.sea.clear();
        g.x = 5;
        g.y = 1;
        g.set_dir(3);
        for _ in 0..3 {
            g.tick();
        }
        g.set_dir(2);
        g.tick();
        g.set_dir(1);
        g.tick();
        g.set_dir(4);
        let lives = g.lives;
        g.tick();
        assert_eq!(g.lives, lives - 1);
        assert!(g.grid.iter().all(|&c| c != TRAIL));
    }

    #[test]
    fn level_zero_has_no_land_ball() {
        let mut g = Game::new(40, 40, 7);
        assert_eq!((g.level, g.sea.len(), g.land.len()), (0, 1, 0));
        g.level = 1;
        g.setup_level();
        assert_eq!((g.sea.len(), g.land.len()), (2, 1));
    }

    #[test]
    fn cannot_reverse_in_sea() {
        let mut g = quiet(20, 20);
        g.sea.clear();
        g.x = 5;
        g.y = 1;
        g.set_dir(3);
        g.tick();
        g.tick();
        g.set_dir(1);
        assert_eq!(g.dir, (0, 1));
    }
}
