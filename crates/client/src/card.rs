//! A card's face.
//!
//! Henry, 2026-12-19: "Make the cards look like real trading cards, don't make them a pile of
//! text. Use symbols." So a card is a frame in its palette's colours, its name and price
//! along the top, its creature in the palette's skins in a window, a line for what it is and
//! its rarity's gems, a box for its trait and abilities (a symbol and a word each), and its
//! numbers along the bottom, each behind a symbol. No sentences on it: what its trait and
//! abilities do is said beside it while the pointer is on it (`describe`).
//!
//! A research card is the same card with the symbols of what it raises in the window
//! (`research_face`).
//!
//! *Claude's draft*: the layout, every symbol, and which numbers are on the face (the price,
//! supply, health, damage a second, range, speed and the three defenses; the rest stays in
//! the developer layer).

use autorts_sim::cards::{self, Card, Deck, Pick, Rarity, Reach, Study, Trait};
use autorts_sim::data::{Ability, AttackType, BuffOn, Cost, Targets, Unit};

use crate::colors;
use crate::describe;
use crate::font::{text, text_scaled, text_width};
use crate::palette::{self, Index, Palette};
use crate::present::Framebuffer;
use crate::sprites::{Frame, SpriteSet, Table};
use crate::unit_art::{Colours, Shown, Skins, skins_of};

pub const CARD_W: i32 = 196;
pub const CARD_H: i32 = 274;

/// The cards' own colours, in entries nothing else uses.
pub const PARCHMENT: Index = 92;
pub const PARCHMENT_SHADE: Index = 93;
pub const INK: Index = 94;
const INK_RGB: [u8; 3] = [38, 32, 30];
pub const GOLD_SHADE: Index = 95;
/// A worker's frame: the team's colour, and its shade.
pub const TEAM_FRAME: Index = 56;
pub const TEAM_FRAME_SHADE: Index = 57;
const SILVER: Index = palette::BASE;
const SILVER_SHADE: Index = palette::BASE_EDGE;
const GOLD: Index = palette::BAR_BUILD;
const BRONZE: Index = palette::ROCK;
const BRONZE_SHADE: Index = palette::ROCK_LIP;

/// The palette the cards are drawn in: the game's, the creatures' (`Face::show`), and the
/// cards' own.
pub fn palette(team: usize, creatures: &Colours) -> Palette {
    let mut pal = creatures.screen(team);
    pal.set(PARCHMENT, [226, 214, 186]);
    pal.set(PARCHMENT_SHADE, [186, 170, 138]);
    pal.set(INK, INK_RGB);
    pal.set(GOLD_SHADE, [168, 124, 28]);
    let rgb = colors::TEAM[team.min(colors::TEAM.len() - 1)].1;
    pal.set(TEAM_FRAME, rgb);
    pal.set(TEAM_FRAME_SHADE, rgb.map(|v| (v as u32 * 3 / 5) as u8));
    pal
}

// ---- Symbols ----
// '#' is the symbol's colour, '+' its shade, 'o' a light.

pub(crate) type Art = &'static [&'static str];

pub(crate) const HEART: Art = &[".##...##.", "#o##.####", "#o#######", "#########", "#########", ".#######.", "..#####..", "...###...", "....#...."];
pub(crate) const SWORD: Art = &[".......##", "......#o#", ".....#o#.", "....#o#..", "+..#o#...", ".+#o#....", "..+#.....", ".+.++....", "+...+...."];
pub(crate) const ARROW: Art = &[".....####", "......###", ".....#.##", "....#...#", "...#.....", "..#......", "+#.......", "++.......", "+.+......"];
pub(crate) const STAR: Art = &["....#....", "....#....", "...###...", "..##o##..", "####o####", "..##o##..", "...###...", "....#....", "....#...."];
pub(crate) const TARGET: Art = &["...###...", "..#...#..", ".#.....#.", "#...#...#", "#..###..#", "#...#...#", ".#.....#.", "..#...#..", "...###..."];
pub(crate) const BOOT: Art = &[".........", "##..##...", ".##..##..", "..##..##.", "...##..##", "..##..##.", ".##..##..", "##..##...", "........."];
pub(crate) const HELM: Art = &["...###...", "..#####..", "..#o###..", "...###...", ".#######.", "#########", "#########", "#########", "........."];
pub(crate) const SHIELD: Art = &["#########", "#########", "#########", "#########", "#########", ".#######.", ".#######.", "..#####..", "...###..."];
pub(crate) const IN_SWORD: Art = &["....#", "...#.", "..#..", "##...", "##..."];
pub(crate) const IN_ARROW: Art = &["..#..", ".###.", "#.#.#", "..#..", "..#.."];
pub(crate) const IN_STAR: Art = &["..#..", ".###.", "#####", ".###.", "..#.."];
pub(crate) const CRYSTAL: Art = &["....#....", "...#o#...", "..#o###..", "..#o###..", ".#o####+.", ".#####++.", "..###++..", "...#++...", "....+...."];
pub(crate) const BOLT: Art = &[".....###.", "....###..", "...###...", "..######.", ".....##..", "....##...", "...##....", "..##.....", "..#......"];
pub(crate) const WING: Art = &[".........", "###......", "#####....", "#######..", ".########", "..######.", "...####..", "....##...", "........."];
/// Climbs cliffs: an arrow up beside a ledge.
pub(crate) const CLIMB: Art = &["..#......", ".###.....", "#.#.#....", "..#..####", "..#..####", ".....####", "#########", "#########", "........."];
pub(crate) const GEM: Art = &["..###..", ".#o###.", "#o####+", ".####+.", "..##+..", "...+..."];

