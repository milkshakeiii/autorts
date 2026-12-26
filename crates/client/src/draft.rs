//! The draft: a deck picked card by card, then a battle.
//!
//! Henry, 2026-12-19: "Let's start this with a test mode where it just presents with a series
//! of choices at the same rarity (choose a rare, choose 2 uncommons, 3 commons, repeat twice,
//! battle)." And: "Display once at the beginning an explanation screen explaining the anatomy
//! of a card." "You still pick your team color". "For now, let's keep the worker a separate
//! choice from everything else ... Just present three worker options".
//!
//! So: the screen that explains a card (the first time, and behind `?` after), the setup
//! (what the cards are trained at: `cards::setups`), the worker out of three, twelve picks
//! out of three each (units, and on a setup with places for it, research), and the deck laid
//! out with BATTLE under it. The battle is an
//! ordinary match against the newest bot with a deck drafted by chance, and comes back here.
//!
//! Between the last pick and the deck is what it looks like. Henry, 2026-12-25: "There should
//! perhaps just be a customization screen after the draft is done where you choose your
//! buildings and team color." So: the sets of buildings as pictures, the deck's own buildings
//! standing on a map as they will in the battle, and the team colours. A set clicked is the
//! whole base's; with one of the buildings clicked first, only that building's.
//!
//! What the card under the pointer does is said on a strip by it (`describe`).
//!
//! *Claude's draft*: the layout of every screen here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use autorts_bot::matches::Setup;
use autorts_sim::art::BUILDING_SETS;
use autorts_sim::cards::{self, Card, DRAFT, Deck, Group, Look, OFFERED, Rarity, SocketSetup};
use autorts_sim::data::{Building, Faction, Unit};
use autorts_sim::game::MAPS;
use autorts_sim::map::TILE_PX;
use autorts_sim::rng::Rng;

use crate::card::{self, Art, CARD_H, CARD_W, Face, Held, MINI_H, MINI_W};
use crate::colors;
use crate::describe;
use crate::font::{text, text_scaled, text_width};
use crate::map_art::{MapArt, Theme};
use crate::palette::{self, Index, Palette};
use crate::play::{NEWEST_BOT, Play, Result_};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::screens::{button, clock_seed, inside};
use crate::unit_art::{Colours, Shown, buildings};

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;

type Rect = (i32, i32, i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The screen that explains a card.
    Anatomy,
    Setup,
    Worker,
    Pick,
    /// What the deck looks like: its buildings and team colour.
    Look,
    /// The deck, whole: ready for a battle.
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftAction {
    /// Go on: from the screen that explains a card, or into the battle.
    Next,
    Setup(usize),
    Worker(usize),
    Pick(usize),
    /// A set of buildings, by its place in `BUILDING_SETS`, for the building chosen or, with
    /// none, for all of them.
    Set(usize),
    /// One of the deck's buildings, by its place in the team's, to choose a set for by itself;
    /// again, for none.
    Building(usize),
    Team(usize),
    /// What the deck looks like, again.
    Look,
    /// The screen that explains a card, again.
    Explain,
    /// A new draft.
    Again,
    Menu,
}

pub struct Draft {
    /// Where replays go. The mark that the explaining screen has been shown is kept beside it.
    pub dir: PathBuf,
    pub stage: Stage,
    /// Where the explaining screen goes on to.
    after: Stage,
    rng: Rng,
    /// By its place in `cards::setups`.
    setup: Option<usize>,
    workers: Vec<Unit>,
    worker: Option<usize>,
    /// The cards picked so far.
    picked: Vec<Held>,
    /// The cards to pick from now.
    offers: Vec<Held>,
    /// The team colour, by its place in `colors::TEAM`.
    pub team: usize,
    look: Look,
    /// The building a set is being chosen for by itself, by its place in the team's.
    alone: Option<usize>,
    /// The deck's team as it looks now, while that's being chosen.
    dressed: Option<Faction>,
    pointer: Option<(i32, i32)>,
    pub back: bool,
    /// Set when the battle is asked for.
    pub go: bool,
    /// How the last battle ended.
    pub result: Option<Result_>,
    /// Why a battle wouldn't start.
    pub note: Option<String>,
    /// Nothing is saved: for screenshots and tests.
    trial: bool,
}

/// Where the cards keep what they remember, beside the replays.
pub fn cards_dir(replays: &Path) -> PathBuf {
    replays.parent().map_or_else(|| PathBuf::from("cards"), |p| p.join("cards"))
}

// ---- Where things are ----

/// One of three cards side by side.
fn of_three(i: usize) -> Rect {
    const GAP: i32 = 40;
    let left = (W - 3 * CARD_W - 2 * GAP) / 2;
    (left + i as i32 * (CARD_W + GAP), 42, CARD_W, CARD_H)
}

/// How far apart the deck's cards are when it's laid out whole, each over the one before.
const SPREAD: i32 = 62;
const SPREAD_Y: i32 = 56;

fn spread_x(i: usize) -> i32 {
    let n = 1 + DRAFT.len() as i32;
    (W - (n - 1) * SPREAD - CARD_W) / 2 + i as i32 * SPREAD
}

// ---- What the deck looks like ----

/// The map its buildings stand on, and the tile at the top left of what's seen of it: flat
/// ground all over.
const LAND_MAP: (&str, Theme, (i32, i32)) = ("mesa", Theme::Prehistoric, (86, 43));
const LAND: Rect = (24, 199, W - 48, 302);

/// The team colours, under it.
fn swatch(i: usize) -> Rect {
    (LAND.0 + i as i32 * 44, 507, 36, 28)
}

/// The sets to choose from, over it: how high each one's picture stands.
fn of_sets(i: usize) -> Rect {
    const GAP: i32 = 8;
    let w = (LAND.2 - (BUILDING_SETS.len() as i32 - 1) * GAP) / BUILDING_SETS.len() as i32;
    (LAND.0 + i as i32 * (w + GAP), 34, w, 160)
}

/// How far over a set's foot its picture stands, clear of its name.
const SET_FOOT: i32 = 15;

/// A building of the deck where it stands: its place in the team's, its footprint, and the
/// room around it that it's clicked in.
struct Standing {
    at: usize,
    foot: Rect,
    room: Rect,
}

/// The room under a building for its name.
const NAME_FOOT: i32 = 15;

/// Where a building's name is, under it.
fn name_plate(name: &str, (x, y, w, h): Rect) -> Rect {
    let tw = text_width(name);
    (x + (w - tw) / 2 - 3, y + h + 3, tw + 6, 11)
}

/// The deck's buildings on the land: in a row, or where that's too wide, the hall and the
/// depot behind the setup's.
fn standing(f: &Faction) -> Vec<Standing> {
    let size = |i: usize| (f.buildings[i].size[0] as i32 * TILE_PX, f.buildings[i].size[1] as i32 * TILE_PX);
    let wide = |row: &[usize]| row.iter().map(|&i| size(i).0).sum::<i32>();
    let all: Vec<usize> = (0..f.buildings.len()).collect();
    let least = 14;
    let fits = |row: &[usize]| wide(row) + (row.len() as i32 + 1) * least <= LAND.2;
    let back = all.iter().take_while(|&&i| f.buildings[i].start_count > 0 || f.buildings[i].supply_provided > 0.0).count();
    let rows: Vec<&[usize]> = if fits(&all) { vec![&all] } else { vec![&all[..back], &all[back..]] };
    // (With two rows the tallest hall is just inside the land, and its name over the tallest
    // building in front.)
    let end = LAND.1 + LAND.3;
    let split = LAND.1 + 127 + NAME_FOOT;
    let bands = if rows.len() == 1 { vec![(LAND.1, end, end - 76)] } else { vec![(LAND.1, split, split - NAME_FOOT), (split, end, end - NAME_FOOT)] };
    let mut out = Vec::new();
    for (row, (top, foot, base)) in rows.iter().zip(bands) {
        let gap = ((LAND.2 - wide(row)) / (row.len() as i32 + 1)).clamp(0, 48);
        let mut x = LAND.0 + (LAND.2 - wide(row) - (row.len() as i32 - 1) * gap) / 2;
        for &i in *row {
            let (w, h) = size(i);
            out.push(Standing { at: i, foot: (x, base - h, w, h), room: (x - gap / 2, top, w + gap, foot - top) });
            x += w + gap;
        }
    }
    out
}

/// The deck's places along the bottom (Henry chose this of three looks, 2026-12-20: "The
/// board actually seems to work better, we'll need to watch how it generalizes to other
/// shapes"): a building's height with its name and price on one line and on two, and the room
/// between places under one building and between buildings.
const BUILDING_H: i32 = 18;
const BUILDING_H2: i32 = 28;
const BOARD_GAP: i32 = 2;
const BOARD_SPLIT: i32 = 14;

/// What a building on the board does for the places under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Does {
    Trains,
    Researches,
    /// Another building trains them, once this one's up.
    Opens,
}

impl Does {
    fn of(g: &Group) -> Does {
        match (g.research, &g.needs) {
            (true, _) => Does::Researches,
            (_, None) => Does::Trains,
            _ => Does::Opens,
        }
    }

    /// Whether another building trains what this one opens (and not another card, turning
    /// into it).
    fn gates(g: &Group) -> bool {
        Does::of(g) == Does::Opens && g.from.is_empty()
    }

    /// Its colour, as on the army-building screen: brown trains, slate researches, grey opens.
    fn colour(self) -> Index {
        match self {
            Does::Trains => palette::ED_BUILDING,
            Does::Researches => palette::ED_RESEARCH,
            Does::Opens => palette::PANEL_LIGHT,
        }
    }
}

/// A building over the places of the cards it trains, researches or opens.
struct Bar {
    b: &'static Building,
    at: Rect,
    /// The places it trains or researches.
    places: Vec<usize>,
    /// The ones it only opens.
    opens: Vec<usize>,
    does: Does,
}

impl Bar {
    fn over(&self, place: usize) -> bool {
        self.places.contains(&place) || self.opens.contains(&place)
    }
}

/// Where the deck's places are (the worker's first), and the buildings over them, a building
/// that trains before the ones that open what it trains.
struct Layout {
    bars: Vec<Bar>,
    places: Vec<Rect>,
    /// The places whose cards turn into others, and those, each with how far under the row
    /// its wire goes.
    turns: Vec<(usize, usize, i32)>,
}

