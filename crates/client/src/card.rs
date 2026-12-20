//! A card's face.
//!
//! Henry, 2026-12-19: "Make the cards look like real trading cards, don't make them a pile of
//! text. Use symbols." So a card is a frame in its palette's colours, its name and price
//! along the top, its creature in the palette's skins in a window, a line for what it is and
//! its rarity's gems, a box for its trait and abilities (a symbol and a word each), and its
//! numbers along the bottom, each behind a symbol. No sentences anywhere.
//!
//! *Claude's draft*: the layout, every symbol, and which numbers are on the face (the price,
//! supply, health, damage a second, range, speed and the three defenses; the rest stays in
//! the developer layer).

use autorts_sim::cards::{self, Card, Rarity, Trait};
use autorts_sim::data::{Ability, AttackType, Targets, Unit};

use crate::colors;
use crate::font::{text, text_scaled, text_width};
use crate::palette::{self, Index, Palette};
use crate::present::Framebuffer;
use crate::sprites::{Frame, SpriteSet};
use crate::unit_art;

pub const CARD_W: i32 = 196;
pub const CARD_H: i32 = 274;

/// The cards' own colours, in entries nothing else uses.
pub const PARCHMENT: Index = 92;
pub const PARCHMENT_SHADE: Index = 93;
pub const INK: Index = 94;
pub const GOLD_SHADE: Index = 95;
const SILVER: Index = palette::BASE;
const SILVER_SHADE: Index = palette::BASE_EDGE;
const GOLD: Index = palette::BAR_BUILD;
const BRONZE: Index = palette::ROCK;
const BRONZE_SHADE: Index = palette::ROCK_LIP;

/// The palette the cards are drawn in: the game's, the sprites' in every skin (the match's
/// colours), and the cards' own.
pub fn palette(team: usize) -> Palette {
    let mut pal = Palette::debug();
    unit_art::screen_palette(&mut pal, colors::TEAM[team.min(colors::TEAM.len() - 1)].1);
    pal.set(PARCHMENT, [226, 214, 186]);
    pal.set(PARCHMENT_SHADE, [186, 170, 138]);
    pal.set(INK, [38, 32, 30]);
    pal.set(GOLD_SHADE, [168, 124, 28]);
    pal
}

// ---- Symbols ----
// '#' is the symbol's colour, '+' its shade, 'o' a light.

pub(crate) type Art = &'static [&'static str];

const HEART: Art = &[".##...##.", "#o##.####", "#o#######", "#########", "#########", ".#######.", "..#####..", "...###...", "....#...."];
const SWORD: Art = &[".......##", "......#o#", ".....#o#.", "....#o#..", "+..#o#...", ".+#o#....", "..+#.....", ".+.++....", "+...+...."];
const ARROW: Art = &[".....####", "......###", ".....#.##", "....#...#", "...#.....", "..#......", "+#.......", "++.......", "+.+......"];
const STAR: Art = &["....#....", "....#....", "...###...", "..##o##..", "####o####", "..##o##..", "...###...", "....#....", "....#...."];
const TARGET: Art = &["...###...", "..#...#..", ".#.....#.", "#...#...#", "#..###..#", "#...#...#", ".#.....#.", "..#...#..", "...###..."];
const BOOT: Art = &[".........", "##..##...", ".##..##..", "..##..##.", "...##..##", "..##..##.", ".##..##..", "##..##...", "........."];
const HELM: Art = &["...###...", "..#####..", "..#o###..", "...###...", ".#######.", "#########", "#########", "#########", "........."];
const SHIELD: Art = &["#########", "#########", "#########", "#########", "#########", ".#######.", ".#######.", "..#####..", "...###..."];
const IN_SWORD: Art = &["....#", "...#.", "..#..", "##...", "##..."];
const IN_ARROW: Art = &["..#..", ".###.", "#.#.#", "..#..", "..#.."];
const IN_STAR: Art = &["..#..", ".###.", "#####", ".###.", "..#.."];
const CRYSTAL: Art = &["....#....", "...#o#...", "..#o###..", "..#o###..", ".#o####+.", ".#####++.", "..###++..", "...#++...", "....+...."];
const BOLT: Art = &[".....###.", "....###..", "...###...", "..######.", ".....##..", "....##...", "...##....", "..##.....", "..#......"];
const WING: Art = &[".........", "###......", "#####....", "#######..", ".########", "..######.", "...####..", "....##...", "........."];
const GEM: Art = &["..###..", ".#o###.", "#o####+", ".####+.", "..##+..", "...+..."];