pub(crate) const FLAME: Art = &[".....#.....", "....##.....", "....###....", "...####.#..", "..#####.##.", ".###o#####.", ".##ooo####.", "###ooo#####", ".##ooo####.", ".###o####..", "...#####..."];
pub(crate) const DROP: Art = &[".....#.....", ".....#.....", "....###....", "....###....", "...#####...", "..#######..", ".##o######.", ".#o#######.", ".#o#######.", "..#######..", "...#####..."];
pub(crate) const FLAKE: Art = &[".....#.....", "..#.###.#..", "...#.#.#...", ".#..###..#.", "..#.#o#.#..", "####ooo####", "..#.#o#.#..", ".#..###..#.", "...#.#.#...", "..#.###.#..", ".....#....."];
/// A magnifying glass: Watchful's.
pub(crate) const LENS: Art = &["..#####....", ".#ooooo#...", "#oo++ooo#..", "#o+ooooo#..", "#o+ooooo#..", "#ooooooo#..", "#ooooooo#..", ".#ooooo#...", "..########.", ".......####", "........##."];
/// A hood with two eyes in it: Veiled's. All in its one colour, which has to read on parchment and on the dark.
pub(crate) const HOOD: Art = &["...#####...", "..#######..", ".##.....##.", ".#.......#.", ".#.##.##.#.", ".#.......#.", ".##.....##.", "..##...##..", ".####.####.", "###########", "###########"];
/// A stopwatch: Ready's.
pub(crate) const STOPWATCH: Art = &["....###....", ".....#...#.", "...#####.#.", "..#ooooo#..", ".#oo+oooo#.", ".#oo+oooo#.", ".#oo+++oo#.", ".#ooooooo#.", ".#ooooooo#.", "..#ooooo#..", "...#####..."];
/// An arrow up beside a ledge, `CLIMB` larger: Nimble's.
pub(crate) const LEDGE: Art = &["..#........", ".###.......", "#.#.#......", "..#........", "..#...ooooo", "..#...#####", "..#...#####", "......#####", "ooooooo####", "###########", "###########"];
/// Binoculars: Keen's.
pub(crate) const BINOCULARS: Art = &["...........", "..##...##..", ".####.####.", ".#########.", "###########", "#ooo###ooo#", "#+oo#.#+oo#", "#ooo#.#ooo#", "#####.#####", ".###...###.", "..........."];
/// A turtle's shell from the side, a dome of scutes on its rim: Shelled's.
pub(crate) const SHELL: Art = &["...........", "...#####...", "..#o+o+o#..", ".#oo+o+oo#.", ".#o+ooo+o#.", "#oo+ooo+oo#", "#o+ooooo+o#", "###########", "#ooooooooo#", ".#########.", "..........."];
pub(crate) const PLATE: Art = &["###########", "#ooo#######", "#o#########", "#o###+#####", "####+++####", "###+++++###", ".###+++###.", ".####+####.", "..#######..", "...#####...", ".....#....."];
pub(crate) const FEATHER: Art = &["........###", "......####.", ".....####..", "....####.#.", "...####.##.", "..####.##..", "..###.##...", ".+##.##....", ".++.##.....", "+..........", "+.........."];
pub(crate) const EYE: Art = &["...........", "....###....", "..#######..", ".##.....##.", "##..###..##", "#..#####..#", "##..###..##", ".##.....##.", "..#######..", "....###....", "..........."];
pub(crate) const LEAF: Art = &[".......###.", ".....#####.", "....######.", "...#####o#.", "..#####o##.", "..####o###.", ".####o###..", ".###o###...", ".#+####....", "++.........", "+.........."];
pub(crate) const PAW: Art = &["...........", "..##...##..", "..##...##..", "##.......##", "##..###..##", "...#####...", "..#######..", "..#######..", "..#######..", "...##.##...", "..........."];

pub(crate) const CHEVRONS: Art = &[".....#.....", "....###....", "...#####...", "..###.###..", ".###...###.", "###..#..###", "....###....", "...#####...", "..###.###..", ".###...###.", "###.....###"];
pub(crate) const CROSS: Art = &["....###....", "....###....", "....###....", "....###....", "###########", "###########", "###########", "....###....", "....###....", "....###....", "....###...."];
pub(crate) const BUBBLE: Art = &["...#####...", "..#.....#..", ".#..oo...#.", "#..o......#", "#.o.......#", "#.........#", "#.........#", "#.........#", ".#.......#.", "..#.....#..", "...#####..."];
pub(crate) const CLOUD: Art = &["...........", "....###....", "...#####...", ".########..", "###########", "###########", ".#########.", "...........", ".+..+..+...", "..+..+..+..", "..........."];
pub(crate) const SKULL: Art = &["..#######..", ".#########.", "###########", "#..##.##..#", "#..##.##..#", "###########", ".####.####.", "..#######..", "..#.#.#.#..", "..#.#.#.#..", "..........."];
pub(crate) const BURST: Art = &[".....#.....", ".#...#...#.", "..#..#..#..", "...#.#.#...", "....###....", "####ooo####", "....###....", "...#.#.#...", "..#..#..#..", ".#...#...#.", ".....#....."];
pub(crate) const LOCK: Art = &["...#####...", "..##...##..", "..#.....#..", "..#.....#..", "###########", "###########", "####.o.####", "####.o.####", "#####o#####", "###########", "###########"];
pub(crate) const RINGS: Art = &["...#####...", "..#.....#..", ".#..###..#.", "#..#...#..#", "#.#..o..#.#", "#.#.ooo.#.#", "#.#..o..#.#", "#..#...#..#", ".#..###..#.", "..#.....#..", "...#####..."];
pub(crate) const MAW: Art = &["...........", ".#########.", "###########", "#.#.#.#.#.#", "...........", "...........", "#.#.#.#.#.#", "###########", "###########", ".#########.", "..........."];

