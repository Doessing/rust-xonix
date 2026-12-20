//! WASM surface: a tiny C-ABI (no wasm-bindgen) so the JS glue stays small.
//! Rust owns the game and renders straight into an RGBA framebuffer that JS
//! blits with putImageData and upscales with nearest-neighbour CSS.

pub mod game;

use game::{Ball, Game, EV_DEATH, EV_FILL, FLASH_LEN, LAND, TRAIL};

pub const CELL: i32 = 6;
const GHOSTS: usize = 4;

#[derive(Clone, Copy)]
struct Particle {
    x: i32,
    y: i32,
    vx: i32,
    vy: i32,
    life: u32,
    color: u32,
}

struct State {
    game: Game,
    fb: Vec<u32>,
    frame: u32,
    particles: Vec<Particle>,
    ghosts: Vec<[(i32, i32); GHOSTS]>,
    rng: u32,
}

static mut STATE: Option<State> = None;

fn st() -> &'static mut State {
    // SAFETY: wasm32 is single-threaded and init() runs before any other export.
    unsafe { (*(&raw mut STATE)).as_mut().unwrap_unchecked() }
}

#[no_mangle]
pub extern "C" fn init(w: i32, h: i32, seed: u32) {
    let s = State {
        game: Game::new(w, h, seed as u64 * 2654435761 + 7),
        fb: vec![0u32; (w * CELL * h * CELL) as usize],
        frame: 0,
        particles: Vec::with_capacity(600),
        ghosts: Vec::new(),
        rng: seed | 1,
    };
    unsafe { *(&raw mut STATE) = Some(s) };
}

impl State {
    fn rand(&mut self, n: i32) -> i32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % n as u32) as i32
    }

    /// x, y in framebuffer pixels; particles live in 1/16 px fixed point.
    fn burst(&mut self, x: i32, y: i32, n: usize, speed: i32, colors: &[u32]) {
        for k in 0..n {
            if self.particles.len() >= 600 {
                return;
            }
            let p = Particle {
                x: x * 16,
                y: y * 16,
                vx: self.rand(speed * 2 + 1) - speed,
                vy: self.rand(speed * 2 + 1) - speed,
                life: 20 + self.rand(25) as u32,
                color: colors[k % colors.len()],
            };
            self.particles.push(p);
        }
    }
}

#[no_mangle]
pub extern "C" fn set_dir(d: i32) {
    st().game.set_dir(d)
}

#[no_mangle]
pub extern "C" fn tick() -> u32 {
    let s = st();
    let (dx, dy) = (s.game.x, s.game.y);
    let ev = s.game.tick();
    if ev & EV_DEATH != 0 {
        let c = CELL / 2;
        s.burst(dx * CELL + c, dy * CELL + c, 90, 40, &[PLAYER, TRAIL_C, SEA_BALL, FLASH]);
    }
    if ev & EV_FILL != 0 {
        let w = s.game.w;
        let fresh: Vec<i32> = (0..s.game.flash.len() as i32)
            .filter(|&i| s.game.flash[i as usize] > FLASH_LEN)
            .collect();
        let step = (fresh.len() / 70).max(1);
        for &i in fresh.iter().step_by(step) {
            let (x, y) = (i % w * CELL + CELL / 2, i / w * CELL + CELL / 2);
            s.burst(x, y, 1, 14, &[LAND_EDGE_A, FLASH, LAND_EDGE_B]);
        }
    }
    ev
}

#[no_mangle]
pub extern "C" fn score() -> u32 {
    st().game.score
}
#[no_mangle]
pub extern "C" fn lives() -> u32 {
    st().game.lives
}
#[no_mangle]
pub extern "C" fn level() -> u32 {
    st().game.level
}
#[no_mangle]
pub extern "C" fn percent() -> u32 {
    st().game.percent()
}
#[no_mangle]
pub extern "C" fn fb_ptr() -> *const u32 {
    st().fb.as_ptr()
}
#[no_mangle]
pub extern "C" fn fb_w() -> i32 {
    st().game.w * CELL
}
#[no_mangle]
pub extern "C" fn fb_h() -> i32 {
    st().game.h * CELL
}