const FLAME: Art = &[".....#.....", "....##.....", "....###....", "...####.#..", "..#####.##.", ".###o#####.", ".##ooo####.", "###ooo#####", ".##ooo####.", ".###o####..", "...#####..."];
const DROP: Art = &[".....#.....", ".....#.....", "....###....", "....###....", "...#####...", "..#######..", ".##o######.", ".#o#######.", ".#o#######.", "..#######..", "...#####..."];
const FLAKE: Art = &[".....#.....", "..#.###.#..", "...#.#.#...", ".#..###..#.", "..#.#o#.#..", "####ooo####", "..#.#o#.#..", ".#..###..#.", "...#.#.#...", "..#.###.#..", ".....#....."];
const PLATE: Art = &["###########", "#ooo#######", "#o#########", "#o###+#####", "####+++####", "###+++++###", ".###+++###.", ".####+####.", "..#######..", "...#####...", ".....#....."];
const FEATHER: Art = &["........###", "......####.", ".....####..", "....####.#.", "...####.##.", "..####.##..", "..###.##...", ".+##.##....", ".++.##.....", "+..........", "+.........."];
const EYE: Art = &["...........", "....###....", "..#######..", ".##.....##.", "##..###..##", "#..#####..#", "##..###..##", ".##.....##.", "..#######..", "....###....", "..........."];
const LEAF: Art = &[".......###.", ".....#####.", "....######.", "...#####o#.", "..#####o##.", "..####o###.", ".####o###..", ".###o###...", ".#+####....", "++.........", "+.........."];
const PAW: Art = &["...........", "..##...##..", "..##...##..", "##.......##", "##..###..##", "...#####...", "..#######..", "..#######..", "..#######..", "...##.##...", "..........."];

const CHEVRONS: Art = &[".....#.....", "....###....", "...#####...", "..###.###..", ".###...###.", "###..#..###", "....###....", "...#####...", "..###.###..", ".###...###.", "###.....###"];
const CROSS: Art = &["....###....", "....###....", "....###....", "....###....", "###########", "###########", "###########", "....###....", "....###....", "....###....", "....###...."];
const BUBBLE: Art = &["...#####...", "..#.....#..", ".#..oo...#.", "#..o......#", "#.o.......#", "#.........#", "#.........#", "#.........#", ".#.......#.", "..#.....#..", "...#####..."];
const CLOUD: Art = &["...........", "....###....", "...#####...", ".########..", "###########", "###########", ".#########.", "...........", ".+..+..+...", "..+..+..+..", "..........."];
const SKULL: Art = &["..#######..", ".#########.", "###########", "#..##.##..#", "#..##.##..#", "###########", ".####.####.", "..#######..", "..#.#.#.#..", "..#.#.#.#..", "..........."];
const BURST: Art = &[".....#.....", ".#...#...#.", "..#..#..#..", "...#.#.#...", "....###....", "####ooo####", "....###....", "...#.#.#...", "..#..#..#..", ".#...#...#.", ".....#....."];
const LOCK: Art = &["...#####...", "..##...##..", "..#.....#..", "..#.....#..", "###########", "###########", "####.o.####", "####.o.####", "#####o#####", "###########", "###########"];
const RINGS: Art = &["...#####...", "..#.....#..", ".#..###..#.", "#..#...#..#", "#.#..o..#.#", "#.#.ooo.#.#", "#.#..o..#.#", "#..#...#..#", ".#..###..#.", "..#.....#..", "...#####..."];
const MAW: Art = &["...........", ".#########.", "###########", "#.#.#.#.#.#", "...........", "...........", "#.#.#.#.#.#", "###########", "###########", ".#########.", "..........."];

/// Draws a symbol with its top-left at a point.
pub fn symbol(fb: &mut Framebuffer, x: i32, y: i32, art: Art, c: [Index; 3]) {
    for (r, row) in art.iter().enumerate() {
        for (k, ch) in row.bytes().enumerate() {
            let i = match ch {
                b'#' => c[0],
                b'+' => c[1],
                b'o' => c[2],
                _ => continue,
            };
            fb.set(x + k as i32, y + r as i32, i);
        }
    }
}

fn attack_symbol(kind: AttackType) -> Art {
    match kind {
        AttackType::Melee => SWORD,
        AttackType::Ranged => ARROW,
        AttackType::Special => STAR,
    }
}