/// A drop with a cross in it: a heal from what it hits (lifelink).
pub(crate) const DRINK: Art = &[".....#.....", "....###....", "....###....", "...##o##...", "..###o###..", ".##ooooo##.", ".####o####.", ".####o####.", ".#########.", "..#######..", "....###...."];
/// A blade with sparks: an attack that costs something.
pub(crate) const EDGE: Art = &["........###", ".+.....#o##", "+++...#o##.", ".+...#o##..", "....#o##...", "#..#o##..+.", ".##o##..+++", ".+##.....+.", "++.#.......", "+...#......", "..........."];
/// Up and over, down on another spot: blink.
pub(crate) const LEAP: Art = &["...........", "..+###.....", ".+....##...", "+.......#..", "+.......#..", "+.....#####", "+......###.", "+.......#..", "...........", "+++.....###", "..........."];
/// A drop struck through: mana burnt.
pub(crate) const BURNT: Art = &[".....#....#", "....#.#..#.", "....#.#.#..", "...#...#...", "..#...#.#..", ".#...#...#.", ".#..#....#.", ".#.#.....#.", "..#.....#..", ".#.#####...", "#.........."];
/// Buffs: an arrow up, by itself, beside someone, over a patch of ground, and with waves.
/// Every card helped, and a place for research: an arrow up.
pub(crate) const UP: Art = &["....#....", "...###...", "..#####..", ".#######.", "...###...", "...###...", "...###...", "...###...", "........."];
/// Round and back to where it started, as something else: a unit that turns into another, and
/// a place for one that's turned into.
pub(crate) const TURN: Art = &["..#####....", ".##...##...", "##.....##..", "#.......#..", "#.....#####", "#......###.", "##......#..", ".##........", "..#####...."];
/// How many of the deck's cards: one behind another.
pub(crate) const CARDS: Art = &["..######.", "..#....#.", "######.#.", "#....#.#.", "#....#.#.", "#....#.#.", "#....###.", "#....#...", "######..."];
pub(crate) const RAISE_SELF: Art = &[".....#.....", "....###....", "...#####...", "..#######..", ".####o####.", "....#o#....", "....#o#....", "....#o#....", "....#o#....", "....###....", "..........."];
pub(crate) const RAISE_ALLY: Art = &["........#..", "..++...###.", ".++++.#####", ".++++...#..", "..++....#..", "........#..", ".++++...#..", "++++++.....", "++++++.....", "++++++.....", "..........."];
pub(crate) const RAISE_AREA: Art = &[".....#.....", "....###....", "...#####...", ".....#.....", ".....#.....", "..##.#.##..", "##...#...##", "#.........#", "##.......##", "..##.#.##..", "..........."];
pub(crate) const RAISE_AURA: Art = &["..#.....#..", ".#...#...#.", "#...###...#", "#..#####..#", "#....#....#", "#....#....#", "#....#....#", "#....#....#", ".#.......#.", "..#.....#..", "..........."];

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

pub(crate) fn attack_symbol(kind: AttackType) -> Art {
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
        Trait::Shift { .. } => SHELL,
        Trait::Speed { .. } => FEATHER,
        Trait::Regen { .. } => LEAF,
        Trait::Thrift => CRYSTAL,
        Trait::Detect => LENS,
        Trait::Veil { .. } => HOOD,
        Trait::Rapid { .. } => STOPWATCH,
        Trait::Climb => LEDGE,
        Trait::Sight { .. } => BINOCULARS,
    }
}

