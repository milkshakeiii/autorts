//! What's on screen: the camera's view of the map, and the bottom panel with the
//! minimap and, in a game, each player's resources and supply.

use std::sync::Arc;

use autorts_sim::data::Resource;
use autorts_sim::combat::Target;
use autorts_sim::game::{Game, GatherPhase, Job, Task};
use autorts_sim::map::{Map, TILE_PX, Tile};
use autorts_sim::terrain::SUB;
use autorts_sim::world::{TICKS_PER_SECOND, World};

use crate::font::{ADVANCE, text, text_shadowed, text_width};
use crate::map_art::MapArt;
use crate::palette::{self, Index};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::shadows::Shadows;
use crate::unit_art::{Colours, MatchArt, Shown};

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

/// Draws the camera's view of the map into the top of the framebuffer: its art, or
/// without any, flat tiles in debug colors.
pub fn draw_world(fb: &mut Framebuffer, map: &Map, cam: Camera, art: Option<&MapArt>) {
    draw_map(fb, map, cam, art, None, 0);
}

fn draw_map(fb: &mut Framebuffer, map: &Map, cam: Camera, art: Option<&MapArt>, game: Option<&Game>, tick: u64) {
    let tx0 = (cam.x / TILE_PX).max(0) as usize;
    let ty0 = (cam.y / TILE_PX).max(0) as usize;
    let tx1 = (((cam.x + VIEW_W) / TILE_PX) as usize + 1).min(map.width());
    let ty1 = (((cam.y + VIEW_H) / TILE_PX) as usize + 1).min(map.height());
    if let Some(art) = art.filter(|a| a.fits(map)) {
        art.draw(fb, cam);
        draw_on_art(fb, map, cam, art, game, tick, (tx0, ty0, tx1, ty1));
        return;
    }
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
    draw_walls(fb, map, cam, (tx0, ty0, tx1, ty1));
    if let Some(g) = game {
        draw_dry_nodes(fb, g, cam);
    }
}

/// Light on the ground and the dotted lines around bases and starts. Matter
/// patches are sprites, drawn with a match's units or by `draw_patches`.
fn draw_on_art(
    fb: &mut Framebuffer, map: &Map, cam: Camera, art: &MapArt, game: Option<&Game>, tick: u64,
    (tx0, ty0, tx1, ty1): (usize, usize, usize, usize),
) {
    // Include the start of a 2x2 pad just off the top or left of the screen.
    for ty in ty0.saturating_sub(1)..ty1 {
        for tx in tx0.saturating_sub(1)..tx1 {
            let t = map.tile(tx, ty);
            let spot = matches!(t, Tile::Base | Tile::Start(_));
            if t != Tile::Energy && !spot {
                continue;
            }
            let (sx, sy) = (tx as i32 * TILE_PX - cam.x, ty as i32 * TILE_PX - cam.y);
            let same = |dx: i32, dy: i32| {
                let (nx, ny) = (tx as i32 + dx, ty as i32 + dy);
                nx >= 0 && ny >= 0 && (nx as usize) < map.width() && (ny as usize) < map.height() && map.tile(nx as usize, ny as usize) == t
            };
            if t == Tile::Energy {
                if same(-1, 0) || same(0, -1) { continue; }
                let node = game.and_then(|g| g.nodes.iter().find(|n| n.rect.0 == tx as i32 && n.rect.1 == ty as i32));
                // A construction site or finished extractor replaces the pad.
                if !node.is_some_and(|n| n.building.is_some()) {
                    art.pads.draw(fb, sx, sy, tick, node.is_some_and(|n| n.remaining_milli == 0));
                }
                continue;
            }
            // The sides that border another kind of tile, a pixel wide: left, top, right, bottom.
            let sides = [
                (!same(-1, 0), (sx, sy, 1, TILE_PX)),
                (!same(0, -1), (sx, sy, TILE_PX, 1)),
                (!same(1, 0), (sx + TILE_PX - 1, sy, 1, TILE_PX)),
                (!same(0, 1), (sx, sy + TILE_PX - 1, TILE_PX, 1)),
            ];
            for (_, (x, y, w, h)) in sides.into_iter().filter(|s| s.0) {
                for yy in y.max(0)..(y + h).min(VIEW_H) {
                    for xx in x.max(0)..(x + w).min(VIEW_W) {
                        let i = yy as usize * FB_W + xx as usize;
                        if fb.px[i] == palette::GROUND && (xx + cam.x + yy + cam.y).rem_euclid(4) < 2 {
                            fb.px[i] = palette::GROUND_SHADE;
                        }
                    }
                }
            }
        }
    }
}