/// The Hall: the building a match starts with that trains the worker.
fn hall(setup: &'static SocketSetup) -> &'static Building {
    setup.base.buildings.iter().find(|b| b.start_count > 0 && !b.trains.is_empty()).expect("a setup has a hall")
}

/// The board of a setup: every place in a row, the worker's and then each group's, under the
/// buildings that train them. Where the Hall trains the cards, it's over the whole row, and
/// the buildings that open them are between. A card that turns into another is at the end of
/// its group and the other at the start of the next, the nearest to the nearest, so the wires
/// between them go under the row one inside the other.
fn board_layout(setup: &'static SocketSetup) -> Layout {
    let hall = hall(setup);
    // (A building, the places it opens for what others turn into, the rest of its places, and
    // what it does.)
    let mut groups: Vec<(&'static Building, Vec<usize>, Vec<usize>, Does)> = vec![(hall, Vec::new(), vec![0], Does::Trains)];
    for g in &setup.groups {
        let Some(b) = setup.building(g.opened_by()) else { continue };
        let does = Does::of(g);
        let (mut forms, mut rest) = (Vec::new(), Vec::new());
        if g.from.is_empty() {
            // (Those that turn into others last.)
            rest = g.picks.iter().map(|k| k + 1).collect();
            rest.sort_by_key(|p| setup.changes_into(p - 1).is_some());
        } else {
            forms = g.picks.iter().rev().map(|k| k + 1).collect();
        }
        match groups.iter_mut().find(|o| o.0.id == b.id && (!forms.is_empty() || !o.1.is_empty())) {
            Some(o) => {
                o.1.extend(forms);
                o.2.extend(rest);
                if o.3 == Does::Opens {
                    o.3 = does;
                }
            }
            None => groups.push((b, forms, rest, does)),
        }
    }
    let gated = setup.groups.iter().any(Does::gates);
    let turning = setup.groups.iter().any(|g| !g.from.is_empty());
    // (A building for research is wired to what it needs over the tops of those between.)
    let over = groups.iter().any(|g| g.3 == Does::Researches);
    let span = |n: usize| n as i32 * MINI_W + (n as i32 - 1) * BOARD_GAP;
    let spans: i32 = groups.iter().map(|(_, f, p, _)| span(f.len() + p.len())).sum();
    let gaps = groups.len() as i32 - 1;
    let split = BOARD_SPLIT.min((W - 16 - spans) / gaps);
    let two_lines = groups.iter().any(|(b, f, p, _)| line_w(b) > span(f.len() + p.len()));
    // From the foot of the screen up: the places, the buildings, and the Hall over them if
    // it trains them all.
    let (foot, wire, h) = if gated { (4, 10, BUILDING_H - 2) } else if turning { (TURN_FOOT, 10, if two_lines { BUILDING_H2 } else { BUILDING_H }) } else { (if over { 4 } else { 10 }, if over { 10 } else { 14 }, if two_lines { BUILDING_H2 } else { BUILDING_H }) };
    let py = H - MINI_H - foot;
    let by = py - wire - h;
    let mut x = (W - spans - gaps * split) / 2;
    let left = x;
    let mut places = vec![(0, 0, 0, 0); DRAFT.len() + 1];
    let mut bars = Vec::new();
    for (b, forms, rest, does) in groups {
        let w = span(forms.len() + rest.len());
        for (k, &p) in forms.iter().chain(&rest).enumerate() {
            places[p] = (x + k as i32 * (MINI_W + BOARD_GAP), py, MINI_W, MINI_H);
        }
        if !gated {
            bars.push(Bar { b, at: (x, by, w, h), places: rest, opens: forms, does });
        } else if does == Does::Opens {
            // (The Hall's wires to them pass behind it.)
            bars.push(Bar { b, at: (x, by, w, h), places: Vec::new(), opens: rest, does });
        }
        x += w + split;
    }
    if gated {
        bars.insert(0, Bar { b: hall, at: (left, by - 7 - h, x - split - left, h), places: (0..places.len()).collect(), opens: Vec::new(), does: Does::Trains });
    }
    let pairs: Vec<(usize, usize)> = (0..DRAFT.len()).filter_map(|k| setup.changes_from(k).map(|from| (from + 1, k + 1))).collect();
    let inside = |a: &(usize, usize), b: &(usize, usize)| places[a.0].0 > places[b.0].0 && places[a.1].0 < places[b.1].0;
    let turns = pairs.iter().map(|p| (p.0, p.1, 5 + 3 * pairs.iter().filter(|o| inside(o, p)).count() as i32)).collect();
    Layout { bars, places, turns }
}

/// The room under the row for the wires from cards to what they turn into.
const TURN_FOOT: i32 = 10;

/// The mark on a pick's empty place.
fn slot_mark(setup: &SocketSetup, pick: usize) -> Option<Art> {
    if setup.is_research(pick) {
        Some(card::UP)
    } else {
        setup.changes_from(pick).map(|_| card::TURN)
    }
}

/// The parts of a building's price that aren't nothing, each with its symbol.
fn price(b: &Building) -> Vec<(u32, Art, [Index; 3])> {
    [(b.cost.matter, card::CRYSTAL, card::MATTER_COLOURS), (b.cost.energy, card::BOLT, card::ENERGY_COLOURS)].into_iter().filter(|p| p.0 > 0).collect()
}

/// How wide a price is, each number after its symbol.
fn price_w(b: &Building) -> i32 {
    price(b).iter().map(|(n, _, _)| 11 + text_width(&n.to_string()) + 4).sum::<i32>() - 4
}

/// The least room a building's name and price take on one line.
fn line_w(b: &Building) -> i32 {
    4 + text_width(&b.name) + if price(b).is_empty() { 0 } else { 8 + price_w(b) } + 4
}

/// The card the screen that explains a card shows.
fn explained() -> Option<(Card, Unit)> {
    let card = Card::new("treefrog_air", "venomous", Rarity::Rare);
    cards::cards().unit(&card).ok().map(|u| (card, u))
}

/// A building, as the army-building screen's are: its name, and its price at the right, or
/// under the name in a tall one; edged in white where the card being picked goes. A name too
/// long for it is cut to its last word (the board's west and east are where they say).
fn draw_building(fb: &mut Framebuffer, b: &Building, (x, y, w, h): Rect, does: Does, lit: bool) {
    fb.fill_rect(x, y, w, h, does.colour());
    if lit {
        fb.rect_outline(x - 1, y - 1, w + 2, h + 2, palette::WHITE);
    }
    let tall = h >= BUILDING_H2;
    let mut name = b.name.to_uppercase();
    if text_width(&name) > w - 8 {
        name = name.split_whitespace().last().unwrap_or("").to_string();
    }
    let ty = if tall && !price(b).is_empty() { y + 4 } else { y + (h - 7) / 2 };
    text(fb, x + 4, ty, &name, palette::WHITE);
    let (mut px, py) = if tall { (x + 4, y + h - 11) } else { (x + w - 4 - price_w(b), ty) };
    for (n, art, cs) in price(b) {
        card::symbol(fb, px, py - 1, art, cs);
        px += 11;
        px += text(fb, px, py, &n.to_string(), palette::WHITE) + 4;
    }
}

// ---- The setups to choose from ----

/// One setup as a tree, the Hall at its top: how big the whole is, a place in it, the room
/// between places, a building's height, and the room between a building and its places and
/// between one row and the next.
const TREE_W: i32 = 184;
const TREE_H: i32 = 404;
const TREE_PLACE: (i32, i32) = (26, 40);
const TREE_GAP: i32 = 2;
const TREE_WIRE: i32 = 12;
const TREE_ROW: i32 = 20;

fn of_setups(i: usize) -> Rect {
    const GAP: i32 = 6;
    let n = cards::setups().len() as i32;
    ((W - n * TREE_W - (n - 1) * GAP) / 2 + i as i32 * (TREE_W + GAP), 50, TREE_W, TREE_H)
}

/// How many buildings have to go up before a setup's building stands, itself counted.
fn steps(setup: &SocketSetup, b: &Building) -> i32 {
    if b.start_count > 0 {
        return 0;
    }
    1 + b.requires.iter().filter_map(|r| setup.building(r)).map(|r| steps(setup, r)).max().unwrap_or(0)
}

/// A setup's tree: each group's building over its places, a row for each step down from the
/// Hall, side by side where there are two at a step, and one alone at its step under the one
/// it needs. What a card turns into is under that card, and the building that opens it beside
/// it, or under it if it does nothing else.
struct Tree {
    hall: Rect,
    groups: Vec<(&'static Group, &'static Building, Rect, Vec<Rect>)>,
}

fn tree_layout(setup: &'static SocketSetup, (x, y, w, _): Rect) -> Tree {
    let gated = setup.groups.iter().any(Does::gates);
    // (Where the Hall trains the cards, its wire has the left of the tree to itself.)
    let trunk = if gated { 8 } else { 0 };
    let inner = w - 8 - trunk;
    let hall_w = if gated { w - 8 } else { 100 };
    let hall = (x + (w - hall_w) / 2, y + 42, hall_w, BUILDING_H);
    let row_h = BUILDING_H2 + TREE_WIRE + TREE_PLACE.1 + TREE_ROW;
    let depth = |g: &Group| setup.building(g.opened_by()).map_or(0, |b| steps(setup, b));
    let mut groups: Vec<(&'static Group, &'static Building, Rect, Vec<Rect>)> = Vec::new();
    for g in setup.groups.iter().filter(|g| g.from.is_empty()) {
        let Some(b) = setup.building(g.opened_by()) else { continue };
        let beside: Vec<&Group> = setup.groups.iter().filter(|o| o.from.is_empty() && depth(o) == depth(g)).collect();
        let (n, k) = (beside.len() as i32, beside.iter().position(|o| *o == g).unwrap_or(0) as i32);
        let cell = inner / n;
        let above = groups.iter().find(|(_, o, _, _)| n == 1 && b.requires.contains(&o.id)).map(|(_, _, at, _)| at.0 + at.2 / 2);
        let mid = above.unwrap_or(x + 4 + trunk + k * cell + cell / 2);
        let by = hall.1 + hall.3 + TREE_ROW + (depth(g) - 1) * row_h;
        // (Cards that all turn into others are apart, for the wire that goes down between
        // them to what's needed for that.)
        let gap = if g.picks.iter().all(|&p| setup.changes_into(p).is_some()) { 12 } else { TREE_GAP };
        let span = g.picks.len() as i32 * (TREE_PLACE.0 + gap) - gap;
        let bw = (span + 4).max(text_width(&b.name) + 8).max(price_w(b) + 8);
        // (Cards that turn into others are at the two ends, with room under them.)
        let turning: Vec<usize> = g.picks.iter().copied().filter(|&p| setup.changes_into(p).is_some()).collect();
        let (first, last) = turning.split_at(turning.len().div_ceil(2));
        let order: Vec<usize> = first.iter().copied().chain(g.picks.iter().copied().filter(|p| !turning.contains(p))).chain(last.iter().copied()).collect();
        let at = |i: usize| (mid - span / 2 + i as i32 * (TREE_PLACE.0 + gap), by + BUILDING_H2 + TREE_WIRE, TREE_PLACE.0, TREE_PLACE.1);
        let places = g.picks.iter().map(|p| at(order.iter().position(|o| o == p).unwrap_or(0))).collect();
        groups.push((g, b, (mid - bw / 2, by, bw, BUILDING_H2), places));
    }
    for g in setup.groups.iter().filter(|g| !g.from.is_empty()) {
        let Some(b) = setup.building(g.opened_by()) else { continue };
        let place = |pick: usize| groups.iter().find_map(|(o, _, _, ps)| o.picks.iter().position(|&p| p == pick).map(|i| ps[i]));
        let places: Vec<Rect> = g.from.iter().filter_map(|&f| place(f)).map(|(x, y, w, h)| (x, y + h + TREE_WIRE, w, h)).collect();
        let beside = groups.iter().find(|(_, o, _, _)| o.id == b.id).map(|(_, _, at, _)| *at);
        let (left, right) = (places.iter().map(|p| p.0).min().unwrap_or(x), places.iter().map(|p| p.0 + p.2).max().unwrap_or(x));
        let bw = (right - left + 4).max(text_width(&b.name) + 8).max(price_w(b) + 8);
        let under = places.first().map_or(y, |p| p.1 + p.3 + TREE_WIRE);
        groups.push((g, b, beside.unwrap_or(((left + right - bw) / 2, under, bw, BUILDING_H2)), places));
    }
    Tree { hall, groups }
}

/// A setup to choose: its name, and its tree. Green, trains; white, turns into; grey, needed
/// first. Where the Hall trains the cards, its wire runs down the side and through each
/// building that opens some.
fn draw_setup(fb: &mut Framebuffer, setup: &'static SocketSetup, r: Rect) {
    let name = setup.name.to_uppercase();
    text_scaled(fb, r.0 + (r.2 - 2 * text_width(&name)) / 2, r.1 + 14, &name, palette::WHITE, 2);
    let t = tree_layout(setup, r);
    let (green, grey) = (palette::BAR_WORK, palette::TEXT_DIM);
    let foot = t.hall.1 + t.hall.3;
    let mid = |r: &Rect| r.0 + r.2 / 2;
    let trunk = t.hall.0 + 3;
    let white = palette::WHITE;
    let place = |pick: usize| t.groups.iter().find_map(|(o, _, _, ps)| o.picks.iter().position(|&p| p == pick).map(|i| ps[i]));
    let firsts: Vec<&Rect> = t.groups.iter().filter(|(g, b, _, _)| g.needs.is_none() && b.requires.is_empty()).map(|(_, _, at, _)| at).collect();
    if let (Some(a), Some(b)) = (firsts.first(), firsts.last()) {
        let across = foot + TREE_ROW / 2 - 2;
        fb.fill_rect(mid(&t.hall), foot, 1, across - foot + 1, grey);
        fb.fill_rect(mid(a), across, mid(b) - mid(a) + 1, 1, grey);
        for at in &firsts {
            fb.fill_rect(mid(at), across, 1, at.1 - across, grey);
            arrow_down(fb, mid(at), at.1, grey);
        }
    }
    for (g, b, at, places) in &t.groups {
        // Whether another group has the same building, and draws it.
        let shared = !g.from.is_empty() && t.groups.iter().any(|(o, ob, _, _)| o.from.is_empty() && ob.id == b.id);
        if Does::gates(g) {
            let y = at.1 + at.3 / 2;
            fb.fill_rect(trunk, foot, 1, y - foot + 1, green);
            fb.fill_rect(trunk, y, at.0 - trunk, 1, green);
            arrow_right(fb, at.0, y, green);
        }
        for need in b.requires.iter().filter(|_| !shared) {
            if let Some((_, _, o, ps)) = t.groups.iter().find(|(og, o, _, _)| og.from.is_empty() && &o.id == need) {
                let from = ps.first().map_or(o.1 + o.3, |p| p.1 + p.3);
                fb.fill_rect(mid(at), from, 1, at.1 - from, grey);
                arrow_down(fb, mid(at), at.1, grey);
            }
        }
        for (p, &pick) in places.iter().zip(&g.picks) {
            if g.from.is_empty() {
                fb.fill_rect(mid(p), at.1 + at.3, 1, p.1 - at.1 - at.3, green);
                arrow_down(fb, mid(p), p.1, green);
            } else {
                // From the card that turns into it, and from the building that opens it: at
                // its side, or under it.
                if let Some(from) = setup.changes_from(pick).and_then(place) {
                    fb.fill_rect(mid(p), from.1 + from.3, 1, p.1 - from.1 - from.3, white);
                    arrow_down(fb, mid(p), p.1, white);
                }
                let y = at.1 + at.3 / 2;
                if at.1 > p.1 + p.3 {
                    fb.fill_rect(mid(p), p.1 + p.3, 1, at.1 - p.1 - p.3, grey);
                    arrow_up(fb, mid(p), p.1 + p.3 - 1, grey);
                } else if p.0 < at.0 {
                    fb.fill_rect(p.0 + p.2, y, at.0 - p.0 - p.2, 1, grey);
                } else {
                    fb.fill_rect(at.0 + at.2, y, p.0 - at.0 - at.2, 1, grey);
                }
            }
            fb.fill_rect(p.0, p.1, p.2, p.3, palette::PANEL_DARK);
            fb.rect_outline(p.0, p.1, p.2, p.3, palette::PANEL_LIGHT);
            let (metal, shade) = card::rarity_colours(DRAFT[pick]);
            let n = card::gems(DRAFT[pick]);
            let mut gy = p.1 + p.3 / 2 - 3;
            if let Some(art) = slot_mark(setup, pick) {
                gy += 6;
                card::symbol(fb, p.0 + (p.2 - art[0].len() as i32) / 2, gy - 14, art, [metal; 3]);
            }
            for k in 0..n {
                card::symbol(fb, p.0 + (p.2 - (n * 8 - 1)) / 2 + k * 8, gy, card::GEM, [metal, shade, palette::WHITE]);
            }
        }
        if !shared {
            draw_building(fb, b, *at, Does::of(g), false);
        }
    }
    draw_building(fb, hall(setup), t.hall, Does::Trains, false);
}

/// A wire from a building to one that needs it first, across between them; `over` what's
/// between them, if anything is.
fn requires_wire(fb: &mut Framebuffer, a: Rect, b: Rect, over: bool) {
    let c = palette::TEXT_DIM;
    if over {
        let (from, to, y) = (a.0 + a.2 - 8, b.0 + 8, a.1.min(b.1) - WIRE_OVER);
        fb.fill_rect(from, y, 1, a.1 - y, c);
        fb.fill_rect(from, y, to - from + 1, 1, c);
        fb.fill_rect(to, y, 1, b.1 - y, c);
        arrow_down(fb, to, b.1, c);
        return;
    }
    let (amid, bmid) = (a.1 + a.3 / 2, b.1 + b.3 / 2);
    fb.fill_rect(a.0 + a.2, amid, b.0 - a.0 - a.2, 1, c);
    arrow_right(fb, b.0, bmid, c);
}

/// How far over the buildings' tops a wire past others goes.
const WIRE_OVER: i32 = 6;

/// Arrowheads, as the army-building screen's: the tip one short of (x, y).
fn arrow_right(fb: &mut Framebuffer, x: i32, y: i32, c: Index) {
    for i in 0..4 {
        fb.fill_rect(x - 4 + i, y - (3 - i), 1, 2 * (3 - i) + 1, c);
    }
}

fn arrow_down(fb: &mut Framebuffer, x: i32, y: i32, c: Index) {
    for i in 0..4 {
        fb.fill_rect(x - (3 - i), y - 4 + i, 2 * (3 - i) + 1, 1, c);
    }
}

fn arrow_up(fb: &mut Framebuffer, x: i32, y: i32, c: Index) {
    for i in 0..4 {
        fb.fill_rect(x - i, y + 1 + i, 2 * i + 1, 1, c);
    }
}

const EXPLAIN: Rect = (W - 100, 10, 20, 18);
const MENU: Rect = (W - 72, 10, 58, 18);
/// The strip that says what a card does, under the cards to choose from or the deck.
const SAYS_Y: i32 = 334;
const BATTLE: Rect = (W / 2 - 90, 404, 180, 40);
const LOOK: Rect = (W / 2 - 124, 452, 120, 22);
const AGAIN: Rect = (W / 2 + 4, 452, 120, 22);
const DONE: Rect = (LAND.0 + LAND.2 - 180, 506, 180, 30);
const OK: Rect = (W / 2 - 50, H - 46, 100, 26);

impl Draft {
    /// A draft from its start: the explaining screen if it hasn't been shown yet, then the
    /// setup.
    pub fn open(replays: &Path) -> Draft {
        let seen = cards_dir(replays).join("seen").exists();
        let mut d = Draft::fresh(replays, clock_seed(), false);
        if !seen {
            d.stage = Stage::Anatomy;
        }
        d
    }

    /// A draft nothing of which is saved, the same every time for a seed: for screenshots
    /// and tests. It starts at the setup.
    pub fn trial(replays: &Path, seed: u64) -> Draft {
        Draft::fresh(replays, seed, true)
    }

    fn fresh(replays: &Path, seed: u64, trial: bool) -> Draft {
        Draft {
            dir: replays.to_path_buf(),
            stage: Stage::Setup,
            after: Stage::Setup,
            rng: Rng::new(seed),
            setup: None,
            workers: cards::workers().to_vec(),
            worker: None,
            picked: Vec::new(),
            offers: Vec::new(),
            team: 1,
            look: Look::default(),
            alone: None,
            dressed: None,
            pointer: None,
            back: false,
            go: false,
            result: None,
            note: None,
            trial,
        }
    }

    /// The setup chosen, or the first.
    fn setup(&self) -> &'static SocketSetup {
        &cards::setups()[self.setup.unwrap_or(0)]
    }

    /// The deck as it stands.
    pub fn deck(&self) -> Deck {
        Deck {
            setup: self.setup.unwrap_or(0),
            worker: self.worker.map_or(String::new(), |i| self.workers[i].id.clone()),
            cards: self.picked.iter().map(Held::card).collect(),
            team_color: Some(colors::TEAM[self.team].0.to_string()),
            look: self.look.clone(),
        }
    }

    /// Goes to choosing what the deck looks like, or shows what's been chosen.
    fn dress(&mut self) {
        match cards::faction(&self.deck()) {
            Ok(f) => {
                self.dressed = Some(f);
                self.stage = Stage::Look;
            }
            Err(e) => {
                self.note = Some(e.to_uppercase());
                self.stage = Stage::Ready;
            }
        }
    }

    /// The next pick's cards.
    fn deal(&mut self) {
        self.offers = self.deck().offers(&mut self.rng).into_iter().filter_map(Held::new).collect();
    }

    pub fn act(&mut self, a: DraftAction) {
        match (a, self.stage) {
            (DraftAction::Next, Stage::Anatomy) => {
                if !self.trial {
                    let dir = cards_dir(&self.dir);
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join("seen"), "");
                }
                self.stage = self.after;
            }
            (DraftAction::Next, Stage::Look) => {
                (self.alone, self.dressed) = (None, None);
                self.stage = Stage::Ready;
            }
            (DraftAction::Next, Stage::Ready) => self.go = true,
            (DraftAction::Setup(i), Stage::Setup) if i < cards::setups().len() => {
                self.setup = Some(i);
                self.stage = Stage::Worker;
            }
            (DraftAction::Worker(i), Stage::Worker) if i < self.workers.len() => {
                self.worker = Some(i);
                self.stage = Stage::Pick;
                self.deal();
            }
            (DraftAction::Pick(i), Stage::Pick) if i < self.offers.len() => {
                let pick = self.offers.swap_remove(i);
                self.picked.push(pick);
                self.deal();
                if self.picked.len() >= DRAFT.len() {
                    self.dress();
                }
            }
            (DraftAction::Set(i), Stage::Look) if i < BUILDING_SETS.len() => {
                match self.alone.and_then(|b| self.dressed.as_ref()?.buildings.get(b)) {
                    Some(b) if i == self.look.set => {
                        self.look.own.remove(&b.id);
                    }
                    Some(b) => {
                        self.look.own.insert(b.id.clone(), i);
                    }
                    None => self.look = Look { set: i, ..Look::default() },
                }
                self.dress();
            }
            (DraftAction::Building(i), Stage::Look) => self.alone = (self.alone != Some(i)).then_some(i),
            (DraftAction::Team(i), Stage::Look) if i < colors::TEAM.len() => self.team = i,
            (DraftAction::Look, Stage::Ready) => self.dress(),
            (DraftAction::Explain, s) if s != Stage::Anatomy => {
                self.after = s;
                self.stage = Stage::Anatomy;
            }
            (DraftAction::Again, Stage::Ready) => {
                let (dir, team, set) = (self.dir.clone(), self.team, self.look.set);
                *self = Draft::fresh(&dir, if self.trial { self.rng.next_u64() } else { clock_seed() }, self.trial);
                self.team = team;
                self.look.set = set;
            }
            (DraftAction::Menu, _) => self.back = true,
            _ => {}
        }
    }

    /// What can be clicked, and where.
    pub fn targets(&self) -> Vec<(DraftAction, Rect)> {
        let mut out = Vec::new();
        if self.stage == Stage::Anatomy {
            out.push((DraftAction::Next, OK));
            return out;
        }
        out.push((DraftAction::Menu, MENU));
        out.push((DraftAction::Explain, EXPLAIN));
        match self.stage {
            Stage::Setup => out.extend((0..cards::setups().len()).map(|i| (DraftAction::Setup(i), of_setups(i)))),
            Stage::Worker => out.extend((0..self.workers.len()).map(|i| (DraftAction::Worker(i), of_three(i)))),
            Stage::Pick => out.extend((0..self.offers.len()).map(|i| (DraftAction::Pick(i), of_three(i)))),
            Stage::Look => {
                out.extend((0..BUILDING_SETS.len()).map(|i| (DraftAction::Set(i), of_sets(i))));
                out.extend(self.dressed.iter().flat_map(standing).map(|s| (DraftAction::Building(s.at), s.room)));
                out.extend((0..colors::TEAM.len()).map(|i| (DraftAction::Team(i), swatch(i))));
                out.push((DraftAction::Next, DONE));
            }
            Stage::Ready => {
                out.push((DraftAction::Next, BATTLE));
                out.push((DraftAction::Look, LOOK));
                out.push((DraftAction::Again, AGAIN));
            }
            Stage::Anatomy => {}
        }
        out
    }

    /// Esc: the building chosen by itself let go of, or else MENU.
    pub fn cancel(&mut self) {
        if self.stage != Stage::Look || self.alone.take().is_none() {
            self.act(DraftAction::Menu);
        }
    }

    pub fn hover(&mut self, p: Option<(i32, i32)>) {
        self.pointer = p;
    }

    pub fn left_down(&mut self, p: (i32, i32)) {
        if let Some((a, _)) = self.targets().into_iter().find(|t| inside(t.1, p)) {
            self.act(a);
        }
    }

    /// A number key: the setup, worker, card or set of buildings in that place, from 1.
    pub fn number(&mut self, n: usize) {
        let Some(i) = n.checked_sub(1) else { return };
        match self.stage {
            Stage::Setup => self.act(DraftAction::Setup(i)),
            Stage::Worker => self.act(DraftAction::Worker(i)),
            Stage::Pick => self.act(DraftAction::Pick(i)),
            Stage::Look => self.act(DraftAction::Set(i)),
            Stage::Anatomy | Stage::Ready => {}
        }
    }

    /// The battle: an ordinary match on a map left to chance, the deck against one drafted
    /// by chance and played by the newest bot.
    pub fn battle(&mut self) -> Result<Play, String> {
        self.go = false;
        let seed = if self.trial { self.rng.next_u64() } else { clock_seed() };
        let me = 1 + Rng::new(seed ^ 0x51DE).below(2) as u8;
        self.battle_as(seed, me)
    }

    /// The battle from a start (1 top left, 2 bottom right), the rest drawn from a seed.
    pub fn battle_as(&self, seed: u64, me: u8) -> Result<Play, String> {
        self.battle_against(seed, me, NEWEST_BOT)
    }

    /// The same, against a bot by name.
    pub fn battle_against(&self, seed: u64, me: u8, bot: &str) -> Result<Play, String> {
        let mut rng = Rng::new(seed);
        let mine = cards::faction(&self.deck())?;
        let mut other = Deck::drafted(rng.next_u64());
        // (In another colour than the player's.)
        let their_color = (self.team + 1 + rng.below(colors::TEAM.len() as u64 - 1) as usize) % colors::TEAM.len();
        other.team_color = Some(colors::TEAM[their_color].0.to_string());
        let map = MAPS[rng.below(MAPS.len() as u64) as usize].0;
        // (And in a set none of the player's buildings are in, or if there's none left, not
        // the hall's.)
        let worn: Vec<usize> = mine.buildings.iter().map(|b| self.look.set_of(&b.id)).collect();
        let sets = |but: &[usize]| (0..BUILDING_SETS.len()).filter(|s| !but.contains(s)).collect::<Vec<_>>();
        let left = Some(sets(&worn)).filter(|l| !l.is_empty()).unwrap_or_else(|| sets(&worn[..1]));
        other.look.set = left[rng.below(left.len() as u64) as usize];
        let theirs = cards::faction(&other)?;
        let mut setup: Setup = Play::on_map(Play::setup(0, me, 0, bot, seed), map);
        setup.custom[me as usize - 1] = Some(mine.to_toml());
        setup.custom[2 - me as usize] = Some(theirs.to_toml());
        let path = (!self.trial).then(|| self.dir.join(format!("{}.replay", autorts_bot::replay::next_name(&self.dir))));
        let mut play = Play::from_setup(setup, me, path.as_deref())?;
        play.cards = true;
        Ok(play)
    }

    /// The battle is over: the deck again, saying how it went.
    pub fn finished(&mut self, result: Option<Result_>) {
        self.result = result;
        self.stage = Stage::Ready;
    }

    pub fn palette(&self) -> Palette {
        let mut pal = card::palette(self.team, &self.colours());
        if self.stage == Stage::Look && let Some(land) = land() {
            land.set_palette(&mut pal);
        }
        pal
    }

    /// The colours for the creatures on the screen: those offered and those picked, or the one
    /// card explained.
    fn colours(&self) -> Arc<Colours> {
        let mut shown = Shown::default();
        if self.stage == Stage::Anatomy {
            if let Some((card, unit)) = explained() && let Some(f) = card::face(&card, &unit) {
                f.show(&mut shown);
            }
            return Colours::of(&shown);
        }
        if self.stage == Stage::Look {
            return sets_colours().0.clone();
        }
        let deck = Deck::default();
        let offered = if self.stage == Stage::Pick { &self.offers[..] } else { &[] };
        for (i, w) in self.workers.iter().enumerate() {
            if self.stage == Stage::Worker || self.worker == Some(i) {
                card::worker_face(w).show(&mut shown);
            }
        }
        for f in self.picked.iter().chain(offered).filter_map(|c| c.face(&deck)) {
            f.show(&mut shown);
        }
        Colours::of(&shown)
    }

    // ---- Drawing ----

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::ED_CANVAS);
        if self.stage == Stage::Anatomy {
            self.draw_anatomy(fb);
            return;
        }
        self.draw_top(fb);
        match self.stage {
            Stage::Setup => {
                for (i, s) in cards::setups().iter().enumerate() {
                    let (x, y, w, h) = of_setups(i);
                    let lit = self.over((x, y, w, h));
                    let c = if lit { palette::WHITE } else { palette::PANEL_LIGHT };
                    fb.rect_outline(x, y, w, h, c);
                    if lit {
                        fb.rect_outline(x + 1, y + 1, w - 2, h - 2, c);
                    }
                    draw_setup(fb, s, (x, y, w, h));
                    let n = (i + 1).to_string();
                    text(fb, x + (w - text_width(&n)) / 2, y + h + 8, &n, if lit { palette::WHITE } else { palette::TEXT_DIM });
                }
            }
            Stage::Worker => {
                for (i, u) in self.workers.iter().enumerate() {
                    self.draw_choice(fb, i, &card::worker_face(u));
                }
                self.draw_places(fb);
            }
            Stage::Pick => {
                let deck = self.deck();
                for (i, c) in self.offers.iter().enumerate() {
                    if let Some(f) = c.face(&deck) {
                        self.draw_choice(fb, i, &f);
                    }
                }
                self.draw_places(fb);
            }
            Stage::Look => self.draw_look(fb),
            Stage::Ready => self.draw_deck(fb),
            Stage::Anatomy => {}
        }
    }

    /// The sets of buildings, the deck's buildings on the land, and the team colours. With a
    /// building chosen by itself, the sets show theirs for it.
    fn draw_look(&self, fb: &mut Framebuffer) {
        let Some(f) = &self.dressed else { return };
        let ((_, tables), land) = (sets_colours(), land());
        let alone = self.alone.and_then(|i| f.buildings.get(i));
        let worn = alone.map_or_else(|| self.look.own.is_empty().then_some(self.look.set), |b| Some(self.look.set_of(&b.id)));
        let from = (LAND_MAP.2.0 * TILE_PX, LAND_MAP.2.1 * TILE_PX);
        let floor = |fb: &mut Framebuffer, (x, y, w, h): Rect| match &land {
            Some(l) => l.draw_part(fb, (from.0 + x - LAND.0, from.1 + y - of_sets(0).1), (x, y, w, h)),
            None => fb.fill_rect(x, y, w, h, palette::PANEL_DARK),
        };
        for (i, set) in BUILDING_SETS.iter().enumerate() {
            let r @ (x, y, w, h) = of_sets(i);
            floor(fb, r);
            let p = alone.map_or(&set.hall, |b| cards::picture(f, b, set));
            buildings::stand(fb, p.name, &tables[p.name], (x + w / 2, y + h - SET_FOOT));
            fb.fill_rect(x, y + h - 13, w, 13, palette::PANEL_DARK);
            let (chosen, lit) = (worn == Some(i), self.over(r));
            let name = set.name.to_uppercase();
            text(fb, x + (w - text_width(&name)) / 2, y + h - 10, &name, if chosen || lit { palette::WHITE } else { palette::TEXT_DIM });
            fb.rect_outline(x, y, w, h, if chosen || lit { palette::WHITE } else { palette::PANEL_LIGHT });
            if chosen {
                fb.rect_outline(x - 1, y - 1, w + 2, h + 2, palette::WHITE);
                fb.rect_outline(x + 1, y + 1, w - 2, h - 2, palette::WHITE);
            }
        }
        floor(fb, LAND);
        let all = standing(f);
        for s in &all {
            let (b, (x, y, w, h)) = (&f.buildings[s.at], s.foot);
            // (Two lines around the one chosen, one around the one under the pointer.)
            for d in 1..=if self.alone == Some(s.at) { 2 } else { self.over(s.room) as i32 } {
                fb.rect_outline(x - d, y - d, w + 2 * d, h + 2 * d, palette::WHITE);
            }
            let p = cards::picture(f, b, &BUILDING_SETS[self.look.set_of(&b.id)]);
            buildings::stand(fb, p.name, &tables[p.name], (x + w / 2, y + h));
        }
        for s in &all {
            let name = f.buildings[s.at].name.to_uppercase();
            let lit = self.alone == Some(s.at) || self.over(s.room);
            let (x, y, w, h) = name_plate(&name, s.foot);
            fb.fill_rect(x, y, w, h, palette::PANEL_DARK);
            text(fb, x + 3, y + 2, &name, if lit { palette::WHITE } else { palette::TEXT_DIM });
        }
        for i in 0..colors::TEAM.len() {
            let (x, y, w, h) = swatch(i);
            fb.fill_rect(x, y, w, h, colors::team_index(i));
            let chosen = i == self.team;
            fb.rect_outline(x, y, w, h, if chosen || self.over((x, y, w, h)) { palette::WHITE } else { palette::BLACK });
            if chosen {
                fb.rect_outline(x - 1, y - 1, w + 2, h + 2, palette::WHITE);
                fb.rect_outline(x - 2, y - 2, w + 4, h + 4, palette::WHITE);
            }
        }
        big_button(fb, DONE, "DONE", 2, self.over(DONE));
    }

    /// Whether the pointer is in a rectangle.
    fn over(&self, r: Rect) -> bool {
        self.pointer.is_some_and(|p| inside(r, p))
    }

    /// The line along the top: what's being chosen, `?` and MENU.
    fn draw_top(&self, fb: &mut Framebuffer) {
        match self.stage {
            Stage::Setup => {
                text_scaled(fb, 24, 12, "BASE", palette::WHITE, 2);
            }
            Stage::Worker => {
                text_scaled(fb, 24, 12, "WORKER", palette::WHITE, 2);
            }
            Stage::Pick => {
                let rarity = DRAFT[self.picked.len().min(DRAFT.len() - 1)];
                let (metal, shade) = card::rarity_colours(rarity);
                let word = rarity.word().to_uppercase();
                let mut x = 24 + text_scaled(fb, 24, 12, &word, metal, 2) + 10;
                for _ in 0..card::gems(rarity) {
                    card::symbol(fb, x, 16, card::GEM, [metal, shade, palette::WHITE]);
                    x += 9;
                }
                // What kind of card it is, if not any of its rarity's: a research, what another
                // is to turn into, or what turns into a card picked already.
                let at = self.picked.len().min(DRAFT.len() - 1);
                let into = self.setup().changes_into(at).and_then(|i| self.picked.get(i));
                let kind = match (self.setup().is_research(at), self.setup().changes_from(at), into) {
                    (true, _, _) => Some((card::UP, "RESEARCH".to_string())),
                    (_, Some(_), _) => Some((card::TURN, "FORM".to_string())),
                    (_, _, Some(form)) => Some((card::TURN, format!("BECOMES {}", form.card().name().to_uppercase()))),
                    _ => None,
                };
                if let Some((art, word)) = kind {
                    x += 10;
                    card::symbol(fb, x, 15, art, [metal; 3]);
                    x += art[0].len() as i32 + 5;
                    x += text(fb, x, 16, &word, palette::WHITE);
                }
                text(fb, x + 12, 16, &format!("{} / {}", self.picked.len() + 1, DRAFT.len()), palette::TEXT_DIM);
            }
            Stage::Look => {
                text_scaled(fb, 24, 12, "BUILDINGS", palette::WHITE, 2);
            }
            Stage::Ready => {
                text_scaled(fb, 24, 12, "DECK", palette::WHITE, 2);
            }
            Stage::Anatomy => {}
        }
        button(fb, EXPLAIN, "?", false, self.over(EXPLAIN));
        button(fb, MENU, "MENU", false, self.over(MENU));
    }

    /// One of the three cards to choose from, lifted and edged in white under the pointer,
    /// with its number key under it.
    fn draw_choice(&self, fb: &mut Framebuffer, i: usize, f: &Face) {
        let (x, y, w, h) = of_three(i);
        let lit = self.over((x, y, w, h));
        let y = if lit { y - 6 } else { y };
        if lit {
            edge(fb, x, y);
        }
        card::draw_face(fb, &self.colours(), x, y, f);
        let n = (i + 1).to_string();
        text(fb, x + (w - text_width(&n)) / 2, of_three(i).1 + h + 8, &n, if lit { palette::WHITE } else { palette::TEXT_DIM });
        if lit {
            describe::draw(fb, SAYS_Y, &f.says, describe::On::Parchment);
        }
    }

    /// The deck so far: the worker's place and the twelve cards', each filled or showing the
    /// rarity still to pick, the one being picked edged in white, with the card under the
    /// pointer among those offered shown in it. The places hang under the buildings that
    /// train or research them, wired as the army-building screen wires them: green, trains or
    /// researches; white, turns into; grey, needed first. A filled place under the pointer shows its card whole, and over it what it does.
    fn draw_places(&self, fb: &mut Framebuffer) {
        let l = board_layout(self.setup());
        let (deck, colours) = (self.deck(), self.colours());
        let next = match self.stage {
            Stage::Worker => Some(0),
            Stage::Pick => Some(self.picked.len() + 1),
            _ => None,
        };
        let pointed = (0..OFFERED).find(|&i| self.over(of_three(i)));
        let ghost = match self.stage {
            Stage::Worker => pointed.and_then(|i| self.workers.get(i)).map(card::worker_face),
            Stage::Pick => pointed.and_then(|i| self.offers.get(i)).and_then(|c| c.face(&deck)),
            _ => None,
        };
        // The wires, under the buildings and places.
        for bar in &l.bars {
            let r = bar.at;
            // (What a building opens is wired to it where it's another card that turns into it.)
            let opens = bar.opens.iter().filter(|&&p| l.turns.iter().any(|t| t.1 == p)).map(|p| (p, palette::TEXT_DIM));
            for (&p, c) in bar.places.iter().map(|p| (p, palette::BAR_WORK)).chain(opens) {
                let (sx, sy, sw, _) = l.places[p];
                let cx = sx + sw / 2;
                fb.fill_rect(cx, r.1 + r.3, 1, sy - r.1 - r.3, c);
                arrow_down(fb, cx, sy, c);
            }
            for need in &bar.b.requires {
                if let Some(a) = l.bars.iter().find(|o| &o.b.id == need) {
                    let over = l.bars.iter().any(|o| o.at.0 > a.at.0 && o.at.0 < r.0);
                    requires_wire(fb, a.at, r, over);
                }
            }
        }
        for &(from, into, deep) in &l.turns {
            let (a, b) = (l.places[from], l.places[into]);
            let (ax, bx, foot) = (a.0 + a.2 / 2, b.0 + b.2 / 2, a.1 + a.3);
            fb.fill_rect(ax, foot, 1, deep, palette::WHITE);
            fb.fill_rect(ax, foot + deep, bx - ax + 1, 1, palette::WHITE);
            fb.fill_rect(bx, foot, 1, deep, palette::WHITE);
            arrow_up(fb, bx, foot - 1, palette::WHITE);
        }
        // (Where one building trains the card and another opens it, the other is lit.)
        let lit = next.and_then(|n| l.bars.iter().rposition(|bar| bar.over(n)));
        for (i, bar) in l.bars.iter().enumerate() {
            draw_building(fb, bar.b, bar.at, bar.does, lit == Some(i));
        }
        let mut shown: Option<(Rect, Face)> = None;
        for (i, &(x, y, w, h)) in l.places.iter().enumerate() {
            let face = match i {
                0 => self.worker.map(|k| card::worker_face(&self.workers[k])),
                _ => self.picked.get(i - 1).and_then(|c| c.face(&deck)),
            };
            let is_next = next == Some(i);
            let rarity = (i > 0).then(|| DRAFT[i - 1]);
            let f = face.as_ref().or(if is_next { ghost.as_ref() } else { None });
            let edged = (is_next && f.is_some()) || (face.is_some() && self.over((x, y, w, h)));
            match f {
                Some(f) => card::draw_mini(fb, &colours, x, y, f),
                None => card::draw_slot(fb, x, y, rarity, i.checked_sub(1).and_then(|k| slot_mark(self.setup(), k)), is_next),
            }
            if edged {
                fb.rect_outline(x - 1, y - 1, w + 2, h + 2, palette::WHITE);
            }
            if let Some(f) = face.filter(|_| self.over((x, y, w, h))) {
                shown = Some(((x, y, w, h), f));
            }
        }
        if let Some(((x, _, w, _), f)) = shown {
            // (Over the places and their buildings.)
            let top = l.bars.iter().map(|b| b.at.1).min().unwrap_or(H - MINI_H);
            let (x, y) = ((x + w / 2 - CARD_W / 2).clamp(4, W - CARD_W - 4), top - CARD_H - 8);
            edge(fb, x, y);
            card::draw_face(fb, &colours, x, y, &f);
            describe::draw(fb, y - 8 - describe::strip_height(f.says.len()), &f.says, describe::On::Parchment);
        }
    }

    /// The deck whole: its thirteen cards laid out, each over the one before, the one under
    /// the pointer lifted out on top and what it does said under them; BATTLE, and how the
    /// last battle went.
    fn draw_deck(&self, fb: &mut Framebuffer) {
        let colours = self.colours();
        let mut faces: Vec<Face> = Vec::new();
        faces.extend(self.worker.map(|k| card::worker_face(&self.workers[k])));
        let deck = self.deck();
        faces.extend(self.picked.iter().filter_map(|c| c.face(&deck)));
        let n = faces.len();
        // The one under the pointer: the last whose left edge is left of it.
        let lifted = self.pointer.filter(|p| p.1 >= SPREAD_Y && p.1 < SPREAD_Y + CARD_H).and_then(|p| (0..n).rev().find(|&i| p.0 >= spread_x(i) && p.0 < spread_x(i) + CARD_W));
        for (i, f) in faces.iter().enumerate() {
            if Some(i) != lifted {
                card::draw_face(fb, &colours, spread_x(i), SPREAD_Y, f);
            }
        }
        if let Some(i) = lifted {
            edge(fb, spread_x(i), SPREAD_Y - 10);
            card::draw_face(fb, &colours, spread_x(i), SPREAD_Y - 10, &faces[i]);
            describe::draw(fb, SAYS_Y, &faces[i].says, describe::On::Parchment);
        }
        // BATTLE, big.
        big_button(fb, BATTLE, "BATTLE", 3, self.over(BATTLE));
        button(fb, LOOK, "BUILDINGS", false, self.over(LOOK));
        button(fb, AGAIN, "NEW DRAFT", false, self.over(AGAIN));
        let said = match self.result {
            Some(Result_::Won) => Some(("WON", palette::HP_GOOD)),
            Some(Result_::Lost) => Some(("LOST", palette::HP_LOW)),
            _ => None,
        };
        if let Some((word, c)) = said {
            text_scaled(fb, (W - 4 * text_width(word)) / 2, 482, word, c, 4);
        }
        if let Some(note) = &self.note {
            text(fb, (W - text_width(note)) / 2, 520, note, palette::HP_LOW);
        }
    }

    /// The screen that explains a card: one card with its parts named, and what the numbers'
    /// symbols stand for.
    fn draw_anatomy(&self, fb: &mut Framebuffer) {
        let Some((card, unit)) = explained() else { return };
        let (cx, cy) = ((W - CARD_W) / 2, 64);
        if let Some(f) = card::face(&card, &unit) {
            card::draw_face(fb, &self.colours(), cx, cy, &f);
        }
        let (white, dim) = (palette::WHITE, palette::TEXT_DIM);
        // Where the labels on the left end, and the ones on the right start.
        let (lx, rx) = (cx - 34, cx + CARD_W + 34);
        // A line from a label on the left to a point on the card, and one from the right.
        let from_left = |fb: &mut Framebuffer, y: i32, to: i32| {
            fb.fill_rect(lx + 5, y, to - lx - 5, 1, dim);
            fb.fill_rect(to - 1, y - 1, 3, 3, white);
        };
        let from_right = |fb: &mut Framebuffer, y: i32, to: i32| {
            fb.fill_rect(to, y, rx - 5 - to, 1, dim);
            fb.fill_rect(to - 1, y - 1, 3, 3, white);
        };
        let left_word = |fb: &mut Framebuffer, y: i32, s: &str| {
            text(fb, lx - text_width(s), y, s, white);
        };

        // Left: the palette, the creature, the line under the picture, the trait.
        left_word(fb, cy + 13, "PALETTE");
        from_left(fb, cy + 16, cx + 11);
        left_word(fb, cy + 26, "CREATURE");
        from_left(fb, cy + 30, cx + 11);
        {
            // KIND, a pip for each tile of SIZE, wings for FLIES or a ledge for CLIMBS: in the
            // line's own order.
            let y = cy + 152;
            let w = text_width("KIND") + 12 + 10 + 4 + text_width("SIZE") + 12 + 9 + 4 + text_width("FLIES") + 8 + 9 + 4 + text_width("CLIMBS");
            let mut x = lx - w;
            x += text(fb, x, y, "KIND", white) + 12;
            fb.fill_rect(x, y + 1, 4, 5, dim);
            fb.fill_rect(x + 6, y + 1, 4, 5, dim);
            x += 10 + 4;
            x += text(fb, x, y, "SIZE", white) + 12;
            card::symbol(fb, x, y - 1, card::WING, [white; 3]);
            x += 9 + 4;
            x += text(fb, x, y, "FLIES", white) + 8;
            card::symbol(fb, x, y - 1, card::CLIMB, [white; 3]);
            x += 9 + 4;
            text(fb, x, y, "CLIMBS", white);
            from_left(fb, cy + 155, cx + 11);
        }
        left_word(fb, cy + 172, "TRAIT");
        from_left(fb, cy + 175, cx + 13);

        // Right: the price, the rarity, the abilities.
        let pair = |fb: &mut Framebuffer, x: i32, y: i32, art: Art, cs: [Index; 3], s: &str| -> i32 {
            card::symbol(fb, x, y - 1, art, cs);
            let w = art[0].len() as i32 + 4;
            w + text(fb, x + w, y, s, white)
        };
        pair(fb, rx, cy + 14, card::CRYSTAL, card::MATTER_COLOURS, "MATTER");
        from_right(fb, cy + 17, cx + CARD_W - 11);
        pair(fb, rx, cy + 27, card::BOLT, card::ENERGY_COLOURS, "ENERGY");
        from_right(fb, cy + 30, cx + CARD_W - 11);
        {
            let mut x = rx;
            for r in Rarity::ALL {
                let (metal, shade) = card::rarity_colours(r);
                for _ in 0..card::gems(r) {
                    card::symbol(fb, x, cy + 153, card::GEM, [metal, shade, white]);
                    x += 8;
                }
                x += 3 + text(fb, x + 3, cy + 152, &r.word().to_uppercase(), white) + 12;
            }
            from_right(fb, cy + 155, cx + CARD_W - 11);
        }
        // (The card's second and third rows.)
        from_right(fb, cy + 189, cx + 100);
        from_right(fb, cy + 204, cx + 100);
        fb.fill_rect(rx - 5, cy + 189, 1, 16, dim);
        text(fb, rx, cy + 193, "ABILITIES", white);

        // Under the card: its numbers' symbols, laid out as the numbers are.
        fb.fill_rect(cx + CARD_W / 2, cy + CARD_H + 3, 1, 14, dim);
        let (y0, col) = (cy + CARD_H + 26, 150);
        let x0 = (W - 3 * col) / 2 + 14;
        let attack = [white, dim, white];
        // Damage a second, behind the kind of attack; whether it reaches fliers; health.
        let mut x = x0;
        for art in [card::SWORD, card::ARROW, card::STAR] {
            card::symbol(fb, x, y0 - 1, art, attack);
            x += 11;
        }
        text(fb, x + 2, y0, "DAMAGE / S", white);
        pair(fb, x0 + col, y0, card::WING, [dim; 3], "HITS FLIERS");
        pair(fb, x0 + 2 * col, y0, card::HEART, card::HEART_COLOURS, "HEALTH");
        pair(fb, x0, y0 + 16, card::TARGET, card::DIM, "RANGE");
        pair(fb, x0 + col, y0 + 16, card::BOOT, card::DIM, "SPEED");
        pair(fb, x0 + 2 * col, y0 + 16, card::HELM, card::DIM, "SUPPLY");
        // The three defenses, each marked with the kind of attack it's against.
        for (k, (inner, word)) in [(card::IN_SWORD, "VS MELEE"), (card::IN_ARROW, "VS RANGED"), (card::IN_STAR, "VS SPECIAL")].into_iter().enumerate() {
            let x = x0 + k as i32 * col;
            card::shield(fb, x, y0 + 31, inner, true);
            text(fb, x + 13, y0 + 32, word, white);
        }
        button(fb, OK, "OK", false, self.over(OK));
    }
}