pub(crate) fn ability_symbol(a: &Ability) -> Art {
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
        Ability::EnhancedAttack { mana_cost, health_cost, effects, .. } => {
            let drinks = effects.iter().any(|e| matches!(e, autorts_sim::data::Effect::Lifelink { .. }));
            if drinks && *mana_cost == 0.0 && *health_cost == 0.0 { DRINK } else { EDGE }
        }
        Ability::Blink { .. } => LEAP,
        Ability::ManaBurn { .. } => BURNT,
        Ability::Buff { on, .. } => match on {
            BuffOn::Myself => RAISE_SELF,
            BuffOn::Ally => RAISE_ALLY,
            BuffOn::Area => RAISE_AREA,
            BuffOn::Aura => RAISE_AURA,
        },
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
pub(crate) fn frame_colours(p: &cards::Palette) -> (Index, Index) {
    colors::skin_entries(p.skin.as_deref())
}

pub(crate) fn rarity_colours(r: Rarity) -> (Index, Index) {
    match r {
        Rarity::Common => (BRONZE, BRONZE_SHADE),
        Rarity::Uncommon => (SILVER, SILVER_SHADE),
        Rarity::Rare => (GOLD, GOLD_SHADE),
    }
}

/// A frame of a sprite through a colouring, its middle at a point, `scale` times its size,
/// kept inside a rectangle.
pub(crate) fn blit(fb: &mut Framebuffer, f: &Frame, table: &Table, (cx, cy): (i32, i32), scale: i32, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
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

/// A trait's word and its number, on a card's unit if there is one.
pub(crate) fn trait_line(p: &cards::Palette, unit: Option<&Unit>) -> Option<String> {
    let label = p.label.as_deref()?.to_uppercase();
    Some(match trait_number(p, unit) {
        Some(n) => format!("{label} {n}"),
        None => label,
    })
}

/// A trait's number, without its word; none for a trait that has only its word.
pub(crate) fn trait_number(p: &cards::Palette, unit: Option<&Unit>) -> Option<String> {
    Some(match p.gives {
        Trait::None | Trait::Thrift | Trait::Detect | Trait::Veil { .. } | Trait::Climb => return None,
        // The seconds its unit trains in, or how much less than its rarity's time.
        Trait::Rapid { percent } => unit.map_or(format!("-{}%", short(100.0 - percent)), |u| format!("{}S", short(u.build_time))),
        Trait::Sight { add } => format!("+{}", short(add)),
        Trait::Splash { radius } => short(radius),
        Trait::Poison { share } => format!("+{}%", short(share * 100.0)),
        Trait::Slow { move_percent, .. } => format!("-{}%", short(move_percent)),
        Trait::Weaken { defense_percent, max_stacks, .. } => format!("-{}% X{max_stacks}", short(defense_percent)),
        Trait::Defense { add } => format!("+{}", short(add)),
        // Each defense it moves, behind its shield (`marked_text`).
        Trait::Shift { melee, ranged, special } => {
            let moved = [(melee, MARKS[0].0), (ranged, MARKS[1].0), (special, MARKS[2].0)].into_iter().filter(|(x, _)| *x != 0.0);
            moved.map(|(x, m)| format!("{m}{}{}", if x > 0.0 { "+" } else { "" }, short(x))).collect::<Vec<_>>().join(" ")
        }
        Trait::Speed { percent } => format!("+{}%", short(percent)),
        Trait::Regen { percent } => format!("{}%", short(percent)),
    })
}

/// In a trait's line, a defense's shield drawn inline, marked with the kind of attack it
/// answers as on the card's numbers: blows, shots, special attacks.
pub(crate) const MARKS: [(char, Art); 3] = [('\u{E000}', IN_SWORD), ('\u{E001}', IN_ARROW), ('\u{E002}', IN_STAR)];

/// A trait's line, with a shield where it has a mark (`MARKS`); with no framebuffer, only
/// measured. The shield is in the first colour, the mark on it in the second. Returns its width.
pub(crate) fn marked_text(mut fb: Option<&mut Framebuffer>, x: i32, y: i32, s: &str, c: Index, shield: [Index; 2]) -> i32 {
    let mut cx = x;
    let mut run = String::new();
    let flush = |fb: &mut Option<&mut Framebuffer>, run: &mut String, cx: &mut i32| {
        if !run.is_empty() {
            *cx += 1 + match fb {
                Some(fb) => text(fb, *cx, y, run, c),
                None => text_width(run),
            };
            run.clear();
        }
    };
    for ch in s.chars() {
        match MARKS.iter().find(|(m, _)| *m == ch) {
            Some((_, inner)) => {
                flush(&mut fb, &mut run, &mut cx);
                if let Some(fb) = fb.as_deref_mut() {
                    symbol(fb, cx, y - 1, SHIELD, [shield[0]; 3]);
                    symbol(fb, cx + 2, y, inner, [shield[1]; 3]);
                }
                cx += SHIELD[0].len() as i32 + 1;
            }
            None => run.push(ch),
        }
    }
    flush(&mut fb, &mut run, &mut cx);
    (cx - x - 1).max(0)
}

/// The colour of a palette's word over the name, on the ink of the name plate: its main
/// colour, or where that's too dark to read there (Lost's peat), its second, or the
/// parchment's shade. "Too dark" is under twice the ink's contrast (WCAG's ratio); Cursed's
/// chitin, the darkest before Lost, is 2.0. The same goes for its swatch's symbol on a dark
/// screen.
pub(crate) fn over_colour(p: &cards::Palette, frame: (Index, Index)) -> Index {
    let lum = |c: [u8; 3]| {
        let f = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    };
    let reads = |c: Option<[u8; 3]>| c.is_none_or(|c| (lum(c) + 0.05) / (lum(INK_RGB) + 0.05) >= 2.0);
    let (main, second) = (colors::skin_rgb(p.skin.as_deref()), colors::skin_rgb(p.skin2.as_deref()));
    if reads(main) {
        frame.0
    } else if second.is_some() && reads(second) {
        colors::skin_entries(p.skin2.as_deref()).0
    } else {
        PARCHMENT_SHADE
    }
}

/// What a card's face shows.
pub struct Face<'a> {
    /// The frame's colour, and its shade.
    pub frame: (Index, Index),
    /// The line inside the frame, and its shade: the rarity's metal.
    pub metal: (Index, Index),
    /// The small word over the name, and its colour.
    pub over: String,
    pub over_colour: Index,
    pub name: String,
    /// The line under the picture: a word (then, for a unit, its size), and gems.
    pub kind: String,
    pub gems: i32,
    /// The box: a symbol and a word or two a row.
    pub rows: Vec<(Art, [Index; 3], String)>,
    /// What those do, for the strip shown while the pointer is on the card.
    pub says: Vec<describe::Line>,
    pub cost: Cost,
    pub shows: Shows<'a>,
}

/// What's in a face's window and under its box.
pub enum Shows<'a> {
    Unit {
        unit: &'a Unit,
        /// The picture: a sprite, whether it's its flying form, and its skins.
        sprite: &'a str,
        flies: bool,
        skins: Skins,
        /// Whether it climbs cliffs.
        climbs: bool,
        /// A pip for each tile of it.
        size: u32,
    },
    Research {
        /// The symbol of each stat it raises, and by how much.
        raises: Vec<(Art, String)>,
        /// Seconds.
        time: f64,
        /// How many of the deck's units it helps, of how many.
        helps: (usize, usize),
    },
}

/// A card in hand: a unit's, with its unit, or a research's.
#[derive(Debug, Clone)]
pub enum Held {
    Unit(Card, Unit),
    Research(Study),
}

impl Held {
    /// None if the card's unit can't be made.
    pub fn new(card: Pick) -> Option<Held> {
        Some(match card {
            Pick::Unit(c) => {
                let unit = cards::cards().unit(&c).ok()?;
                Held::Unit(c, unit)
            }
            Pick::Research(s) => Held::Research(s),
        })
    }