// Colours as little-endian RGBA (0xAABBGGRR).
const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    0xff00_0000 | (b << 16) | (g << 8) | r
}
const SEA_A: u32 = rgb(6, 7, 20);
const SEA_B: u32 = rgb(12, 14, 36);
const SEA_WAVE: u32 = rgb(20, 26, 62);
const LAND_EDGE_A: u32 = rgb(40, 255, 235);
const LAND_EDGE_B: u32 = rgb(190, 110, 255);
const LAND_IN_A: u32 = rgb(0, 62, 74);
const LAND_IN_B: u32 = rgb(46, 22, 88);
const TRAIL_C: u32 = rgb(255, 50, 190);
const TRAIL_HI: u32 = rgb(255, 190, 245);
const FLASH: u32 = rgb(255, 255, 255);
const PLAYER: u32 = rgb(255, 255, 255);
const PLAYER_CORE: u32 = rgb(255, 50, 190);
const SEA_BALL: u32 = rgb(255, 230, 80);
const SEA_BALL_HI: u32 = rgb(255, 255, 225);
const LAND_BALL: u32 = rgb(255, 64, 48);
const LAND_BALL_HI: u32 = rgb(255, 200, 180);

// 6x6 ball sprite: 0 transparent, 1 body, 2 highlight.
const BALL: [u8; 36] = [
    0, 1, 1, 1, 1, 0, //
    1, 2, 2, 1, 1, 1, //
    1, 2, 1, 1, 1, 1, //
    1, 1, 1, 1, 1, 1, //
    1, 1, 1, 1, 1, 1, //
    0, 1, 1, 1, 1, 0,
];

fn mix(a: u32, b: u32, t: u32) -> u32 {
    let ch = |s: u32| {
        let x = (a >> s) & 0xff;
        let y = (b >> s) & 0xff;
        ((x * (255 - t) + y * t) / 255) << s
    };
    0xff00_0000 | ch(0) | ch(8) | ch(16)
}

fn add(a: u32, b: u32, t: u32) -> u32 {
    let ch = |s: u32| ((((a >> s) & 0xff) + ((((b >> s) & 0xff) * t) >> 8)).min(255)) << s;
    0xff00_0000 | ch(0) | ch(8) | ch(16)
}

fn plot(fb: &mut [u32], fw: i32, fh: i32, x: i32, y: i32, c: u32, t: u32) {
    if x >= 0 && y >= 0 && x < fw && y < fh {
        let k = (y * fw + x) as usize;
        fb[k] = if t >= 255 { c } else { mix(fb[k], c, t) };
    }
}