/// The colours for a map shown by itself, over its art: its matter patches'.
pub(crate) fn patch_colours() -> Arc<Colours> {
    let mut shown = Shown::default();
    shown.matter_patches();
    Colours::of(&shown)
}

/// The matter patches of a map shown by itself, over its art: each an outcrop standing
/// on its tile's bottom edge, over the shadows they cast.
fn draw_patches(fb: &mut Framebuffer, map: &Map, cam: Camera, shadows: &Shadows) {
    let set = crate::sprites::SpriteSet::shared();
    let Some(f) = set.prop("patch") else { return };
    // A patch's shadow reaches into the view from a tile or two outside it.
    let tx0 = (cam.x / TILE_PX - 2).max(0) as usize;
    let tx1 = (((cam.x + VIEW_W) / TILE_PX) as usize + 1).min(map.width());
    let ty0 = (cam.y / TILE_PX - 2).max(0) as usize;
    let ty1 = (((cam.y + VIEW_H) / TILE_PX) as usize + 2).min(map.height());
    let tiles = || (ty0..ty1).flat_map(|ty| (tx0..tx1).map(move |tx| (tx as i32, ty as i32))).filter(|&(tx, ty)| map.tile(tx as usize, ty as usize) == Tile::Matter);
    shadows.draw_standing(fb, set, map, cam, f, tiles().map(|(tx, ty)| patch_foot(tx, ty)));
    let table = patch_colours().table(set.terrain(), [None; 2], 0);
    for (tx, ty) in tiles() {
        let (x, y) = patch_at(f, tx, ty);
        set.draw(fb, f, (x - cam.x, y - cam.y), VIEW_H, &table);
    }
}

/// Where a matter patch stands, in world pixels: the middle of its tile's bottom edge.
pub fn patch_foot(tx: i32, ty: i32) -> (i32, i32) {
    (tx * TILE_PX + TILE_PX / 2, (ty + 1) * TILE_PX)
}

/// Where a matter patch's picture goes, in world pixels: standing on its tile's bottom edge.
pub fn patch_at(f: &crate::sprites::Frame, tx: i32, ty: i32) -> (i32, i32) {
    let (x, y) = patch_foot(tx, ty);
    ((x as f32 - f.ax).round() as i32, (y as f32 - f.ay).round() as i32)
}

/// Walls, where high ground meets low ground with no ramp or cliff row between (a
/// north-facing cliff): a dark line along the edge, on the high side.
fn draw_walls(fb: &mut Framebuffer, map: &Map, cam: Camera, (tx0, ty0, tx1, ty1): (usize, usize, usize, usize)) {
    let heights = autorts_sim::terrain::heights(map);
    let w = map.width();
    let wall = |a: (usize, usize), b: (usize, usize)| {
        let (ta, tb) = (map.tile(a.0, a.1), map.tile(b.0, b.1));
        ta != Tile::Cliff && tb != Tile::Cliff && (heights[a.1 * w + a.0] as i32 - heights[b.1 * w + b.0] as i32).abs() >= 2
    };
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let (sx, sy) = (tx as i32 * TILE_PX - cam.x, ty as i32 * TILE_PX - cam.y);
            if ty + 1 < map.height() && wall((tx, ty), (tx, ty + 1)) && sy + TILE_PX + 1 < VIEW_H {
                fb.fill_rect(sx, sy + TILE_PX - 1, TILE_PX, 3, palette::CLIFF);
            }
            if tx + 1 < w && wall((tx, ty), (tx + 1, ty)) && sy < VIEW_H {
                fb.fill_rect(sx + TILE_PX - 1, sy, 3, TILE_PX.min(VIEW_H - sy), palette::CLIFF);
            }
        }
    }
}

/// The minimap's size in logical pixels: one pixel per tile.
pub fn minimap_size(map: &Map) -> (i32, i32) {
    (map.width() as i32, map.height() as i32)
}