    pub fn card(&self) -> Pick {
        match self {
            Held::Unit(c, _) => Pick::Unit(c.clone()),
            Held::Research(s) => Pick::Research(s.clone()),
        }
    }

    /// Its face, among a deck's cards.
    pub fn face(&self, deck: &Deck) -> Option<Face<'_>> {
        match self {
            Held::Unit(c, u) => {
                let mut f = face(c, u)?;
                f.says.extend(describe::change_lines(deck, &self.card(), u));
                Some(f)
            }
            Held::Research(s) => Some(research_face(s, deck)),
        }
    }
}

/// The frame's two colours of a research card: its adjective's, stone for a family's, and
/// the team's for everyone's.
fn study_frame(s: &Study) -> (Index, Index) {
    match s.kind().reach {
        Reach::Adjective => cards::cards().palette(&s.who).map_or(STONE, frame_colours),
        Reach::Family => STONE,
        Reach::Everyone => (TEAM_FRAME, TEAM_FRAME_SHADE),
    }
}
pub(crate) const STONE: (Index, Index) = (palette::TEXT_DIM, palette::PANEL_LIGHT);

/// The symbol of each stat a research card raises, its word, and by how much.
pub(crate) fn study_raises(s: &Study) -> Vec<(Art, &'static str, String)> {
    let g = s.kind().gives;
    [
        (SWORD, "DAMAGE", g.damage, "%"),
        (SHIELD, "ALL DEFENSES", g.defenses, ""),
        (BOOT, "SPEED", g.speed, "%"),
        (TARGET, "RANGE", g.range, "%"),
    ]
    .into_iter()
    .filter(|r| r.2 > 0.0)
    .map(|(art, word, n, unit)| (art, word, format!("+{}{unit}", short(n))))
    .collect()
}

/// A research card's face, among a deck's cards: the symbols of what it raises where a
/// unit's creature is, who it helps and what it raises in the box, and by how much, how long
/// it takes and how many of the deck's units it helps where a unit's numbers are. *Claude's
/// draft*, which Henry said to build (2026-12-21).
pub fn research_face(s: &Study, deck: &Deck) -> Face<'static> {
    let k = s.kind();
    let frame = study_frame(s);
    let palette = cards::cards().palette(&s.who).filter(|_| k.reach == Reach::Adjective);
    let who = match (k.reach, palette) {
        (Reach::Adjective, Some(p)) => (trait_symbol(&p.gives), [frame.1, INK, frame.0], format!("{} CARDS", s.who_word().to_uppercase())),
        (Reach::Everyone, _) => (UP, [INK; 3], "EVERY CARD".to_string()),
        _ => (PAW, [INK; 3], s.who.to_uppercase()),
    };
    let raises = study_raises(s);
    let mut rows = vec![who];
    rows.extend(raises.iter().map(|(art, word, _)| (*art, [INK; 3], word.to_string())));
    Face {
        frame,
        metal: rarity_colours(k.rarity),
        over: s.who_word().to_uppercase(),
        over_colour: palette.map_or(frame.0, |p| over_colour(p, frame)),
        name: k.name.to_uppercase(),
        kind: "RESEARCH".to_string(),
        gems: gems(k.rarity),
        rows,
        says: describe::research_lines(s, cards::setups().get(deck.setup)),
        cost: k.cost,
        shows: Shows::Research {
            raises: raises.into_iter().map(|(art, _, n)| (art, n)).collect(),
            time: k.time,
            helps: (deck.units().filter(|c| s.helps(c)).count(), deck.units().count()),
        },
    }
}

/// A card's face.
pub fn face<'a>(card: &Card, unit: &'a Unit) -> Option<Face<'a>> {
    let all = cards::cards();
    let (p, c) = (all.palette(&card.palette)?, all.creature(&card.creature)?);
    let frame = frame_colours(p);
    let mut rows: Vec<(Art, [Index; 3], String)> = Vec::new();
    if let Some(line) = trait_line(p, Some(unit)) {
        rows.push((trait_symbol(&p.gives), [frame.1, INK, frame.0], line));
    }
    // The creature's own abilities (one its palette gives is the trait's line).
    for a in unit.abilities.iter().take(all.tier(card.rarity).abilities) {
        rows.push((ability_symbol(a), ON_PARCHMENT, a.name().to_uppercase()));
    }
    Some(Face {
        frame,
        metal: rarity_colours(card.rarity),
        over: p.name.to_uppercase(),
        over_colour: over_colour(p, frame),
        name: c.name.to_uppercase(),
        kind: set_word(&c.sprite, c.flies),
        gems: gems(card.rarity),
        rows,
        says: describe::card_lines(card, unit),
        cost: unit.cost,
        shows: Shows::Unit {
            unit,
            sprite: &c.sprite,
            flies: c.flies,
            climbs: unit.movement.contains(&autorts_sim::data::Movement::Climb),
            skins: skins_of(p.skin.as_deref(), p.skin2.as_deref()),
            size: c.size,
        },
    })
}

/// How many gems a rarity shows.
pub fn gems(r: Rarity) -> i32 {
    match r {
        Rarity::Common => 1,
        Rarity::Uncommon => 2,
        Rarity::Rare => 3,
    }
}

