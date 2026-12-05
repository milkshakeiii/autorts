//! What's on screen: the camera's view of the map, and the bottom panel with the minimap.

use autorts_sim::map::{Map, TILE_PX, Tile};
use autorts_sim::terrain::SUB;
use autorts_sim::world::World;

use crate::palette::{self, Index};
use crate::present::{FB_H, FB_W, Framebuffer};

/// Height of the bottom panel, in logical pixels.
pub const PANEL_H: i32 = 120;
/// Width of the map view.
pub const VIEW_W: i32 = FB_W as i32;
/// Height of the map view: the screen above the panel.
pub const VIEW_H: i32 = FB_H as i32 - PANEL_H;
/// Top-left corner of the minimap, inside the panel.
pub const MINIMAP_X: i32 = 12;
pub const MINIMAP_Y: i32 = VIEW_H + 12;
/// How far the camera scrolls each tick, in world pixels.
pub const SCROLL_PER_TICK: i32 = 24;
/// How close to the screen's edge the pointer must be to scroll, in logical pixels.
pub const EDGE: i32 = 2;

/// The camera: the world pixel at the top-left of the map view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Camera {
    pub x: i32,
    pub y: i32,
}

impl Camera {
    /// Keeps the view inside the map.
    pub fn clamp(&mut self, map: &Map) {
        self.x = self.x.clamp(0, (map.width_px() - VIEW_W).max(0));
        self.y = self.y.clamp(0, (map.height_px() - VIEW_H).max(0));
    }

    /// Moves the camera, then keeps it inside the map.
    pub fn scroll(&mut self, dx: i32, dy: i32, map: &Map) {
        self.x += dx;
        self.y += dy;
        self.clamp(map);
    }

    /// Centres the view on a world pixel, as far as the map allows.
    pub fn center_on(&mut self, wx: i32, wy: i32, map: &Map) {
        self.x = wx - VIEW_W / 2;
        self.y = wy - VIEW_H / 2;
        self.clamp(map);
    }

    /// The camera that shows a player's starting main building.
    pub fn at_start(map: &Map, player: u8) -> Camera {
        let mut sum = (0i64, 0i64, 0i64);
        for y in 0..map.height() {
            for x in 0..map.width() {
                if map.tile(x, y) == Tile::Start(player) {
                    sum = (sum.0 + x as i64, sum.1 + y as i64, sum.2 + 1);
                }
            }
        }
        let mut cam = Camera { x: 0, y: 0 };
        if sum.2 > 0 {
            let cx = (sum.0 * TILE_PX as i64 / sum.2) as i32 + TILE_PX / 2;
            let cy = (sum.1 * TILE_PX as i64 / sum.2) as i32 + TILE_PX / 2;
            cam.center_on(cx, cy, map);
        }
        cam
    }
}

/// The base color of a tile, and its outline color for tiles drawn with one.
fn tile_colors(t: Tile, x: usize, y: usize) -> (Index, Option<Index>) {
    let alt = (x + y) % 2 == 1;
    match t {
        Tile::Low => (if alt { palette::LOW_ALT } else { palette::LOW }, None),
        Tile::High => (if alt { palette::HIGH_ALT } else { palette::HIGH }, None),
        Tile::Cliff => (palette::CLIFF, None),
        Tile::Ramp => (palette::RAMP, None),
        Tile::Water => (if alt { palette::WATER_ALT } else { palette::WATER }, None),
        Tile::Matter => (palette::MATTER, Some(palette::MATTER_EDGE)),
        Tile::Energy => (palette::ENERGY, Some(palette::ENERGY_EDGE)),
        Tile::Start(1) => (palette::START_1, None),
        Tile::Start(_) => (palette::START_2, None),
        Tile::Base => (palette::BASE, Some(palette::BASE_EDGE)),
    }
}

/// The minimap color of a tile: its base color, with no checkering.
pub fn minimap_color(t: Tile) -> Index {
    tile_colors(t, 0, 0).0
}