/// Draws the bottom panel and the minimap, with the camera's view outlined. With the
/// map's art, the minimap is each tile's color in it, the resources as they were.
pub fn draw_panel(fb: &mut Framebuffer, map: &Map, cam: Camera, art: Option<&MapArt>) {
    fb.fill_rect(0, VIEW_H, VIEW_W, PANEL_H, palette::PANEL);
    fb.fill_rect(0, VIEW_H, VIEW_W, 1, palette::PANEL_LIGHT);
    let (mw, mh) = minimap_size(map);
    fb.rect_outline(MINIMAP_X - 1, MINIMAP_Y - 1, mw + 2, mh + 2, palette::PANEL_DARK);
    let art = art.filter(|a| a.fits(map));
    for y in 0..map.height() {
        for x in 0..map.width() {
            let t = map.tile(x, y);
            match art {
                Some(a) if !matches!(t, Tile::Matter | Tile::Energy) => fb.set_ground(MINIMAP_X + x as i32, MINIMAP_Y + y as i32, a.mini(x, y)),
                _ => fb.set(MINIMAP_X + x as i32, MINIMAP_Y + y as i32, minimap_color(t)),
            }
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

/// Draws units as circles, where there's no match to draw their sprites from (the movement
/// demo): red for player 1, blue for player 2. Fliers float above a shadow, ringed in white.
pub fn draw_units(fb: &mut Framebuffer, world: &World, cam: Camera) {
    draw_units_where(fb, world, cam, |_| true);
}

/// Draws the units that `keep` lets through.
pub fn draw_units_where(fb: &mut Framebuffer, world: &World, cam: Camera, keep: impl Fn(&autorts_sim::world::Unit) -> bool) {
    for fly in [false, true] {
        for u in &world.units {
            let k = &world.kinds[u.kind];
            if k.flies() != fly || u.hidden || !keep(u) {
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

/// Plain tiles only. Maps with art have their own depleted crystals and pads.
fn draw_dry_nodes(fb: &mut Framebuffer, game: &Game, cam: Camera) {
    for n in &game.nodes {
        if n.remaining_milli > 0 {
            continue;
        }
        let (x, y, w, h) = n.rect;
        let (sx, sy) = (x * TILE_PX - cam.x, y * TILE_PX - cam.y);
        if sx > VIEW_W || sy > VIEW_H || sx + w * TILE_PX < 0 || sy + h * TILE_PX < 0 {
            continue;
        }
        fb.fill_rect(sx, sy, w * TILE_PX, h * TILE_PX, palette::DRY);
        fb.rect_outline(sx, sy, w * TILE_PX, h * TILE_PX, palette::DRY_EDGE);
    }
}

/// A progress bar: `done` of `total`.
fn bar(fb: &mut Framebuffer, x: i32, y: i32, w: i32, done: u64, total: u64, c: Index) {
    fb.fill_rect(x, y, w, 4, palette::BAR_BACK);
    let fill = ((w - 2) as u64 * done.min(total)).checked_div(total).map_or(w - 2, |f| f as i32);
    fb.fill_rect(x + 1, y + 1, fill, 2, c);
}

/// The sprite view paints the site and its reveal. The circle view keeps the
/// labelled checkerboard. Both share the progress and queue indicators.
fn draw_buildings(
    fb: &mut Framebuffer, game: &Game, cam: Camera, sprites: Option<&crate::unit_art::buildings::Buildings>,
) {
    if let Some(art) = sprites {
        art.draw(fb, game, cam);
    }
    for b in &game.buildings {
        let k = &game.building_kinds[b.kind];
        let (sx, sy, w, h) = (b.x * TILE_PX - cam.x + 2, b.y * TILE_PX - cam.y + 2, k.w * TILE_PX - 4, k.h * TILE_PX - 4);
        if sx > VIEW_W || sy > VIEW_H || sx + w < 0 || sy + h < 0 {
            continue;
        }
        if !sprites.is_some_and(|s| s.has(b)) {
            let (body, light) = if b.owner == 1 { (palette::BUILDING_1, palette::BUILDING_1_LIGHT) } else { (palette::BUILDING_2, palette::BUILDING_2_LIGHT) };
            fb.fill_rect(sx, sy, w, h, body);
            if !b.complete {
                for yy in (0..h).step_by(4) {
                    for xx in (0..w).step_by(4) {
                        if (xx / 4 + yy / 4) % 2 == 0 {
                            fb.fill_rect(sx + xx, sy + yy, 4.min(w - xx), 4.min(h - yy), light);
                        }
                    }
                }
            }
            fb.rect_outline(sx, sy, w, h, palette::UNIT_OUTLINE);
            let name = k.name.to_uppercase();
            let label = if text_width(&name) <= w - 6 { name } else { name.split(' ').filter_map(|p| p.chars().next()).collect() };
            text_shadowed(fb, sx + (w - text_width(&label)) / 2, sy + 4, &label, palette::WHITE, palette::UNIT_OUTLINE);
        }
        let (bx, bw) = (sx + 4, w - 8);
        if !b.complete {
            bar(fb, bx, sy + h - 8, bw, (k.build_ticks - b.build_ticks_left) as u64, k.build_ticks as u64, palette::BAR_BUILD);
            continue;
        }
        // One bar per job under way (a Hatchery has three), the newest at the bottom.
        for (i, a) in b.active.iter().enumerate() {
            let total = game.job_ticks(b.kind, &a.job);
            let y = sy + h - 8 - 6 * (b.active.len() - 1 - i) as i32;
            bar(fb, bx, y, bw, (total - a.ticks_left) as u64, total as u64, palette::BAR_WORK);
        }
        if !b.queue.is_empty() {
            let q = format!("+{}", b.queue.len());
            text_shadowed(fb, sx + w - 4 - text_width(&q), sy + h - 18 - 6 * b.active.len().saturating_sub(1) as i32, &q, palette::WHITE, palette::UNIT_OUTLINE);
        }
    }
}

/// A small block of matter or energy beside each worker carrying a load home.
fn draw_carried(fb: &mut Framebuffer, game: &Game, cam: Camera) {
    for (&id, task) in &game.tasks {
        let Task::Gather { node: Some(n), phase: GatherPhase::ToDropoff { .. }, .. } = task else { continue };
        let Some(u) = game.world.unit(id) else { continue };
        let r = game.world.kinds[u.kind].radius / SUB;
        let (sx, sy) = (u.pos.x / SUB - cam.x, u.pos.y / SUB - cam.y);
        if sy - r - 4 >= VIEW_H - 4 {
            continue;
        }
        let c = if game.nodes[*n].resource == Resource::Matter { palette::MATTER } else { palette::ENERGY };
        fb.fill_rect(sx - 3, sy - r - 5, 6, 5, palette::UNIT_OUTLINE);
        fb.fill_rect(sx - 2, sy - r - 4, 4, 3, c);
    }
}

/// Supply is kept in halves; shown as a whole number, or with ".5".
fn supply_text(halves: u32) -> String {
    if halves.is_multiple_of(2) { format!("{}", halves / 2) } else { format!("{}.5", halves / 2) }
}

/// Each player's resources, supply, workers and what's being made, beside the
/// minimap, with the game clock.
fn draw_hud(fb: &mut Framebuffer, game: &Game) {
    let x0 = MINIMAP_X + minimap_size(&game.world.map).0 + 16;
    let secs = game.world.tick / TICKS_PER_SECOND as u64;
    let clock = format!("{}:{:02}", secs / 60, secs % 60);
    text(fb, VIEW_W - 12 - text_width(&clock), VIEW_H + 12, &clock, palette::WHITE);
    let max_chars = ((VIEW_W - 12 - x0) / ADVANCE) as usize;
    for (i, p) in game.players.iter().enumerate() {
        let y = VIEW_H + 12 + 50 * i as i32;
        let color = if p.id == 1 { palette::UNIT_1 } else { palette::UNIT_2 };
        let faction = game.factions[p.faction].faction.name.to_uppercase();
        text(fb, x0, y, &format!("PLAYER {}: {faction}", p.id), color);
        let workers = game.world.units.iter().filter(|u| u.owner == p.id && !game.units[u.kind].gather.is_empty()).count();
        let blocked = game.buildings.iter().filter(|b| b.owner == p.id).any(|b| {
            b.queue.iter().any(|j| matches!(j, Job::Train { kind, .. } if !p.has_supply_for(game.units[*kind].supply2)))
        });
        // Less what's promised to buildings on the way (Henry, 2026-12-09).
        let (matter, energy) = game.spendable(p.id);
        let line = format!(
            "MATTER {}   ENERGY {}   SUPPLY {}/{}{}   WORKERS {}",
            matter,
            energy,
            supply_text(p.supply_used2),
            supply_text(p.supply_cap2),
            if blocked { " (BLOCKED)" } else { "" },
            workers
        );
        text(fb, x0, y + 12, &line, palette::WHITE);
        let mut making = Vec::new();
        for b in game.buildings.iter().filter(|b| b.owner == p.id) {
            let k = &game.building_kinds[b.kind];
            if !b.complete {
                making.push(format!("{} {}%", k.name, 100 * (k.build_ticks - b.build_ticks_left) / k.build_ticks.max(1)));
            }
            for a in &b.active {
                let (name, total) = (game.job_name(b.kind, &a.job), game.job_ticks(b.kind, &a.job));
                making.push(format!("{name} {}%", 100 * (total - a.ticks_left) / total.max(1)));
            }
        }
        let mut line = if making.is_empty() { "MAKING NOTHING".to_string() } else { format!("MAKING {}", making.join(", ")) };
        if line.chars().count() > max_chars {
            line = line.chars().take(max_chars.saturating_sub(3)).collect::<String>() + "...";
        }
        text(fb, x0, y + 24, &line, palette::TEXT_DIM);
    }
}

/// Draws buildings on the minimap as blocks in their owner's color.
fn draw_minimap_buildings(fb: &mut Framebuffer, game: &Game) {
    for b in &game.buildings {
        let k = &game.building_kinds[b.kind];
        let c = if b.owner == 1 { palette::BUILDING_1 } else { palette::BUILDING_2 };
        fb.fill_rect(MINIMAP_X + b.x, MINIMAP_Y + b.y, k.w, k.h, c);
    }
}

/// Draws a whole frame, the units as circles. With a game, buildings, loads, health bars and
/// the HUD too.
pub fn draw_frame(fb: &mut Framebuffer, world: &World, game: Option<&Game>, cam: Camera) {
    draw_frame_with(fb, world, game, cam, None, |fb| draw_circles(fb, world, game, cam));
}

/// The same, on the map's art, with its matter patches and the shadows they cast.
pub(crate) fn draw_frame_on(fb: &mut Framebuffer, world: &World, game: Option<&Game>, cam: Camera, art: &MapArt, shadows: &Shadows) {
    draw_frame_with(fb, world, game, cam, Some(art), |fb| {
        if art.fits(&world.map) {
            draw_patches(fb, &world.map, cam, shadows);
        }
        draw_circles(fb, world, game, cam);
    });
}

/// The units as circles and, with a game, what they carry and their fights.
fn draw_circles(fb: &mut Framebuffer, world: &World, game: Option<&Game>, cam: Camera) {
    if let Some(g) = game {
        draw_buildings(fb, g, cam, None);
    }
    draw_units(fb, world, cam);
    if let Some(g) = game {
        draw_carried(fb, g, cam);
        draw_combat(fb, g, cam, None);
    }
}

/// Draws a whole frame of a match, its units as their sprites (`unit_art`): as a player sees
/// it, under fog, or (with `None`) everything. The selected units are ringed.
pub fn draw_match(fb: &mut Framebuffer, game: &Game, cam: Camera, player: Option<u8>, art: &MatchArt, selected: &[u32]) {
    draw_match_selected(fb, game, cam, player, art, selected, &[]);
}

pub(crate) fn draw_match_selected(
    fb: &mut Framebuffer, game: &Game, cam: Camera, player: Option<u8>, art: &MatchArt,
    units: &[u32], buildings: &[u32],
) {
    draw_frame_with(fb, &game.world, Some(game), cam, art.ground(), |fb| {
        draw_buildings(fb, game, cam, Some(&art.buildings));
        art.draw_patches(fb, game, cam);
        art.draw_selected(fb, game, cam, player, units, buildings);
        draw_building_bars(fb, game, cam);
        if let Some(p) = player {
            draw_fog(fb, game, cam, p);
        }
    });
}

/// Darkens what a player can't see now and blacks out what it has never seen. The map's
/// art is darkened to its remembered colors (`palette::GROUND_FOG`), anything else by
/// blacking every other pixel.
fn draw_fog(fb: &mut Framebuffer, game: &Game, cam: Camera, player: u8) {
    let map = &game.world.map;
    let tx0 = (cam.x / TILE_PX).max(0);
    let ty0 = (cam.y / TILE_PX).max(0);
    let tx1 = ((cam.x + VIEW_W) / TILE_PX + 1).min(map.width() as i32);
    let ty1 = ((cam.y + VIEW_H) / TILE_PX + 1).min(map.height() as i32);
    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            if game.visible(player, tx, ty) {
                continue;
            }
            let (sx, sy) = (tx * TILE_PX - cam.x, ty * TILE_PX - cam.y);
            let h = TILE_PX.min(VIEW_H - sy);
            if h <= 0 {
                continue;
            }
            if !game.explored(player, tx, ty) {
                fb.fill_rect(sx, sy, TILE_PX, h, palette::BLACK);
                continue;
            }
            for y in sy.max(0)..(sy + h).min(VIEW_H) {
                for x in sx.max(0)..(sx + TILE_PX).min(VIEW_W) {
                    let i = y as usize * FB_W + x as usize;
                    if matches!(fb.px[i], palette::GROUND | palette::GROUND_SHADE) {
                        fb.ground[i] |= palette::GROUND_FOG;
                    } else if (x - sx) % 2 == y % 2 {
                        fb.px[i] = palette::BLACK;
                    }
                }
            }
        }
    }
}

/// Health bars under hurt units and buildings, and a dotted ring around invisible
/// units. With a player, only for what that player can see.
pub fn draw_combat(fb: &mut Framebuffer, game: &Game, cam: Camera, player: Option<u8>) {
    let bar_at = health_bar;
    for u in &game.world.units {
        if u.hidden || player.is_some_and(|p| u.owner != p && !game.can_see(p, Target::Unit(u.id))) {
            continue;
        }
        let Some(f) = game.fighter(u.id) else { continue };
        let r = game.world.kinds[u.kind].radius / SUB;
        let (sx, sy) = (u.pos.x / SUB - cam.x, u.pos.y / SUB - cam.y);
        if !(-40..=VIEW_W + 40).contains(&sx) || !(-40..=VIEW_H + 40).contains(&sy) {
            continue;
        }
        let max = game.max_hp(u.kind);
        if f.hp < max {
            bar_at(fb, sx, sy + r + 3, (2 * r + 4).max(14), f.hp, max);
        }
        if game.invisible(u.id) {
            for i in 0..24 {
                let a = i as f64 * std::f64::consts::TAU / 24.0;
                let (x, y) = (sx + ((r + 3) as f64 * a.cos()).round() as i32, sy + ((r + 3) as f64 * a.sin()).round() as i32);
                if y < VIEW_H {
                    fb.set(x, y, palette::WHITE);
                }
            }
        }
    }
    draw_building_bars(fb, game, cam);
}

/// A health bar `w` wide, centred on `cx`, its top at `y`: green, then yellow below two
/// thirds, then red below a third.
pub fn health_bar(fb: &mut Framebuffer, cx: i32, y: i32, w: i32, have: i64, max: i64) {
    let (have, max) = (have.max(0), max.max(1));
    if y < 0 || y + 3 > VIEW_H {
        return;
    }
    let x = cx - w / 2;
    fb.fill_rect(x, y, w, 3, palette::BAR_BACK);
    let fill = ((w - 2) as i64 * have / max) as i32;
    let c = if have * 3 > max * 2 {
        palette::HP_GOOD
    } else if have * 3 > max {
        palette::HP_MID
    } else {
        palette::HP_LOW
    };
    fb.fill_rect(x + 1, y + 1, fill, 1, c);
}

/// Health bars on hurt buildings.
fn draw_building_bars(fb: &mut Framebuffer, game: &Game, cam: Camera) {
    for b in &game.buildings {
        let k = &game.building_kinds[b.kind];
        if !b.complete || b.hp >= k.hp {
            continue;
        }
        let (x, y) = (b.x * TILE_PX - cam.x, b.y * TILE_PX - cam.y);
        health_bar(fb, x + k.w * TILE_PX / 2, y + k.h * TILE_PX - 14, k.w * TILE_PX - 12, b.hp, k.hp);
    }
}


/// Draws a whole frame. The caller draws the buildings, units, loads, health bars and fog.
pub fn draw_frame_with(fb: &mut Framebuffer, world: &World, game: Option<&Game>, cam: Camera, art: Option<&MapArt>, units: impl FnOnce(&mut Framebuffer)) {
    fb.px.fill(palette::BLACK);
    draw_map(fb, &world.map, cam, art, game, world.tick);
    units(fb);
    draw_panel(fb, &world.map, cam, art);
    if let Some(g) = game {
        draw_minimap_buildings(fb, g);
    }
    draw_minimap_units(fb, world);
    if let Some(g) = game {
        draw_hud(fb, g);
    }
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
            draw_frame(&mut fb, &world, None, cam);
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
    fn energy_pads_pulse_on_the_ground_and_yield_to_extractors() {
        use crate::map_art::Theme;
        let mut game = Game::demo();
        let index = game.nodes.iter().position(|n| n.resource == Resource::Energy).unwrap();
        let (x, y, w, h) = game.nodes[index].rect;
        assert_eq!((w, h), (2, 2));
        let cam = Camera { x: x * TILE_PX, y: y * TILE_PX };
        let art = MapArt::load("demo", Theme::Prehistoric).unwrap();
        let mut pal = crate::palette::Palette::debug();
        art.set_palette(&mut pal);
        let mut fb = Framebuffer::new();
        let mut sample = |g: &Game, tick, use_art| {
            draw_map(&mut fb, &g.world.map, cam, use_art, Some(g), tick);
            (0..64).flat_map(|y| (0..64).map(move |x| y * FB_W + x))
                .map(|i| pal.shown(fb.px[i], fb.ground[i])).collect::<Vec<_>>()
        };
        let active = sample(&game, 0, Some(&art));
        assert_eq!(active, sample(&game, 1, Some(&art)));
        assert_ne!(active, sample(&game, 24, Some(&art)));
        assert_eq!(active, sample(&game, 96, Some(&art)));
        assert_eq!(active[32 * 64 + 32], 0xd1ffb3);
        assert_eq!(sample(&game, 0, None)[32 * 64 + 32], pal.color(palette::ENERGY));

        game.nodes[index].remaining_milli = 0;
        let dry = sample(&game, 0, Some(&art));
        assert_eq!(dry, sample(&game, 24, Some(&art)));
        assert_ne!(dry, active);
        assert_eq!(sample(&game, 0, None)[32 * 64 + 32], pal.color(palette::DRY));

        game.nodes[index].remaining_milli = 1_000;
        let refinery = game.building_kind_index(0, "refinery").unwrap();
        game.add_building(refinery, 1, x, y, false);
        let site = sample(&game, 0, Some(&art));
        assert_ne!(site, dry);
        for (i, &c) in site.iter().enumerate() {
            let ground = art.at(cam.x as usize + i % 64, cam.y as usize + i / 64);
            assert_eq!(c, pal.shown(palette::GROUND, ground));
        }
        assert_eq!(active[0], site[0], "the corners are transparent");
    }

    #[test]
    fn partially_visible_pads_stay_aligned_and_clear_of_the_panel() {
        let map = demo();
        let art = MapArt::load("demo", crate::map_art::Theme::Moon).unwrap();
        let (x, y) = (18 * TILE_PX, 3 * TILE_PX);
        let mut fb = Framebuffer::new();
        draw_world(&mut fb, &map, Camera { x, y }, Some(&art));
        let center = fb.ground[32 * FB_W + 32];
        assert_ne!(center, art.at(x as usize + 32, y as usize + 32));
        draw_world(&mut fb, &map, Camera { x: x + 32, y: y + 32 }, Some(&art));
        assert_eq!(fb.ground[0], center);

        // The next pad straddles the bottom row of the view.
        let panel = VIEW_H as usize * FB_W;
        fb.ground[panel..].fill(255);
        draw_world(&mut fb, &map, Camera { x: 0, y: 16 * TILE_PX - VIEW_H }, Some(&art));
        assert!(fb.ground[panel..].iter().all(|&c| c == 255));
    }

    #[test]
    fn minimap_matches_the_map_and_clicks_land_where_they_should() {
        let world = empty_world();
        let map = &world.map;
        let mut fb = Framebuffer::new();
        draw_frame(&mut fb, &world, None, Camera { x: 0, y: 0 });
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