pub(crate) fn trait_symbol(t: &Trait) -> Art {
    match t {
        Trait::None => PAW,
        Trait::Splash { .. } => FLAME,
        Trait::Poison { .. } => DROP,
        Trait::Slow { .. } => FLAKE,
        Trait::Weaken { .. } => EYE,
        Trait::Defense { .. } => PLATE,
        Trait::Speed { .. } => FEATHER,
        Trait::Regen { .. } => LEAF,
    }
}

fn ability_symbol(a: &Ability) -> Art {
    match a {
        Ability::Stim { .. } => CHEVRONS,
        Ability::Heal { .. } => CROSS,
        Ability::DefensiveMatrix { .. } => BUBBLE,
        Ability::SlowCloud { .. } => CLOUD,
        Ability::PoisonCloud { .. } => SKULL,
        Ability::SpellAttack { .. } => BURST,
        Ability::Lockdown { .. } => LOCK,
        Ability::Emp { .. } => RINGS,
        Ability::Deathtouch { .. } => MAW,
        _ => PAW,
    }
}

/// A number as short as it can be said: whole if it is, or to a tenth.
pub fn short(x: f64) -> String {
    let t = (x * 10.0).round() / 10.0;
    if (t - t.round()).abs() < 1e-9 { format!("{t:.0}") } else { format!("{t:.1}") }
}

/// A rectangle with its corners cut.
fn slab(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, cut: i32, c: Index) {
    for k in 0..cut {
        let inset = cut - k;
        fb.fill_rect(x + inset, y + k, w - 2 * inset, 1, c);
        fb.fill_rect(x + inset, y + h - 1 - k, w - 2 * inset, 1, c);
    }
    fb.fill_rect(x, y + cut, w, h - 2 * cut, c);
}

/// The skin a palette's frame is in: its main colour's two entries (the first skin, the
/// natural one, for the palette with none).
fn frame_colours(p: &cards::Palette) -> (Index, Index) {
    colors::skin_index(colors::skin_of(p.skin.as_deref()))
}

fn rarity_colours(r: Rarity) -> (Index, Index) {
    match r {
        Rarity::Common => (BRONZE, BRONZE_SHADE),
        Rarity::Uncommon => (SILVER, SILVER_SHADE),
        Rarity::Rare => (GOLD, GOLD_SHADE),
    }
}

/// A frame of a sprite through a colouring, its middle at a point, `scale` times its size,
/// kept inside a rectangle.
pub(crate) fn blit(fb: &mut Framebuffer, f: &Frame, table: &[Index; 256], (cx, cy): (i32, i32), scale: i32, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
    let set = SpriteSet::shared();
    let (left, top) = (cx - f.w as i32 * scale / 2, cy - f.h as i32 * scale / 2);
    for r in 0..f.h {
        for c in 0..f.w {
            let i = set.pixel(f, c, r);
            if i == 0 {
                continue;
            }
            let (px, py) = (left + c as i32 * scale, top + r as i32 * scale);
            let (ax, ay) = (px.max(x0), py.max(y0));
            let (bx, by) = ((px + scale).min(x1), (py + scale).min(y1));
            if bx > ax && by > ay {
                fb.fill_rect(ax, ay, bx - ax, by - ay, table[i as usize]);
            }
        }
    }
}

/// The picture a creature's card shows: standing (or flying), turned half toward us.
pub fn portrait(sprite: &str, flies: bool) -> Option<&'static Frame> {
    let name = sprite.trim_end_matches("_air");
    let u = SpriteSet::shared().units.iter().find(|u| u.name == name)?;
    const SE: usize = 1;
    if flies { u.fly[SE].first().or(u.fly[0].first()) } else { Some(&u.stand[SE]).filter(|f| f.w > 0).or(Some(&u.stand[0])) }
}

/// The set a creature's sprite is drawn in, as a word.
fn set_word(sprite: &str, flies: bool) -> String {
    let set = &autorts_sim::art::form(sprite, flies).set;
    set.trim_end_matches('s').to_uppercase()
}

/// A trait's word and its number.
pub(crate) fn trait_line(p: &cards::Palette) -> Option<String> {
    let label = p.label.as_deref()?.to_uppercase();
    let n = match p.gives {
        Trait::None => return None,
        Trait::Splash { radius } => short(radius),
        Trait::Poison { share } => format!("+{}%", short(share * 100.0)),
        Trait::Slow { move_percent, .. } => format!("-{}%", short(move_percent)),
        Trait::Weaken { defense_percent, max_stacks, .. } => format!("-{}% X{max_stacks}", short(defense_percent)),
        Trait::Defense { add } => format!("+{}", short(add)),
        Trait::Speed { percent } => format!("+{}%", short(percent)),
        Trait::Regen { percent } => format!("{}%", short(percent)),
    };
    Some(format!("{label} {n}"))
}