/// Draws the camera's view of the map into the top of the framebuffer.
pub fn draw_world(fb: &mut Framebuffer, map: &Map, cam: Camera) {
    let tx0 = (cam.x / TILE_PX).max(0) as usize;
    let ty0 = (cam.y / TILE_PX).max(0) as usize;
    let tx1 = (((cam.x + VIEW_W) / TILE_PX) as usize + 1).min(map.width());
    let ty1 = (((cam.y + VIEW_H) / TILE_PX) as usize + 1).min(map.height());
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let sx = tx as i32 * TILE_PX - cam.x;
            let sy = ty as i32 * TILE_PX - cam.y;
            let (w, h) = (TILE_PX, TILE_PX.min(VIEW_H - sy));
            if h <= 0 {
                continue;
            }
            let (base, edge) = tile_colors(map.tile(tx, ty), tx, ty);
            fb.fill_rect(sx, sy, w, h, base);
            if let Some(e) = edge {
                // Outline only the sides that border a different kind of tile, so a 2×2
                // energy node or a base spot reads as one block.
                let t = map.tile(tx, ty);
                let same = |dx: i32, dy: i32| {
                    let (nx, ny) = (tx as i32 + dx, ty as i32 + dy);
                    nx >= 0 && ny >= 0 && (nx as usize) < map.width() && (ny as usize) < map.height()
                        && map.tile(nx as usize, ny as usize) == t
                        && t != Tile::Matter
                };
                if !same(0, -1) { fb.fill_rect(sx, sy, w, 1.min(h), e); }
                if !same(0, 1) && sy + TILE_PX - 1 < VIEW_H { fb.fill_rect(sx, sy + TILE_PX - 1, w, 1, e); }
                if !same(-1, 0) { fb.fill_rect(sx, sy, 1, h, e); }
                if !same(1, 0) { fb.fill_rect(sx + TILE_PX - 1, sy, 1, h, e); }
            }
        }
    }
}

/// The minimap's size in logical pixels: one pixel per tile.
pub fn minimap_size(map: &Map) -> (i32, i32) {
    (map.width() as i32, map.height() as i32)
}

/// Draws the bottom panel and the minimap, with the camera's view outlined.
pub fn draw_panel(fb: &mut Framebuffer, map: &Map, cam: Camera) {
    fb.fill_rect(0, VIEW_H, VIEW_W, PANEL_H, palette::PANEL);
    fb.fill_rect(0, VIEW_H, VIEW_W, 1, palette::PANEL_LIGHT);
    let (mw, mh) = minimap_size(map);
    fb.rect_outline(MINIMAP_X - 1, MINIMAP_Y - 1, mw + 2, mh + 2, palette::PANEL_DARK);
    for y in 0..map.height() {
        for x in 0..map.width() {
            fb.set(MINIMAP_X + x as i32, MINIMAP_Y + y as i32, minimap_color(map.tile(x, y)));
        }
    }
    // The camera's view, in tiles.
    let vx = MINIMAP_X + cam.x / TILE_PX;
    let vy = MINIMAP_Y + cam.y / TILE_PX;
    let vw = (VIEW_W + TILE_PX - 1) / TILE_PX;
    let vh = (VIEW_H + TILE_PX - 1) / TILE_PX;
    fb.rect_outline(vx, vy, vw.min(mw - (vx - MINIMAP_X)), vh.min(mh - (vy - MINIMAP_Y)), palette::WHITE);
}

/// The world pixel a minimap point stands for, if the point is on the minimap.
pub fn minimap_to_world(map: &Map, lx: i32, ly: i32) -> Option<(i32, i32)> {
    let (mw, mh) = minimap_size(map);
    let (mx, my) = (lx - MINIMAP_X, ly - MINIMAP_Y);
    (mx >= 0 && my >= 0 && mx < mw && my < mh).then(|| (mx * TILE_PX + TILE_PX / 2, my * TILE_PX + TILE_PX / 2))
}

/// Fills a circle, clipped to the map view.
fn disc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, c: Index) {
    for dy in -r..=r {
        let sy = cy + dy;
        if !(0..VIEW_H).contains(&sy) {
            continue;
        }
        let half = ((r * r - dy * dy) as f64).sqrt() as i32;
        fb.fill_rect(cx - half, sy, 2 * half + 1, 1, c);
    }
}

/// Draws units as debug circles until the sprites exist: red for player 1, blue for
/// player 2. Fliers float above a shadow, ringed in white.
pub fn draw_units(fb: &mut Framebuffer, world: &World, cam: Camera) {
    for fly in [false, true] {
        for u in &world.units {
            let k = &world.kinds[u.kind];
            if k.flies() != fly {
                continue;
            }
            let (sx, sy) = (u.pos.x / SUB - cam.x, u.pos.y / SUB - cam.y);
            let r = k.radius / SUB;
            if sx < -r - 2 || sx > VIEW_W + r + 2 || sy < -r - 24 || sy > VIEW_H + r + 2 {
                continue;
            }
            let body = if u.owner == 1 { palette::UNIT_1 } else { palette::UNIT_2 };
            if fly {
                disc(fb, sx, sy + 12, r - 2, palette::SHADOW);
                disc(fb, sx, sy, r + 1, palette::AIR_RING);
            } else {
                disc(fb, sx, sy, r + 1, palette::UNIT_OUTLINE);
            }
            disc(fb, sx, sy, r, body);
        }
    }
}

/// Draws the units on the minimap as single pixels.
fn draw_minimap_units(fb: &mut Framebuffer, world: &World) {
    let tile = TILE_PX * SUB;
    for u in &world.units {
        let c = if u.owner == 1 { palette::UNIT_1 } else { palette::UNIT_2 };
        fb.set(MINIMAP_X + u.pos.x / tile, MINIMAP_Y + u.pos.y / tile, c);
    }
}