/// alpha: 0..=255 interpolation between previous and current tick.
#[no_mangle]
pub extern "C" fn render(alpha: u32) {
    let s = st();
    s.frame = s.frame.wrapping_add(1);
    let frame = s.frame as i32;
    let g = &s.game;
    let (fw, fh) = (g.w * CELL, g.h * CELL);
    let fb = &mut s.fb[..];
    let pulse = ((s.frame / 4) % 2) as i32;
    let span = (g.w + g.h) as u32;

    for cy in 0..g.h {
        for cx in 0..g.w {
            let i = g.idx(cx, cy);
            let cell = g.grid[i];
            let fl = g.flash[i];
            let t = ((cx + cy) as u32 * 255) / span;
            let (edge_c, in_c) = (mix(LAND_EDGE_A, LAND_EDGE_B, t), mix(LAND_IN_A, LAND_IN_B, t));
            let open = |x, y| g.at(x, y) != LAND;
            let (n, e, so, w) =
                (open(cx, cy - 1), open(cx + 1, cy), open(cx, cy + 1), open(cx - 1, cy));
            for py in 0..CELL {
                let row = ((cy * CELL + py) * fw + cx * CELL) as usize;
                for px in 0..CELL {
                    let (gx, gy) = (cx * CELL + px, cy * CELL + py);
                    let c = match cell {
                        LAND => {
                            let coast = (n && py == 0)
                                || (so && py == CELL - 1)
                                || (w && px == 0)
                                || (e && px == CELL - 1);
                            let mut c = if coast {
                                edge_c
                            } else if px == 0 || py == 0 {
                                add(in_c, edge_c, 40)
                            } else if (gx ^ gy) & 3 == 0 {
                                add(in_c, edge_c, 18)
                            } else {
                                in_c
                            };
                            if fl > 0 && fl <= FLASH_LEN {
                                c = mix(c, FLASH, fl as u32 * 255 / FLASH_LEN as u32);
                            }
                            c
                        }
                        TRAIL => {
                            if (px + py + pulse) % 3 == 0 {
                                TRAIL_HI
                            } else {
                                TRAIL_C
                            }
                        }
                        _ => {
                            let wave = (gx + gy * 2 + frame / 2).rem_euclid(96);
                            if wave < 3 && gy % 3 != 2 {
                                SEA_WAVE
                            } else if gy % 3 == 2 {
                                SEA_A
                            } else if (gx + gy) % 4 == 0 {
                                SEA_B
                            } else {
                                SEA_A
                            }
                        }
                    };
                    fb[row + px as usize] = c;
                }
            }
        }
    }

    let lerp = |p: i32, c: i32| (p * CELL * (255 - alpha as i32) + c * CELL * alpha as i32) / 255;

    let balls: Vec<(&Ball, u32, u32)> = g
        .sea
        .iter()
        .map(|b| (b, SEA_BALL, SEA_BALL_HI))
        .chain(g.land.iter().map(|b| (b, LAND_BALL, LAND_BALL_HI)))
        .collect();
    if s.ghosts.len() != balls.len() {
        s.ghosts = balls.iter().map(|(b, _, _)| [(b.x * CELL, b.y * CELL); GHOSTS]).collect();
    }
    for (k, (b, body, hi)) in balls.iter().enumerate() {
        let (ox, oy) = (lerp(b.px, b.x), lerp(b.py, b.y));
        let hist = &mut s.ghosts[k];
        if s.frame % 2 == 0 {
            hist.rotate_left(1);
            hist[GHOSTS - 1] = (ox, oy);
        }
        for (j, &(hx, hy)) in hist.iter().enumerate() {
            let t = 30 + j as u32 * 25;
            for (q, &m) in BALL.iter().enumerate() {
                if m != 0 {
                    plot(fb, fw, fh, hx + q as i32 % CELL, hy + q as i32 / CELL, *body, t);
                }
            }
        }
        for (q, &m) in BALL.iter().enumerate() {
            if m != 0 {
                let c = if m == 2 { *hi } else { *body };
                plot(fb, fw, fh, ox + q as i32 % CELL, oy + q as i32 / CELL, c, 255);
            }
        }
    }

    if !(g.freeze > 0 && (s.frame / 6) % 2 == 0) && !g.over {
        let (ox, oy) = (lerp(g.px, g.x), lerp(g.py, g.y));
        for py in -1..=CELL {
            for px in -1..=CELL {
                let halo = px < 0 || py < 0 || px == CELL || py == CELL;
                let edge = px == 0 || py == 0 || px == CELL - 1 || py == CELL - 1;
                let (c, t) = if halo {
                    (PLAYER_CORE, 110)
                } else if edge || pulse == 1 {
                    (PLAYER, 255)
                } else {
                    (PLAYER_CORE, 255)
                };
                plot(fb, fw, fh, ox + px, oy + py, c, t);
            }
        }
    }

    s.particles.retain_mut(|p| {
        p.x += p.vx;
        p.y += p.vy;
        p.vy += 1;
        p.vx -= p.vx.signum() * (p.vx.abs() > 2) as i32;
        p.life -= 1;
        let (x, y) = (p.x >> 4, p.y >> 4);
        let t = (p.life * 12).min(255);
        plot(fb, fw, fh, x, y, p.color, t);
        if p.life > 12 {
            plot(fb, fw, fh, x + 1, y, p.color, t / 2);
            plot(fb, fw, fh, x, y + 1, p.color, t / 2);
        }
        p.life > 0 && y < fh
    });
}
