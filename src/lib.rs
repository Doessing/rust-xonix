//! WASM surface: a tiny C-ABI (no wasm-bindgen) so the JS glue stays ~3 KB.
//! Rust owns the game and renders straight into an RGBA framebuffer that JS
//! blits with putImageData and upscales with nearest-neighbour CSS.

pub mod game;

use game::{Ball, Game, LAND, TRAIL};

pub const CELL: i32 = 6;

struct State {
    game: Game,
    fb: Vec<u32>,
    frame: u32,
}

static mut STATE: Option<State> = None;

fn st() -> &'static mut State {
    // SAFETY: wasm32 is single-threaded and init() runs before any other export.
    unsafe { (*(&raw mut STATE)).as_mut().unwrap_unchecked() }
}

#[no_mangle]
pub extern "C" fn init(w: i32, h: i32, seed: u32) {
    let fb = vec![0u32; (w * CELL * h * CELL) as usize];
    let s = State { game: Game::new(w, h, seed as u64 * 2654435761 + 7), fb, frame: 0 };
    unsafe { *(&raw mut STATE) = Some(s) };
}

#[no_mangle]
pub extern "C" fn set_dir(d: i32) {
    st().game.set_dir(d)
}
#[no_mangle]
pub extern "C" fn tick() -> u32 {
    st().game.tick()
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
const SEA_A: u32 = rgb(8, 10, 28);
const SEA_B: u32 = rgb(14, 18, 44);
const LAND_HI: u32 = rgb(120, 255, 240);
const LAND_MID: u32 = rgb(0, 170, 170);
const LAND_LO: u32 = rgb(0, 96, 110);
const TRAIL_C: u32 = rgb(255, 60, 200);
const TRAIL_HI: u32 = rgb(255, 170, 240);
const FLASH: u32 = rgb(255, 255, 255);
const PLAYER: u32 = rgb(255, 255, 255);
const PLAYER_CORE: u32 = rgb(255, 60, 200);
const SEA_BALL: u32 = rgb(255, 236, 90);
const SEA_BALL_HI: u32 = rgb(255, 255, 220);
const LAND_BALL: u32 = rgb(255, 70, 50);
const LAND_BALL_HI: u32 = rgb(255, 190, 170);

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

/// alpha: 0..=255 interpolation between previous and current tick.
#[no_mangle]
pub extern "C" fn render(alpha: u32) {
    let s = st();
    s.frame = s.frame.wrapping_add(1);
    let g = &s.game;
    let fw = g.w * CELL;
    let fb = &mut s.fb;
    let pulse = ((s.frame / 4) % 2) as u32;

    for cy in 0..g.h {
        for cx in 0..g.w {
            let i = g.idx(cx, cy);
            let cell = g.grid[i];
            let fl = g.flash[i] as u32;
            for py in 0..CELL {
                let row = ((cy * CELL + py) * fw + cx * CELL) as usize;
                for px in 0..CELL {
                    let c = match cell {
                        LAND => {
                            // Bevelled DOS block.
                            let base = if px == 0 || py == 0 {
                                LAND_HI
                            } else if px == CELL - 1 || py == CELL - 1 {
                                LAND_LO
                            } else {
                                LAND_MID
                            };
                            if fl > 0 {
                                mix(base, FLASH, (fl * 16).min(255))
                            } else {
                                base
                            }
                        }
                        TRAIL => {
                            if (px + py + pulse as i32) % 3 == 0 {
                                TRAIL_HI
                            } else {
                                TRAIL_C
                            }
                        }
                        _ => {
                            // Dithered sea with faint scanlines.
                            let gx = cx * CELL + px;
                            let gy = cy * CELL + py;
                            if gy % 3 == 2 {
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
    let sprite = |fb: &mut Vec<u32>, b: &Ball, body: u32, hi: u32| {
        let ox = lerp(b.px, b.x);
        let oy = lerp(b.py, b.y);
        for (k, &m) in BALL.iter().enumerate() {
            if m == 0 {
                continue;
            }
            let x = ox + (k as i32 % CELL);
            let y = oy + (k as i32 / CELL);
            if x >= 0 && y >= 0 && x < fw && y < g.h * CELL {
                fb[(y * fw + x) as usize] = if m == 2 { hi } else { body };
            }
        }
    };
    for b in &g.sea {
        sprite(fb, b, SEA_BALL, SEA_BALL_HI);
    }
    for b in &g.land {
        sprite(fb, b, LAND_BALL, LAND_BALL_HI);
    }

    // Player: hollow white square with blinking core; blinks while frozen.
    if !(g.freeze > 0 && (s.frame / 6) % 2 == 0) && !g.over {
        let ox = lerp(g.px, g.x);
        let oy = lerp(g.py, g.y);
        for py in 0..CELL {
            for px in 0..CELL {
                let edge = px == 0 || py == 0 || px == CELL - 1 || py == CELL - 1;
                let c = if edge {
                    PLAYER
                } else if pulse == 0 {
                    PLAYER_CORE
                } else {
                    PLAYER
                };
                let (x, y) = (ox + px, oy + py);
                if x >= 0 && y >= 0 && x < fw && y < g.h * CELL {
                    fb[(y * fw + x) as usize] = c;
                }
            }
        }
    }
}