/// A worker's face: framed in the team's colour, with how it gathers in its box.
pub fn worker_face(unit: &Unit) -> Face<'_> {
    use autorts_sim::data::{Deposit, Resource};
    let mut rows: Vec<(Art, [Index; 3], String)> = Vec::new();
    for a in &unit.abilities {
        if let Ability::Gather { resource: Resource::Matter, deposit, amount, .. } = a {
            let word = match (deposit, amount) {
                (Deposit::CarryBack, Some(n)) => format!("CARRIES {}", short(*n)),
                _ => "NO TRIPS".to_string(),
            };
            rows.push((CRYSTAL, [palette::MATTER_EDGE, INK, palette::MATTER], word));
        }
    }
    let flies = unit.movement.contains(&autorts_sim::data::Movement::Fly) && !unit.movement.contains(&autorts_sim::data::Movement::Walk);
    Face {
        frame: (TEAM_FRAME, TEAM_FRAME_SHADE),
        metal: (PARCHMENT, PARCHMENT_SHADE),
        over: "WORKER".to_string(),
        over_colour: TEAM_FRAME,
        name: unit.name.to_uppercase(),
        kind: set_word(&unit.sprite, flies),
        gems: 0,
        rows,
        says: describe::worker_lines(unit),
        cost: unit.cost,
        shows: Shows::Unit {
            unit,
            sprite: &unit.sprite,
            flies,
            climbs: unit.movement.contains(&autorts_sim::data::Movement::Climb),
            skins: [None; 2],
            size: 1,
        },
    }
}

impl Face<'_> {
    /// Adds its creature to what a screen shows, for its colours to be fitted to.
    pub fn show(&self, shown: &mut Shown) {
        if let Shows::Unit { sprite, skins, .. } = &self.shows {
            shown.form(sprite, *skins);
        }
    }
}

/// The picture's window on the card, inside its black line: width, height.
const PICTURE: (i32, i32) = (CARD_W - 18, 104);

/// How many times its size a picture is shown on the card: three times if that fits with
/// room around it, or else the most of twice and once that fits inside the window, whole
/// times only so its pixels stay square. Henry, 2026-12-20, of the big creatures shown from
/// the top down, cut off: "fix those sprites which don't fit inside the card picture". None
/// if it doesn't fit even once.
fn picture_scale(w: i32, h: i32) -> Option<i32> {
    let (aw, ah) = PICTURE;
    if w * 3 <= aw - 8 && h * 3 <= ah - 6 {
        return Some(3);
    }
    [2, 1].into_iter().find(|s| w * s <= aw - 2 && h * s <= ah - 2)
}

/// An oval of a colour around a point, `rx` by `ry` to its edge: solid inside and breaking up
/// toward it.
fn glow(fb: &mut Framebuffer, (mx, my): (i32, i32), (rx, ry): (i32, i32), c: Index) {
    for dy in -ry..=ry {
        for dx in -rx..=rx {
            let d = (dx * dx) as f64 / (rx * rx) as f64 + (dy * dy) as f64 / (ry * ry) as f64;
            let on = d < 0.45 || (d < 0.75 && (dx + dy) % 2 == 0) || (d < 1.0 && dx % 2 == 0 && dy % 2 == 0);
            if on {
                fb.set(mx + dx, my + dy, c);
            }
        }
    }
}

/// Symbols side by side around a point, `scale` times their size, each with its shadow.
pub(crate) fn big_symbols(fb: &mut Framebuffer, arts: &[Art], (cx, cy): (i32, i32), scale: i32, c: [Index; 3]) {
    let gap = 2 * scale;
    let w = arts.iter().map(|a| a[0].len() as i32 * scale + gap).sum::<i32>() - gap;
    let mut x = cx - w / 2;
    for art in arts {
        let y = cy - art.len() as i32 * scale / 2;
        for (by, cs) in [(scale / 2 + 1, [palette::BLACK; 3]), (0, c)] {
            for (r, row) in art.iter().enumerate() {
                for (k, ch) in row.bytes().enumerate() {
                    let i = match ch {
                        b'#' => cs[0],
                        b'+' => cs[1],
                        b'o' => cs[2],
                        _ => continue,
                    };
                    fb.fill_rect(x + by + k as i32 * scale, y + by + r as i32 * scale, scale, scale, i);
                }
            }
        }
        x += art[0].len() as i32 * scale + gap;
    }
}