/// Draws a card with its top-left corner at a point.
pub fn draw(fb: &mut Framebuffer, x: i32, y: i32, card: &Card, unit: &Unit) {
    let all = cards::cards();
    let (Some(p), Some(c)) = (all.palette(&card.palette), all.creature(&card.creature)) else { return };
    let (main, shade) = frame_colours(p);
    let (gem, gem_shade) = rarity_colours(card.rarity);
    let (w, h) = (CARD_W, CARD_H);

    // The frame: an outline, the palette's colour, its shade along the bottom and right,
    // and a line of the rarity's metal inside.
    slab(fb, x, y, w, h, 4, palette::BLACK);
    slab(fb, x + 1, y + 1, w - 2, h - 2, 3, shade);
    slab(fb, x + 1, y + 1, w - 4, h - 4, 3, main);
    fb.rect_outline(x + 5, y + 5, w - 10, h - 10, gem);
    fb.rect_outline(x + 6, y + 6, w - 12, h - 12, gem_shade);

    // The name plate: the adjective over the creature, and the price at its right.
    let (px, py, pw, ph) = (x + 9, y + 9, w - 18, 30);
    fb.fill_rect(px, py, pw, ph, INK);
    fb.rect_outline(px, py, pw, ph, shade);
    text(fb, px + 5, py + 4, &p.name.to_uppercase(), main);
    text_scaled(fb, px + 5, py + 13, &c.name.to_uppercase(), palette::WHITE, 2);
    let price = |fb: &mut Framebuffer, row: i32, art: Art, cs: [Index; 3], n: u32| {
        let s = n.to_string();
        let tx = px + pw - 5 - text_width(&s);
        text(fb, tx, py + 5 + row * 12, &s, palette::WHITE);
        symbol(fb, tx - 12, py + 4 + row * 12, art, cs);
    };
    price(fb, 0, CRYSTAL, [palette::MATTER, palette::MATTER_EDGE, palette::WHITE], unit.cost.matter);
    if unit.cost.energy > 0 {
        price(fb, 1, BOLT, [palette::ENERGY, palette::ENERGY_EDGE, palette::WHITE], unit.cost.energy);
    }

    // The window: the creature in the palette's skins, on a glow of its colour.
    let (ax, ay, aw, ah) = (x + 9, y + 42, w - 18, 104);
    fb.fill_rect(ax, ay, aw, ah, INK);
    let (mx, my) = (ax + aw / 2, ay + ah / 2);
    for dy in -(ah / 2)..ah / 2 {
        for dx in -(aw / 2)..aw / 2 {
            // An oval, solid inside and breaking up toward its edge.
            let d = (dx * dx) as f64 / (80.0 * 80.0) + (dy * dy) as f64 / (46.0 * 46.0);
            let on = d < 0.45 || (d < 0.75 && (dx + dy) % 2 == 0) || (d < 1.0 && dx % 2 == 0 && dy % 2 == 0);
            if on {
                fb.set(mx + dx, my + dy, shade);
            }
        }
    }
    if let Some(f) = portrait(&c.sprite, c.flies) {
        let table = unit_art::skin_table(colors::skin_rgb(p.skin.as_deref()), colors::skin_rgb(p.skin2.as_deref()));
        // Twice its size, or three times if that fits. One too big for the window at twice
        // its size is shown from the top down, as much of it as fits: a close look at
        // something big.
        let (fw, fh) = (f.w as i32, f.h as i32);
        let scale = if fw * 3 <= aw - 8 && fh * 3 <= ah - 6 { 3 } else { 2 };
        let cy = if fh * scale > ah - 4 { ay + 3 + fh * scale / 2 } else { my };
        blit(fb, f, &table, (mx, cy), scale, (ax + 1, ay + 1, ax + aw - 1, ay + ah - 1));
    }
    fb.rect_outline(ax, ay, aw, ah, palette::BLACK);

    // The line under it: what it is, its size, wings if it flies, and its rarity's gems.
    let (lx, ly, lw, lh) = (x + 9, y + 149, w - 18, 13);
    fb.fill_rect(lx, ly, lw, lh, INK);
    fb.rect_outline(lx, ly, lw, lh, shade);
    let mut tx = lx + 5 + text(fb, lx + 5, ly + 3, &set_word(&c.sprite, c.flies), palette::TEXT_DIM) + 6;
    for _ in 0..c.size {
        fb.fill_rect(tx, ly + 4, 4, 5, palette::TEXT_DIM);
        tx += 6;
    }
    if c.flies {
        symbol(fb, tx + 3, ly + 2, WING, [palette::WHITE; 3]);
    }
    let gems = match card.rarity {
        Rarity::Common => 1,
        Rarity::Uncommon => 2,
        Rarity::Rare => 3,
    };
    for k in 0..gems {
        symbol(fb, lx + lw - 12 - k * 9, ly + 4, GEM, [gem, gem_shade, palette::WHITE]);
    }

    // The box: the palette's trait and the creature's abilities, a symbol and a word each.
    let (bx, by, bw, bh) = (x + 9, y + 165, w - 18, 49);
    fb.fill_rect(bx, by, bw, bh, PARCHMENT);
    fb.rect_outline(bx, by, bw, bh, PARCHMENT_SHADE);
    let mut rows: Vec<(Art, [Index; 3], String)> = Vec::new();
    if let Some(line) = trait_line(p) {
        rows.push((trait_symbol(&p.gives), [shade, INK, main], line));
    }
    for a in &unit.abilities {
        rows.push((ability_symbol(a), [INK, PARCHMENT_SHADE, PARCHMENT], a.name().to_uppercase()));
    }
    if rows.is_empty() {
        // Nothing but the creature itself: its mark, faint.
        symbol(fb, bx + bw / 2 - 5, by + bh / 2 - 5, PAW, [PARCHMENT_SHADE; 3]);
    }
    let top = by + (bh - rows.len() as i32 * 15) / 2 + 2;
    for (k, (art, cs, word)) in rows.iter().enumerate() {
        let ry = top + k as i32 * 15;
        symbol(fb, bx + 7, ry, art, *cs);
        text(fb, bx + 24, ry + 2, word, INK);
    }

    // The numbers. Big: damage a second, behind its kind of attack, and health.
    let (sx, sy, sw, sh) = (x + 9, y + 217, w - 18, 48);
    fb.fill_rect(sx, sy, sw, sh, INK);
    fb.rect_outline(sx, sy, sw, sh, shade);
    let a = unit.attacks.first();
    if let Some(a) = a {
        symbol(fb, sx + 6, sy + 7, attack_symbol(a.kind), [palette::WHITE, palette::TEXT_DIM, PARCHMENT]);
        let n = short(if a.cooldown > 0.0 { (a.damage / a.cooldown).round() } else { 0.0 });
        let end = sx + 19 + text_scaled(fb, sx + 19, sy + 5, &n, palette::WHITE, 2);
        // What it can hit besides the ground.
        if matches!(a.targets, Targets::Both | Targets::Air) {
            symbol(fb, end + 4, sy + 7, WING, [palette::TEXT_DIM; 3]);
        }
    }
    let hp = short(unit.health.round());
    let hx = sx + sw - 6 - text_width(&hp) * 2;
    text_scaled(fb, hx, sy + 5, &hp, palette::WHITE, 2);
    symbol(fb, hx - 13, sy + 7, HEART, [palette::HP_LOW, palette::HP_LOW, palette::WHITE]);
    // Small: range, speed and supply, then the three defenses.
    let cell = (sw - 8) / 3;
    let small = |fb: &mut Framebuffer, col: i32, row: i32, art: Art, cs: [Index; 3], s: &str| {
        let (cx, cy) = (sx + 6 + col * cell, sy + 23 + row * 12);
        symbol(fb, cx, cy, art, cs);
        text(fb, cx + 13, cy + 1, s, palette::WHITE);
    };
    let dim = [palette::TEXT_DIM, palette::PANEL_LIGHT, palette::WHITE];
    if let Some(a) = a {
        small(fb, 0, 0, TARGET, dim, &short(a.range));
    }
    small(fb, 1, 0, BOOT, dim, &short(unit.speed));
    small(fb, 2, 0, HELM, dim, &short(unit.supply));
    for (col, (inner, d)) in [(IN_SWORD, unit.defenses.melee), (IN_ARROW, unit.defenses.ranged), (IN_STAR, unit.defenses.special)].into_iter().enumerate() {
        let col = col as i32;
        small(fb, col, 1, SHIELD, [if d > 0.0 { palette::TEXT_DIM } else { palette::PANEL_LIGHT }; 3], &short(d));
        symbol(fb, sx + 6 + col * cell + 2, sy + 23 + 12 + 1, inner, [INK; 3]);
    }
}