/// Draws a whole frame.
pub fn draw_frame(fb: &mut Framebuffer, world: &World, cam: Camera) {
    fb.px.fill(palette::BLACK);
    draw_world(fb, &world.map, cam);
    draw_units(fb, world, cam);
    draw_panel(fb, &world.map, cam);
    draw_minimap_units(fb, world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::map::DEMO_MAP;

    fn demo() -> Map {
        Map::parse(DEMO_MAP).unwrap()
    }

    fn empty_world() -> World {
        World::new(demo(), Vec::new())
    }

    #[test]
    fn camera_reaches_every_edge_and_stops_there() {
        let map = demo();
        let mut cam = Camera { x: 500, y: 500 };
        for _ in 0..1000 {
            cam.scroll(SCROLL_PER_TICK, 0, &map);
        }
        assert_eq!(cam.x, map.width_px() - VIEW_W, "right edge");
        for _ in 0..1000 {
            cam.scroll(0, SCROLL_PER_TICK, &map);
        }
        assert_eq!(cam.y, map.height_px() - VIEW_H, "bottom edge");
        for _ in 0..1000 {
            cam.scroll(-SCROLL_PER_TICK, 0, &map);
        }
        assert_eq!(cam.x, 0, "left edge");
        for _ in 0..1000 {
            cam.scroll(0, -SCROLL_PER_TICK, &map);
        }
        assert_eq!(cam.y, 0, "top edge");
    }

    #[test]
    fn view_shows_the_right_tiles_at_every_edge() {
        let world = empty_world();
        let map = &world.map;
        let mut fb = Framebuffer::new();
        let corners = [
            Camera { x: 0, y: 0 },
            Camera { x: map.width_px() - VIEW_W, y: 0 },
            Camera { x: 0, y: map.height_px() - VIEW_H },
            Camera { x: map.width_px() - VIEW_W, y: map.height_px() - VIEW_H },
            Camera { x: 1234, y: 777 },
        ];
        for cam in corners {
            draw_frame(&mut fb, &world, cam);
            // Check the middle of every visible tile against the map.
            for sy in (0..VIEW_H).step_by(7) {
                for sx in (0..VIEW_W).step_by(7) {
                    let (wx, wy) = (cam.x + sx, cam.y + sy);
                    let (tx, ty) = ((wx / TILE_PX) as usize, (wy / TILE_PX) as usize);
                    let (ix, iy) = (wx % TILE_PX, wy % TILE_PX);
                    if !(2..TILE_PX - 2).contains(&ix) || !(2..TILE_PX - 2).contains(&iy) {
                        continue; // skip outlines
                    }
                    let want = tile_colors(map.tile(tx, ty), tx, ty).0;
                    assert_eq!(fb.get(sx as usize, sy as usize), want, "camera {cam:?}, screen ({sx}, {sy})");
                }
            }
        }
    }

    #[test]
    fn minimap_matches_the_map_and_clicks_land_where_they_should() {
        let world = empty_world();
        let map = &world.map;
        let mut fb = Framebuffer::new();
        draw_frame(&mut fb, &world, Camera { x: 0, y: 0 });
        // The view outline covers the top-left; check the rest pixel by pixel.
        for y in 20..map.height() {
            for x in 0..map.width() {
                let got = fb.get((MINIMAP_X + x as i32) as usize, (MINIMAP_Y + y as i32) as usize);
                assert_eq!(got, minimap_color(map.tile(x, y)), "minimap ({x}, {y})");
            }
        }
        assert_eq!(minimap_to_world(map, MINIMAP_X, MINIMAP_Y), Some((16, 16)));
        assert_eq!(minimap_to_world(map, MINIMAP_X - 1, MINIMAP_Y), None);
        let mut cam = Camera { x: 0, y: 0 };
        let (wx, wy) = minimap_to_world(map, MINIMAP_X + 95, MINIMAP_Y + 95).unwrap();
        cam.center_on(wx, wy, map);
        assert_eq!(cam, Camera { x: map.width_px() - VIEW_W, y: map.height_px() - VIEW_H });
    }

    #[test]
    fn start_camera_shows_each_players_main() {
        let map = demo();
        for player in [1, 2] {
            let cam = Camera::at_start(&map, player);
            for y in 0..map.height() {
                for x in 0..map.width() {
                    if map.tile(x, y) == Tile::Start(player) {
                        let (wx, wy) = (x as i32 * TILE_PX, y as i32 * TILE_PX);
                        assert!(wx >= cam.x && wx + TILE_PX <= cam.x + VIEW_W, "player {player}'s main is off screen");
                        assert!(wy >= cam.y && wy + TILE_PX <= cam.y + VIEW_H, "player {player}'s main is off screen");
                    }
                }
            }
        }
    }
}