/// Draws a face with its top-left corner at a point, in the screen's colours.
pub fn draw_face(fb: &mut Framebuffer, creatures: &Colours, x: i32, y: i32, f: &Face) {
    let (main, shade) = f.frame;
    let (gem, gem_shade) = f.metal;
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
    text(fb, px + 5, py + 4, &f.over, f.over_colour);
    text_scaled(fb, px + 5, py + 13, &f.name, palette::WHITE, 2);
    let price = |fb: &mut Framebuffer, row: i32, art: Art, cs: [Index; 3], n: u32| {
        let s = n.to_string();
        let tx = px + pw - 5 - text_width(&s);
        text(fb, tx, py + 5 + row * 12, &s, palette::WHITE);
        symbol(fb, tx - 12, py + 4 + row * 12, art, cs);
    };
    price(fb, 0, CRYSTAL, MATTER_COLOURS, f.cost.matter);
    if f.cost.energy > 0 {
        price(fb, 1, BOLT, ENERGY_COLOURS, f.cost.energy);
    }

    // The window: the creature in the palette's skins, or a research's symbols, on a glow of
    // the frame's colour.
    let (ax, ay, aw, ah) = (x + 9, y + 42, PICTURE.0, PICTURE.1);
    fb.fill_rect(ax, ay, aw, ah, INK);
    let (mx, my) = (ax + aw / 2, ay + ah / 2);
    glow(fb, (mx, my), (80, 46), shade);
    match &f.shows {
        Shows::Unit { sprite, flies, skins, .. } => {
            if let Some(pic) = portrait(sprite, *flies) {
                let (fw, fh) = (pic.w as i32, pic.h as i32);
                let (scale, cy) = match picture_scale(fw, fh) {
                    Some(s) => (s, my),
                    // Too big even at its own size (no creature yet): from the top down, as much as fits.
                    None => (1, ay + 1 + fh / 2),
                };
                blit(fb, pic, &creatures.form(sprite, *skins), (mx, cy), scale, (ax + 1, ay + 1, ax + aw - 1, ay + ah - 1));
            }
        }
        Shows::Research { raises, .. } => {
            let arts: Vec<Art> = raises.iter().map(|r| r.0).collect();
            big_symbols(fb, &arts, (mx, my), if arts.len() > 1 { 5 } else { 7 }, [PARCHMENT, PARCHMENT_SHADE, palette::WHITE]);
        }
    }
    fb.rect_outline(ax, ay, aw, ah, palette::BLACK);

    // The line under it: what it is, its size, wings if it flies or a ledge if it climbs,
    // and its rarity's gems.
    let (lx, ly, lw, lh) = (x + 9, y + 149, w - 18, 13);
    fb.fill_rect(lx, ly, lw, lh, INK);
    fb.rect_outline(lx, ly, lw, lh, shade);
    let mut tx = lx + 5 + text(fb, lx + 5, ly + 3, &f.kind, palette::TEXT_DIM) + 6;
    if let Shows::Unit { size, flies, climbs, .. } = f.shows {
        for _ in 0..size {
            fb.fill_rect(tx, ly + 4, 4, 5, palette::TEXT_DIM);
            tx += 6;
        }
        if flies {
            symbol(fb, tx + 3, ly + 2, WING, [palette::WHITE; 3]);
        } else if climbs {
            symbol(fb, tx + 3, ly + 2, CLIMB, [palette::WHITE; 3]);
        }
    }
    for k in 0..f.gems {
        symbol(fb, lx + lw - 12 - k * 9, ly + 4, GEM, [gem, gem_shade, palette::WHITE]);
    }

    // The box: the palette's trait and the creature's abilities, a symbol and a word each.
    let (bx, by, bw, bh) = (x + 9, y + 165, w - 18, 49);
    fb.fill_rect(bx, by, bw, bh, PARCHMENT);
    fb.rect_outline(bx, by, bw, bh, PARCHMENT_SHADE);
    if f.rows.is_empty() {
        // Nothing but the creature itself: its mark, faint.
        symbol(fb, bx + bw / 2 - 5, by + bh / 2 - 5, PAW, [PARCHMENT_SHADE; 3]);
    }
    let top = by + (bh - f.rows.len() as i32 * 15) / 2 + 2;
    for (k, (art, cs, word)) in f.rows.iter().enumerate() {
        let ry = top + k as i32 * 15;
        symbol(fb, bx + 7, ry, art, *cs);
        marked_text(Some(fb), bx + 24, ry + 2, word, INK, [INK, PARCHMENT]);
    }

    let (sx, sy, sw, sh) = (x + 9, y + 217, w - 18, 48);
    fb.fill_rect(sx, sy, sw, sh, INK);
    fb.rect_outline(sx, sy, sw, sh, shade);
    let unit = match &f.shows {
        Shows::Unit { unit, .. } => unit,
        Shows::Research { raises, time, helps } => {
            // Big: by how much. Small: how long it takes, and how many of the deck's units
            // it helps.
            let mut tx = sx + 6;
            for (art, n) in raises {
                symbol(fb, tx, sy + 7, art, [palette::WHITE, palette::TEXT_DIM, PARCHMENT]);
                tx += 13 + text_scaled(fb, tx + 13, sy + 5, n, palette::WHITE, 2) + 8;
            }
            symbol(fb, sx + 6, sy + 28, STOPWATCH, [palette::TEXT_DIM, palette::WHITE, INK]);
            text(fb, sx + 21, sy + 31, &format!("{}S", short(*time)), palette::WHITE);
            let s = format!("{}/{}", helps.0, helps.1);
            let rx = sx + sw - 6 - text_width(&s);
            text(fb, rx, sy + 31, &s, palette::WHITE);
            symbol(fb, rx - 13, sy + 29, CARDS, [palette::TEXT_DIM; 3]);
            return;
        }
    };
    // The numbers. Big: damage a second, behind its kind of attack, and health.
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
    symbol(fb, hx - 13, sy + 7, HEART, HEART_COLOURS);
    // Small: range, speed and supply, then the three defenses.
    let cell = (sw - 8) / 3;
    let small = |fb: &mut Framebuffer, col: i32, row: i32, art: Art, cs: [Index; 3], s: &str| {
        let (cx, cy) = (sx + 6 + col * cell, sy + 23 + row * 12);
        symbol(fb, cx, cy, art, cs);
        text(fb, cx + 13, cy + 1, s, palette::WHITE);
    };
    if let Some(a) = a {
        small(fb, 0, 0, TARGET, DIM, &short(a.range));
    }
    small(fb, 1, 0, BOOT, DIM, &short(unit.speed));
    small(fb, 2, 0, HELM, DIM, &short(unit.supply));
    for (col, (inner, d)) in [(IN_SWORD, unit.defenses.melee), (IN_ARROW, unit.defenses.ranged), (IN_STAR, unit.defenses.special)].into_iter().enumerate() {
        let col = col as i32;
        let (cx, cy) = (sx + 6 + col * cell, sy + 23 + 12);
        shield(fb, cx, cy, inner, d > 0.0);
        text(fb, cx + 13, cy + 1, &short(d), palette::WHITE);
    }
}

/// A defense's shield, marked with the kind of attack it answers; dim if there's none of it.
pub(crate) fn shield(fb: &mut Framebuffer, x: i32, y: i32, inner: Art, lit: bool) {
    symbol(fb, x, y, SHIELD, [if lit { palette::TEXT_DIM } else { palette::PANEL_LIGHT }; 3]);
    symbol(fb, x + 2, y + 1, inner, [INK; 3]);
}

// ---- A card small: a place in the deck ----

pub const MINI_W: i32 = 68;
pub const MINI_H: i32 = 100;