/// The button a screen goes on by, its word in letters so many times their size: green under
/// the pointer.
fn big_button(fb: &mut Framebuffer, (x, y, w, h): Rect, label: &str, size: i32, lit: bool) {
    fb.fill_rect(x, y, w, h, if lit { palette::BAR_WORK } else { palette::PANEL_LIGHT });
    fb.rect_outline(x, y, w, h, palette::WHITE);
    text_scaled(fb, x + (w - size * text_width(label)) / 2, y + (h - 7 * size) / 2, label, if lit { palette::BLACK } else { palette::WHITE }, size);
}

/// The map the deck's buildings stand on while they're chosen.
fn land() -> Option<Arc<MapArt>> {
    MapArt::load(LAND_MAP.0, LAND_MAP.1)
}

/// Every set's pictures' colours, together (so a colour doesn't shift as another set is
/// chosen), and what each picture is drawn with in them, by its name.
fn sets_colours() -> &'static (Arc<Colours>, BTreeMap<&'static str, Vec<Index>>) {
    static S: OnceLock<(Arc<Colours>, BTreeMap<&'static str, Vec<Index>>)> = OnceLock::new();
    S.get_or_init(|| {
        let mut shown = Shown::default();
        let names: Vec<&'static str> = BUILDING_SETS.iter().flat_map(|s| s.pictures()).map(|p| p.name).collect();
        names.iter().for_each(|n| buildings::show_picture(&mut shown, n));
        let colours = Colours::of(&shown);
        let tables = names.into_iter().map(|n| (n, buildings::table_of(&colours, n))).collect();
        (colours, tables)
    })
}

/// A white edge around a card, for the one under the pointer.
fn edge(fb: &mut Framebuffer, x: i32, y: i32) {
    fb.fill_rect(x - 2, y + 2, CARD_W + 4, CARD_H - 4, palette::WHITE);
    fb.fill_rect(x + 2, y - 2, CARD_W - 4, CARD_H + 4, palette::WHITE);
    fb.fill_rect(x - 1, y - 1, CARD_W + 2, CARD_H + 2, palette::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        std::env::temp_dir().join("autorts-draft-test").join("replays")
    }

    #[test]
    fn a_draft_is_a_setup_a_worker_then_twelve_cards_of_the_drafts_rarities_then_a_battle() {
        let mut d = Draft::trial(&dir(), 7);
        assert_eq!(d.stage, Stage::Setup);
        // Nothing but a setup can be chosen first.
        d.act(DraftAction::Worker(0));
        assert_eq!(d.stage, Stage::Setup);
        d.act(DraftAction::Setup(2));
        assert_eq!(d.stage, Stage::Worker);
        // Then nothing but a worker.
        d.act(DraftAction::Pick(0));
        d.act(DraftAction::Next);
        assert_eq!(d.stage, Stage::Worker);
        assert!(!d.go);
        d.act(DraftAction::Worker(1));
        assert_eq!(d.stage, Stage::Pick);
        for (k, rarity) in DRAFT.into_iter().enumerate() {
            assert_eq!(d.stage, Stage::Pick, "pick {k}");
            assert_eq!(d.offers.len(), OFFERED);
            assert!(d.offers.iter().all(|c| c.card().rarity() == rarity), "pick {k} is of one rarity");
            d.act(DraftAction::Pick(k % OFFERED));
        }
        // What it looks like: its buildings and colour.
        assert_eq!(d.stage, Stage::Look);
        d.act(DraftAction::Team(4));
        d.act(DraftAction::Set(2));
        d.act(DraftAction::Next);
        assert_eq!(d.stage, Stage::Ready);
        let deck = d.deck();
        assert_eq!((deck.setup, &deck.worker), (2, &cards::workers()[1].id));
        assert_eq!(deck.cards.len(), DRAFT.len());
        assert_eq!(deck.cards.iter().map(|c| c.rarity()).collect::<Vec<_>>(), DRAFT);
        // The deck is a team, and the battle starts with it on the player's side.
        d.act(DraftAction::Next);
        assert!(d.go);
        let play = d.battle().expect("the battle starts");
        assert!(!d.go);
        let mine = &play.game.factions[play.game.players[play.me as usize - 1].faction];
        assert_eq!(mine.faction.team_color.as_deref(), Some(colors::TEAM[4].0));
        assert_eq!(mine.units.len(), 1 + DRAFT.len());
        let theirs = &play.game.factions[play.game.players[2 - play.me as usize].faction];
        assert_eq!(theirs.units.len() + theirs.buildings.iter().map(|b| b.research.len()).sum::<usize>(), 1 + DRAFT.len());
        assert_ne!(theirs.faction.team_color, mine.faction.team_color);
        // Each side's hall is its own set's.
        let hall = |f: &Faction| f.buildings.iter().find(|b| b.id == "hall").unwrap().sprite.clone();
        assert_eq!(hall(mine).as_deref(), Some("sun_gate"));
        assert_ne!(hall(theirs), hall(mine));
        // Over, it's the deck again, saying how it went; a new draft starts from the setup.
        d.finished(Some(Result_::Won));
        assert_eq!((d.stage, d.result), (Stage::Ready, Some(Result_::Won)));
        d.act(DraftAction::Again);
        assert_eq!((d.stage, d.result, d.team, d.look.set), (Stage::Setup, None, 4, 2));
        assert!(d.deck().cards.is_empty());
    }

    /// On Workshops, three of the picks are research, each when its place comes up, and
    /// they're in the deck's Workshop when the battle starts.
    #[test]
    fn a_draft_on_workshops_picks_three_researches() {
        let mut d = Draft::trial(&dir(), 4);
        let at = cards::setups().iter().position(|s| s.id == "workshops").unwrap();
        d.act(DraftAction::Setup(at));
        d.act(DraftAction::Worker(0));
        let mut fb = Framebuffer::new();
        for k in 0..DRAFT.len() {
            let research = cards::setups()[at].is_research(k);
            assert_eq!(d.offers.len(), OFFERED, "pick {k}");
            assert!(d.offers.iter().all(|c| matches!(c, Held::Research(_)) == research), "pick {k}");
            for i in 0..OFFERED {
                d.hover(Some((of_three(i).0 + 20, 100)));
                d.draw(&mut fb);
            }
            d.act(DraftAction::Pick(k % OFFERED));
        }
        assert_eq!(d.stage, Stage::Look);
        d.draw(&mut fb);
        d.act(DraftAction::Next);
        d.draw(&mut fb);
        let ids: Vec<String> = d.deck().cards.iter().filter(|c| c.unit().is_none()).map(|c| c.id()).collect();
        assert_eq!(ids.len(), 3);
        let play = d.battle().expect("the battle starts");
        let mine = &play.game.factions[play.game.player(play.me).faction];
        assert_eq!(mine.units.len(), 1 + DRAFT.len() - 3);
        let shop = mine.buildings.iter().find(|b| b.id == "workshop").unwrap();
        // (On the board commons come first.)
        assert_eq!(shop.research.iter().map(|r| r.id.clone()).collect::<Vec<_>>(), ids.into_iter().rev().collect::<Vec<_>>());
    }

    #[test]
    fn the_same_seed_deals_the_same_cards() {
        let run = |seed| {
            let mut d = Draft::trial(&dir(), seed);
            d.act(DraftAction::Setup(0));
            d.act(DraftAction::Worker(0));
            for _ in DRAFT {
                d.act(DraftAction::Pick(0));
            }
            d.deck()
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }

    /// A number key takes one thing: the worker's doesn't take the first card too.
    #[test]
    fn a_number_key_chooses_once() {
        let mut d = Draft::trial(&dir(), 1);
        d.number(2);
        assert_eq!((d.stage, d.setup), (Stage::Worker, Some(1)));
        d.number(3);
        assert_eq!((d.stage, d.worker, d.picked.len()), (Stage::Pick, Some(2), 0));
        d.number(1);
        assert_eq!(d.picked.len(), 1);
        d.number(0);
        d.number(4);
        assert_eq!(d.picked.len(), 1);
    }

    #[test]
    fn the_explaining_screen_goes_back_to_where_it_was_asked_for() {
        let mut d = Draft::trial(&dir(), 1);
        d.act(DraftAction::Setup(1));
        d.act(DraftAction::Worker(2));
        d.act(DraftAction::Pick(0));
        d.act(DraftAction::Explain);
        assert_eq!(d.stage, Stage::Anatomy);
        // (Nothing is picked from behind it.)
        d.act(DraftAction::Pick(0));
        assert_eq!(d.deck().cards.len(), 1);
        d.act(DraftAction::Next);
        assert_eq!(d.stage, Stage::Pick);
        assert_eq!(d.deck().cards.len(), 1);
    }

    #[test]
    fn everything_clickable_is_on_the_screen_and_nothing_overlaps() {
        let mut d = Draft::trial(&dir(), 5);
        let check = |d: &Draft| {
            let t = d.targets();
            for (a, (x, y, w, h)) in &t {
                assert!(*x >= 0 && *y >= 0 && x + w <= W && y + h <= H, "{a:?} is on the screen");
            }
            for (i, (a, r)) in t.iter().enumerate() {
                for (b, s) in &t[i + 1..] {
                    let apart = r.0 + r.2 <= s.0 || s.0 + s.2 <= r.0 || r.1 + r.3 <= s.1 || s.1 + s.3 <= r.1;
                    assert!(apart, "{a:?} and {b:?} overlap");
                }
            }
        };
        check(&d);
        d.act(DraftAction::Setup(0));
        check(&d);
        d.act(DraftAction::Worker(0));
        check(&d);
        for _ in DRAFT {
            d.act(DraftAction::Pick(0));
        }
        assert_eq!(d.stage, Stage::Look);
        check(&d);
        d.act(DraftAction::Next);
        check(&d);
        d.act(DraftAction::Explain);
        check(&d);
        assert!(spread_x(0) >= 0 && spread_x(DRAFT.len()) + CARD_W <= W);
    }

    /// A draft on a setup, with its cards picked: at choosing what it looks like.
    fn picked(setup: usize, seed: u64) -> Draft {
        let mut d = Draft::trial(&dir(), seed);
        d.act(DraftAction::Setup(setup));
        d.act(DraftAction::Worker(0));
        for _ in DRAFT {
            d.act(DraftAction::Pick(seed as usize % OFFERED));
        }
        assert_eq!(d.stage, Stage::Look);
        d
    }

    /// The deck's buildings stand on the land in every setup and set, none over another, each
    /// with its name's room under it and all of its picture on the land.
    #[test]
    fn the_decks_buildings_stand_on_the_land() {
        let inside = |(x, y, w, h): Rect| x >= LAND.0 && y >= LAND.1 && x + w <= LAND.0 + LAND.2 && y + h <= LAND.1 + LAND.3;
        for (setup, set, seed) in (0..cards::setups().len()).flat_map(|k| (0..BUILDING_SETS.len()).flat_map(move |s| (1..=6).map(move |i| (k, s, i)))) {
            let mut d = picked(setup, seed);
            d.act(DraftAction::Set(set));
            let f = d.dressed.as_ref().unwrap();
            let all = standing(f);
            assert_eq!(all.len(), f.buildings.len());
            let say = format!("{}, {}, seed {seed}", cards::setups()[setup].id, BUILDING_SETS[set].name);
            for s in &all {
                let (x, y, w, h) = s.foot;
                let name = &f.buildings[s.at].name;
                assert!(inside(s.foot) && inside(s.room), "{say}: {name}");
                assert!(s.room.0 <= x && x + w <= s.room.0 + s.room.2, "{say}: {name}");
                // (Its name is in its own room, and its picture under the names behind.)
                let p = name_plate(&name.to_uppercase(), s.foot);
                assert!(p.0 >= s.room.0 && p.1 >= s.room.1 && p.0 + p.2 <= s.room.0 + s.room.2 && p.1 + p.3 <= s.room.1 + s.room.3, "{say}: {name}'s name");
                let tall = buildings::height(cards::picture(f, &f.buildings[s.at], &BUILDING_SETS[set]).name);
                assert!(y + h - tall >= s.room.1, "{say}: {name} is {tall} high");
            }
            apart(&all.iter().map(|s| s.foot).collect::<Vec<_>>());
            apart(&all.iter().map(|s| s.room).collect::<Vec<_>>());
        }
    }

    /// A set's picture is inside its frame whatever building it's for.
    #[test]
    fn the_sets_pictures_fit_in_their_frames() {
        let (_, y, _, h) = of_sets(0);
        for p in BUILDING_SETS.iter().flat_map(|s| s.pictures()) {
            assert!(h - SET_FOOT - buildings::height(p.name) > 0, "{}", p.name);
        }
        assert!(y + h < LAND.1 && LAND.1 + LAND.3 < DONE.1);
    }

    /// The other side's buildings are in a set none of the player's are in, however those
    /// were chosen, while there's one left.
    #[test]
    fn the_other_side_is_in_another_set() {
        let theirs = |d: &Draft, seed| {
            let play = d.battle_against(seed, 1, "idle").unwrap();
            let f = &play.game.factions[play.game.player(2).faction];
            let hall = f.buildings.iter().find(|b| b.id == "hall").unwrap();
            BUILDING_SETS.iter().position(|s| s.hall.name == hall.sprite.as_deref().unwrap_or(BUILDING_SETS[0].hall.name)).unwrap()
        };
        let mut d = picked(0, 3);
        let dress = |d: &mut Draft, sets: [usize; 5]| for (b, set) in sets.into_iter().enumerate() {
            d.act(DraftAction::Building(b));
            d.act(DraftAction::Set(set));
        };
        // (All in one, each chosen by itself; then in three; then in every one.)
        dress(&mut d, [3; 5]);
        let seen: std::collections::BTreeSet<usize> = (1..=16).map(|s| theirs(&d, s)).collect();
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [0, 1, 2, 4]);
        dress(&mut d, [3, 1, 4, 3, 1]);
        assert!((1..=8).all(|s| [0, 2].contains(&theirs(&d, s))));
        dress(&mut d, [2, 0, 1, 3, 4]);
        assert!((1..=8).all(|s| theirs(&d, s) != 2));
    }

    /// Esc lets go of a building chosen by itself before it leaves the draft.
    #[test]
    fn esc_lets_go_of_a_building_first() {
        let mut d = picked(0, 3);
        d.act(DraftAction::Building(1));
        d.cancel();
        assert_eq!((d.alone, d.stage, d.back), (None, Stage::Look, false));
        d.cancel();
        assert!(d.back);
    }

    /// A set is for the whole base, or for one building chosen first, and what's on the
    /// screen is what the battle has.
    #[test]
    fn a_set_is_for_every_building_or_for_the_one_chosen() {
        let mut d = picked(0, 3);
        let click = |d: &mut Draft, a: DraftAction| {
            let r = d.targets().into_iter().find(|t| t.0 == a).unwrap().1;
            d.left_down((r.0 + r.2 / 2, r.1 + r.3 / 2));
        };
        let sets = |d: &Draft| d.dressed.as_ref().unwrap().buildings.iter().map(|b| {
            let name = b.sprite.as_deref();
            name.map_or(0, |n| BUILDING_SETS.iter().position(|s| s.pictures().iter().any(|p| p.name == n)).unwrap())
        }).collect::<Vec<_>>();
        assert_eq!(sets(&d), [0; 5]);
        click(&mut d, DraftAction::Set(1));
        assert_eq!(sets(&d), [1; 5]);
        click(&mut d, DraftAction::Building(2));
        click(&mut d, DraftAction::Set(4));
        assert_eq!(sets(&d), [1, 1, 4, 1, 1]);
        // Back in the base's set, and out again.
        click(&mut d, DraftAction::Set(1));
        assert!(d.look.own.is_empty());
        click(&mut d, DraftAction::Set(2));
        click(&mut d, DraftAction::Building(0));
        click(&mut d, DraftAction::Set(3));
        assert_eq!(sets(&d), [3, 1, 2, 1, 1]);
        // It's as it was left when it's come back to, and the battle has it.
        let left = d.deck().look;
        click(&mut d, DraftAction::Next);
        click(&mut d, DraftAction::Look);
        assert_eq!((d.stage, d.alone, d.deck().look), (Stage::Look, None, left));
        let shown: Vec<_> = d.dressed.as_ref().unwrap().buildings.iter().map(|b| (b.sprite.clone(), b.size)).collect();
        let play = d.battle_as(5, 1).unwrap();
        let mine = &play.game.factions[play.game.player(1).faction];
        assert_eq!(mine.buildings.iter().map(|b| (b.sprite.clone(), b.size)).collect::<Vec<_>>(), shown);
        // With none chosen by itself, a set is for all of them again.
        click(&mut d, DraftAction::Set(0));
        assert_eq!(sets(&d), [0; 5]);
        assert!(d.look.own.is_empty());
    }

    fn apart(rects: &[Rect]) {
        for (i, r) in rects.iter().enumerate() {
            for s in &rects[i + 1..] {
                let apart = r.0 + r.2 <= s.0 || s.0 + s.2 <= r.0 || r.1 + r.3 <= s.1 || s.1 + s.3 <= r.1;
                assert!(apart, "{r:?} and {s:?} overlap");
            }
        }
    }

    /// In every setup the deck's places fit: every place and building on the screen, none over
    /// another or over the cards offered (lifted, with their numbers), every place under the
    /// building that trains its card, and room in each building for its name and price.
    #[test]
    fn the_places_and_their_buildings_fit_on_the_screen() {
        for setup in cards::setups() {
            let l = board_layout(setup);
            assert_eq!(l.places.len(), DRAFT.len() + 1);
            for p in 0..l.places.len() {
                let over: Vec<&Bar> = l.bars.iter().filter(|b| b.over(p)).collect();
                let trains: Vec<&str> = over.iter().filter(|b| b.places.contains(&p)).map(|b| b.b.id.as_str()).collect();
                let opens: Vec<&str> = over.iter().filter(|b| b.opens.contains(&p)).map(|b| b.b.id.as_str()).collect();
                let g = (p > 0).then(|| setup.group(p - 1));
                // (Nothing trains what another card turns into.)
                let form = p > 0 && setup.changes_from(p - 1).is_some();
                assert_eq!(trains, if form { vec![] } else { vec![g.map_or("hall", |g| &g.at)] }, "{}, place {p}", setup.id);
                assert_eq!(opens, g.and_then(|g| g.needs.as_deref()).into_iter().collect::<Vec<_>>(), "{}, place {p}", setup.id);
                for b in over {
                    assert!(b.at.0 <= l.places[p].0 && l.places[p].0 + MINI_W <= b.at.0 + b.at.2, "{}: {} is over place {p}", setup.id, b.b.name);
                }
            }
            // (A wire over the tops of others has room, clear of the strip under the cards.)
            let most = most_said(setup);
            if setup.groups.iter().any(|g| g.research) {
                assert!(l.bars.iter().all(|b| b.at.1 - WIRE_OVER > SAYS_Y + most), "{}", setup.id);
            }
            for b in &l.bars {
                let last = b.b.name.split_whitespace().last().unwrap();
                let tall = b.at.3 >= BUILDING_H2;
                assert!(if tall { text_width(last).max(price_w(b.b)) + 8 <= b.at.2 } else { line_w(b.b) <= b.at.2 }, "{}: {}", setup.id, b.b.name);
            }
            // (And every card another turns into has a wire from that one, inside the screen
            // and not along another's.)
            let mut deep: Vec<i32> = Vec::new();
            for &(from, into, d) in &l.turns {
                assert_eq!(setup.changes_from(into - 1), Some(from - 1), "{}", setup.id);
                assert!(l.places[from].0 < l.places[into].0 && l.places[into].1 + MINI_H + d < H, "{}", setup.id);
                let along = l.turns.iter().filter(|o| l.places[o.0].0 < l.places[into].0 && l.places[from].0 < l.places[o.1].0);
                assert_eq!(along.filter(|o| o.2 == d).count(), 1, "{}", setup.id);
                deep.push(d);
            }
            assert_eq!(deep.len(), (0..DRAFT.len()).filter(|&k| setup.changes_from(k).is_some()).count());
            let mut rects: Vec<Rect> = l.places.clone();
            rects.extend(l.bars.iter().map(|b| b.at));
            rects.extend((0..OFFERED).map(|i| {
                let r = of_three(i);
                (r.0, r.1 - 6, r.2, r.3 + 6 + 15)
            }));
            for &(x, y, w, h) in &rects {
                assert!(x >= 0 && y >= 0 && x + w <= W && y + h <= H, "{}: {:?} is on the screen", setup.id, (x, y, w, h));
            }
            apart(&rects);
        }
    }

    /// The setups to choose from are drawn inside their frames, nothing over anything else.
    #[test]
    fn the_setups_trees_fit_in_their_frames() {
        for (i, setup) in cards::setups().iter().enumerate() {
            let f = of_setups(i);
            let t = tree_layout(setup, f);
            assert_eq!(t.groups.iter().map(|g| g.3.len()).sum::<usize>(), DRAFT.len());
            let mut rects = vec![t.hall];
            for (_, b, at, places) in &t.groups {
                assert!(text_width(&b.name).max(price_w(b)) + 8 <= at.2, "{}: {}", setup.id, b.name);
                // (One that trains some and opens others is there once.)
                if !rects.contains(at) {
                    rects.push(*at);
                }
                rects.extend(places);
            }
            for &(x, y, w, h) in &rects {
                assert!(x > f.0 && y > f.1 + 28 && x + w < f.0 + f.2 && y + h < f.1 + f.3, "{}: {:?} is in {f:?}", setup.id, (x, y, w, h));
            }
            apart(&rects);
        }
    }

    /// How high the strip is with the most a card says on a setup: its trait, a rare's
    /// abilities, and what it turns into or from where some do.
    fn most_said(setup: &SocketSetup) -> i32 {
        let turns = setup.groups.iter().any(|g| !g.from.is_empty());
        describe::strip_height(1 + cards::cards().tier(Rarity::Rare).abilities + turns as usize)
    }

    /// What a card does is said wherever the pointer is on one: under the cards offered and
    /// the deck, over a filled place's card, and in the battle over the panel; on the screen,
    /// with room for the most a card says, and over nothing it's there to be read with.
    #[test]
    fn what_a_card_does_is_said_by_it() {
        let most = describe::strip_height(1 + cards::cards().tier(Rarity::Rare).abilities);
        let cards_end = of_three(0).1 + CARD_H + 15;
        assert!(cards_end.max(SPREAD_Y + CARD_H) <= SAYS_Y);
        let top = |s| board_layout(s).bars.iter().map(|b| b.at.1).min().unwrap();
        for s in cards::setups() {
            assert!(SAYS_Y + most_said(s) < top(s).min(BATTLE.1), "{}", s.id);
            assert!(top(s) - CARD_H - 8 - 8 - most_said(s) > 28, "{}", s.id);
        }
        let board = top(&cards::setups()[0]);

        // The parchment a strip is on, down a column of the screen left of every card there.
        let strip = |d: &Draft, x: i32, (from, to): (i32, i32)| {
            let mut fb = Framebuffer::new();
            d.draw(&mut fb);
            (from..to).filter(|y| fb.px[*y as usize * FB_W + x as usize] == card::PARCHMENT).count() as i32
        };
        let x = (W - describe::STRIP_W) / 2 + 3;
        let mut d = Draft::trial(&dir(), 3);
        d.act(DraftAction::Setup(0));
        let under = (SAYS_Y, SAYS_Y + most);
        assert_eq!(strip(&d, x, under), 0);
        d.hover(Some((of_three(1).0 + 20, 100)));
        assert_eq!(strip(&d, x, under), describe::strip_height(1) - 2, "a worker's");
        d.act(DraftAction::Worker(0));
        for i in 0..OFFERED {
            d.hover(Some((of_three(i).0 + 20, 100)));
            assert_eq!(strip(&d, x, under), most - 2, "a rare's, {i}");
        }
        d.act(DraftAction::Pick(0));
        // Its place, at the far right: the card over it, and the strip over that.
        let place = board_layout(d.setup()).places[1 + (0..DRAFT.len()).find(|&k| DRAFT[k] == Rarity::Rare).unwrap()];
        d.hover(Some((place.0 + 5, place.1 + 5)));
        assert_eq!(strip(&d, x, (0, board - CARD_H - 8)), most - 2);
        while d.stage == Stage::Pick {
            d.act(DraftAction::Pick(0));
        }
        d.act(DraftAction::Next);
        d.hover(None);
        assert_eq!(strip(&d, x, under), 0);
        for i in 0..=DRAFT.len() {
            d.hover(Some((spread_x(i) + 5, SPREAD_Y + 40)));
            assert!(strip(&d, x, under) > 0, "card {i} of the deck");
        }

        // In the battle, on the button that trains it.
        use crate::play::{BAR_H, Selection, button_rect};
        use crate::view::VIEW_H;
        d.act(DraftAction::Next);
        let mut play = d.battle().unwrap();
        let me = play.me;
        let kind = play.game.building_kinds.iter().position(|b| b.id == "sanctum" && b.faction == play.game.player(me).faction).unwrap();
        let hall = play.game.buildings.iter().find(|b| b.owner == me).map(|b| (b.x, b.y)).unwrap();
        let away = if hall.0 > play.game.world.map.width() as i32 / 2 { -8 } else { 8 };
        let id = play.game.add_building(kind, me, hall.0 + away, hall.1, true);
        play.selection = Selection::Buildings(vec![id]);
        let dark = |play: &Play| {
            let mut fb = Framebuffer::new();
            play.draw(&mut fb, play.start_camera());
            (BAR_H..VIEW_H).filter(|y| fb.px[*y as usize * FB_W + x as usize] == palette::PANEL_DARK).count() as i32
        };
        assert_eq!(dark(&play), 0);
        for i in 0..2 {
            let (bx, by, _, _) = button_rect(i);
            play.hover(Some((bx + 5, by + 5)));
            assert_eq!(dark(&play), most - 2, "button {i}");
        }
    }
}