/// A face small: its frame, its picture, its gems and its price.
pub fn draw_mini(fb: &mut Framebuffer, creatures: &Colours, x: i32, y: i32, f: &Face) {
    let (main, shade) = f.frame;
    let (w, h) = (MINI_W, MINI_H);
    slab(fb, x, y, w, h, 3, palette::BLACK);
    slab(fb, x + 1, y + 1, w - 2, h - 2, 2, shade);
    slab(fb, x + 1, y + 1, w - 3, h - 3, 2, main);
    fb.rect_outline(x + 3, y + 3, w - 6, h - 6, f.metal.0);
    let (ax, ay, aw, ah) = (x + 5, y + 5, w - 10, h - 26);
    fb.fill_rect(ax, ay, aw, ah, INK);
    let (mx, my) = (ax + aw / 2, ay + ah / 2);
    match &f.shows {
        Shows::Unit { sprite, flies, skins, .. } => {
            if let Some(pic) = portrait(sprite, *flies) {
                // (One taller than the window, from its top down.)
                let cy = if pic.h as i32 > ah - 2 { ay + 1 + pic.h as i32 / 2 } else { my };
                blit(fb, pic, &creatures.form(sprite, *skins), (mx, cy), 1, (ax, ay, ax + aw, ay + ah));
            }
        }
        Shows::Research { raises, .. } => {
            glow(fb, (mx, my), (26, 33), shade);
            let arts: Vec<Art> = raises.iter().map(|r| r.0).collect();
            big_symbols(fb, &arts, (mx, my), if arts.len() > 1 { 2 } else { 4 }, [PARCHMENT, PARCHMENT_SHADE, palette::WHITE]);
        }
    }
    let (lx, ly) = (x + 5, y + h - 20);
    fb.fill_rect(lx, ly, w - 10, 15, INK);
    for k in 0..f.gems {
        symbol(fb, lx + 2 + k * 8, ly + 5, GEM, [f.metal.0, f.metal.1, palette::WHITE]);
    }
    let s = f.cost.matter.to_string();
    text(fb, lx + w - 12 - text_width(&s), ly + 4, &s, palette::WHITE);
}

/// An empty place in the deck, for a card of a rarity still to pick (no gems: the worker's),
/// with a mark over the gems if it's for research (`UP`) or for what another card turns into
/// (`TURN`). `next` marks the one being picked now.
pub fn draw_slot(fb: &mut Framebuffer, x: i32, y: i32, rarity: Option<Rarity>, mark: Option<Art>, next: bool) {
    let (w, h) = (MINI_W, MINI_H);
    slab(fb, x, y, w, h, 3, palette::PANEL_DARK);
    let edge = if next { palette::WHITE } else { palette::PANEL_LIGHT };
    fb.rect_outline(x + 3, y + 3, w - 6, h - 6, edge);
    let (n, cs) = match rarity {
        Some(r) => (gems(r), rarity_colours(r)),
        None => (0, (palette::TEXT_DIM, palette::TEXT_DIM)),
    };
    let left = x + (w - (n * 8 - 1)) / 2;
    for k in 0..n {
        let c = if next { [cs.0, cs.1, palette::WHITE] } else { [cs.1; 3] };
        symbol(fb, left + k * 8, y + h / 2 - 3, GEM, c);
    }
    if let Some(art) = mark {
        symbol(fb, x + (w - art[0].len() as i32) / 2, y + h / 2 - 24, art, [if next { cs.0 } else { cs.1 }; 3]);
    }
    if rarity.is_none() {
        symbol(fb, x + w / 2 - 4, y + h / 2 - 4, CRYSTAL, [if next { palette::MATTER } else { palette::TEXT_DIM }; 3]);
    }
}

// ---- What the symbols mean, for the screen that explains a card ----

pub(crate) const MATTER_COLOURS: [Index; 3] = [palette::MATTER, palette::MATTER_EDGE, palette::WHITE];
pub(crate) const ENERGY_COLOURS: [Index; 3] = [palette::ENERGY, palette::ENERGY_EDGE, palette::WHITE];
pub(crate) const HEART_COLOURS: [Index; 3] = [palette::HP_LOW, palette::HP_LOW, palette::WHITE];
/// An ability's symbol on the card's parchment.
pub(crate) const ON_PARCHMENT: [Index; 3] = [INK, PARCHMENT_SHADE, PARCHMENT];
pub(crate) const DIM: [Index; 3] = [palette::TEXT_DIM, palette::PANEL_LIGHT, palette::WHITE];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every creature that learns to climb has jumps drawn to climb with.
    #[test]
    fn every_climber_has_jumps() {
        let set = SpriteSet::shared();
        for c in cards::cards().creatures.iter().filter(|c| c.climbs_from.is_some()) {
            let u = set.units.iter().find(|u| u.name == c.sprite).unwrap_or_else(|| panic!("{}", c.sprite));
            assert!(u.jump.iter().all(|j| !j.is_empty()), "{} has no jumps", c.sprite);
        }
    }

    /// Every creature's picture fits inside the card's window, whole.
    #[test]
    fn every_creature_fits_inside_the_picture() {
        for c in &cards::cards().creatures {
            let f = portrait(&c.sprite, c.flies).unwrap_or_else(|| panic!("{}: no picture", c.sprite));
            let s = picture_scale(f.w as i32, f.h as i32);
            assert!(s.is_some(), "{}: {}x{} doesn't fit", c.sprite, f.w, f.h);
        }
        // Twice the size of the stag beetle (59x54) is 108 high, over the window's 102.
        assert_eq!(picture_scale(59, 54), Some(1));
        assert_eq!(picture_scale(43, 41), Some(2));
        assert_eq!(picture_scale(24, 22), Some(3));
    }
}
