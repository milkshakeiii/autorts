//! A match played beside its image, to find where the game or a bot treats
//! one side of a map unlike the other.
//!
//! Every map of the game's is its own image: mirrored west to east (Two
//! fronts) or turned half way round (the rest). So a match has an image too:
//! the same match with each player at the other start. If nothing in the game
//! or the bots goes by the compass, by the order tiles are looked through, or
//! by which corner a grid hangs from, the two are the same match seen in a
//! mirror: every unit of one is where its twin in the other is, tick for
//! tick. `beside_its_image` plays the two together and stops at the first
//! tick they aren't, saying what differed.
//!
//! **What's compared.** Everything the game keeps: where each unit and
//! building is, its health, and inside it its orders, target, cooldowns,
//! timers, job and queue; then the patches, the shots in the air, what each
//! player has gathered, lost and researched, and what each sees. It's looked
//! at twice a tick: after the game's step, and again after the bots have
//! given their orders ("in what the bots ordered"). And the bots say what
//! they went by as they think (`crate::trace`), which is compared as well.
//! So a difference is named where it's made, at a bot's decision and in its
//! words. With only places compared it showed when a unit had walked
//! somewhere else, seconds or minutes later, and what was behind it had to
//! be guessed: that's how half the matches came to part from their images
//! after two and a half minutes with nobody knowing why (maps/README.md,
//! "Found while drawing them", 3r).
//!
//! That check can't see what goes with a player's number rather than a place:
//! in both matches player 1 is player 1. `with_players_exchanged` plays a
//! match beside the one where the two sides have each other's numbers, and
//! each side should play as it did whichever number it has. That's only so
//! until the sides meet, since the game itself takes the players in turn; so
//! it's a check of the opening.
//!
//! What the two found before they existed is in maps/README.md, "Found while
//! drawing them", 3: fourteen causes traced by hand from league tables, where
//! either check names the tick and the unit. The rules that keep such things
//! out, and what to do when a league leans, are in design/even-sides.md.
//!
//! **How long two matches stay the same.** On Two fronts and Causeways, the
//! two maps whose ground is exactly its own image, every team's match with
//! the bot at both starts is its image's for a whole match of 20 minutes
//! (three seeds, 114 matches; 2026-12-14). The tests ask for two minutes, to
//! keep them quick; `tools mirror --seconds 1200 --seeds 3` plays them all
//! through. The five other maps' ground isn't quite its own image (a
//! north-facing cliff has no blocked row and its twin has), so there a
//! match parts from its image when a unit first walks by such a cliff.
//!
//! One thing had to change in the game for any of that. A unit's tile is its
//! place rounded down, so a unit standing exactly on the line between two
//! tiles was in the eastern or southern one, and its twin, exactly on the
//! line too, in the tile that isn't the twin of that. Nothing stands on a
//! line any more (`terrain::short_of_lines`).

use std::collections::BTreeMap;

use std::fmt::Write as _;

use autorts_sim::combat::{CastTarget, Order};
use autorts_sim::game::{Game, Task};
use autorts_sim::terrain::{Pos, TILE};
use autorts_sim::world::{TICKS_PER_SECOND, Unit};

use crate::Bot;
use crate::matches::{MapChoice, Setup, step};

/// How a map's two sides are each other's image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image {
    w: i32,
    h: i32,
    west_east: bool,
    north_south: bool,
}

impl Image {
    /// A game's map's (`Map::image`).
    pub fn of(g: &Game) -> Image {
        let (west_east, north_south) = g.world.map.image();
        Image { w: g.world.map.width() as i32, h: g.world.map.height() as i32, west_east, north_south }
    }

    /// A place's twin on the other side.
    pub fn pos(&self, p: Pos) -> Pos {
        Pos::new(if self.west_east { self.w * TILE - p.x } else { p.x }, if self.north_south { self.h * TILE - p.y } else { p.y })
    }

    /// The top-left tile of the twin of a block of tiles.
    pub fn tiles(&self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
        (if self.west_east { self.w - x - w } else { x }, if self.north_south { self.h - y - h } else { y })
    }

    pub fn name(&self) -> &'static str {
        match (self.west_east, self.north_south) {
            (true, true) => "turned half way round",
            (true, false) => "mirrored west to east",
            (false, true) => "mirrored north to south",
            (false, false) => "the same both ways",
        }
    }
}

/// Where two matches that should have been the same stopped being so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub tick: u64,
    /// Whether it was there once the bots had given that tick's orders, the
    /// two matches having been the same until then: so it's a bot's doing.
    /// Otherwise the game's step made it.
    pub bots: bool,
    /// What differed at that tick, a line a thing, the first few.
    pub what: Vec<String>,
}

impl Difference {
    pub fn seconds(&self) -> f64 {
        self.tick as f64 / TICKS_PER_SECOND as f64
    }
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let when = if self.bots { ", in what the bots ordered" } else { "" };
        write!(f, "at tick {} ({:.1} s){when}:", self.tick, self.seconds())?;
        for line in &self.what {
            write!(f, "\n  {line}")?;
        }
        Ok(())
    }
}

/// One unit or building, as the checks compare it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Thing {
    /// Its number in its own match (0 where the two matches' numbers aren't
    /// the same: `with_players_exchanged`).
    id: u32,
    owner: u8,
    kind: String,
    /// A unit's place, or a building's top-left tile.
    at: (i32, i32),
    /// Where a unit's been ordered, if anywhere.
    to: Option<(i32, i32)>,
    hp: i64,
    /// A unit set aside (inside a building), or a building not yet finished.
    flag: bool,
    /// A building's ticks still to build and how much it has queued.
    more: (u32, usize),
    building: bool,
    /// The rest of what the game keeps of it, a line a part, each part its
    /// name, a colon and what it is (`inside_a_unit`, `inside_a_building`).
    /// Empty where two matches number their units differently, since much of
    /// it is other units' numbers.
    inside: String,
}

impl Thing {
    fn says(&self) -> String {
        let what = if self.building { "building" } else { "unit" };
        let to = self.to.map_or(String::new(), |t| format!(", ordered to {}, {}", t.0, t.1));
        let tile = if self.building { String::new() } else { format!(" (tile {}, {})", self.at.0.div_euclid(TILE), self.at.1.div_euclid(TILE)) };
        let number = if self.id > 0 { format!(" {}", self.id) } else { String::new() };
        format!("player {}'s {} ({what}{number}) at {}, {}{tile}{to}, health {}", self.owner, self.kind, self.at.0, self.at.1, self.hp)
    }
}

/// How one of two matches is read so that it can be set beside the other: as
/// it is, or through the map's image.
struct View {
    image: Option<Image>,
    /// Each patch's twin's number (its own, read as it is).
    nodes: Vec<usize>,
}

impl View {
    fn as_it_is(g: &Game) -> View {
        View { image: None, nodes: (0..g.nodes.len()).collect() }
    }

    fn imaged(g: &Game) -> View {
        let image = Image::of(g);
        let twin = |i: usize| {
            let n = &g.nodes[i];
            let at = image.tiles(n.rect.0, n.rect.1, n.rect.2, n.rect.3);
            g.nodes.iter().position(|m| (m.rect.0, m.rect.1) == at && m.resource == n.resource).unwrap_or(i)
        };
        View { image: Some(image), nodes: (0..g.nodes.len()).map(twin).collect() }
    }

    fn pos(&self, p: Pos) -> Pos {
        self.image.map_or(p, |i| i.pos(p))
    }

    fn tiles(&self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
        self.image.map_or((x, y), |i| i.tiles(x, y, w, h))
    }
}

/// What the game keeps of a unit that isn't its place, its order or its
/// health: a difference in any of it becomes one of those sooner or later,
/// and by then the cause is ticks back.
fn inside_a_unit(g: &Game, u: &Unit, v: &View) -> String {
    let mut s = String::new();
    let (waypoint, stuck, arrive) = u.walk();
    let _ = writeln!(s, "the place it's making for next, ticks stuck, how near it must come, speed: {:?}", (waypoint.map(|p| v.pos(p)), stuck, arrive, u.speed_percent));
    if let Some(f) = g.fighters.get(&u.id) {
        let order = match &f.order {
            Order::Move(p) => Order::Move(v.pos(*p)),
            Order::AttackMove(p) => Order::AttackMove(v.pos(*p)),
            Order::Cast { ability, target: CastTarget::Point(p) } => Order::Cast { ability: *ability, target: CastTarget::Point(v.pos(*p)) },
            o => o.clone(),
        };
        let _ = writeln!(s, "its order in a fight: {order:?}");
        let _ = writeln!(s, "its target: {:?}", f.target);
        let _ = writeln!(s, "ticks until it can attack, and use each ability: {:?}, {:?}", f.cooldowns, f.ability_cooldowns);
        let _ = writeln!(s, "its attacks under way: {:?}", f.swings);
        let _ = writeln!(s, "the ticks it last chased, and last chose or fired: {:?}", (f.chased_at, f.busy_at));
        let _ = writeln!(s, "its mana and what's on it: {:?}", (f.mana, &f.poisons, f.slow, f.weaken, f.stim, f.matrix, f.locked, f.invisible, f.morph, f.healing));
        let _ = writeln!(s, "its buffs: {:?}", (&f.buffs, f.switched_off));
    }
    let task = g.tasks.get(&u.id).map(|t| match t {
        Task::Gather { resource, node, phase } => Task::Gather { resource: *resource, node: node.map(|n| v.nodes[n]), phase: phase.clone() },
        Task::Build { kind, x, y, waited } => {
            let k = &g.building_kinds[*kind];
            let (x, y) = v.tiles(*x, *y, k.w, k.h);
            Task::Build { kind: *kind, x, y, waited: *waited }
        }
        t => t.clone(),
    });
    let _ = writeln!(s, "its task and job: {:?}, {:?}", task, g.jobs.get(&u.id));
    let _ = writeln!(s, "its place to stand at its patch: {:?}", g.spots.get(&u.id).map(|&(n, p)| (v.nodes[n], v.pos(p))));
    s
}

fn inside_a_building(b: &autorts_sim::game::Building, v: &View) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "its builder, the patch it's on, the worker inside: {:?}", (b.builder, b.node.map(|n| v.nodes[n]), b.inside));
    let _ = writeln!(s, "what it's making: {:?}", b.active);
    let _ = writeln!(s, "what it has queued: {:?}", b.queue);
    let _ = writeln!(s, "ticks until it can attack, and its target: {:?}, {:?}", b.cooldowns, b.target);
    for (i, sw) in b.swings.iter().enumerate() {
        if let Some(sw) = sw {
            let _ = writeln!(s, "weapon {i}: {:?}", (sw.started, sw.at, sw.target, v.pos(sw.aim)));
        }
    }
    s
}

/// What a match keeps that isn't a unit's or a building's: the patches, the
/// shots in the air, what each player has gathered, lost and researched, and
/// what each sees. A line a thing, as `Thing::inside`.
///
/// What each sees is the long part, and it's only worked out afresh every few
/// ticks and never by a bot's order: so it's looked at `with_sight` only, after
/// the game's step on every fourth tick. A difference in it waits three ticks
/// at most to be found.
fn the_rest(g: &Game, v: &View, with_sight: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut patches = vec![String::new(); g.nodes.len()];
    for (i, n) in g.nodes.iter().enumerate() {
        let (x, y) = v.tiles(n.rect.0, n.rect.1, n.rect.2, n.rect.3);
        patches[v.nodes[i]] = format!("the patch at tile {x}, {y} (what's left, who's on it, how many harvest, how many have picked it, its building): {:?}", (n.remaining_milli, n.occupant, n.harvesters, n.assigned, n.building));
    }
    out.extend(patches);
    for (i, s) in g.shots.iter().enumerate() {
        out.push(format!("shot {i} in the air (whose, from which source, from where, at what, aimed where, left and lands, damage): {:?}", (s.owner, s.source, s.shot, v.pos(s.from), s.target, v.pos(s.aim), s.launched, s.arrives, s.damage)));
    }
    out.push(format!("shots in the air: {}", g.shots.len()));
    for p in &g.players {
        out.push(format!("player {}'s gathered matter and energy, units lost, ticks blocked for supply, research: {:?}", p.id, (p.gathered_matter_milli, p.gathered_energy_milli, p.lost, p.supply_blocked_ticks, &p.research)));
    }
    let (w, h) = (g.world.map.width() as i32, g.world.map.height() as i32);
    for p in g.players.iter().filter(|_| with_sight) {
        // The first tile, reading the match's own way, that the player sees
        // now and its twin doesn't is found by `differing`: here a line a row.
        for y in 0..h {
            let mut row = String::with_capacity(w as usize);
            for x in 0..w {
                // The tile whose twin, read this way, is (x, y).
                let (tx, ty) = v.tiles(x, y, 1, 1);
                row.push(if g.visible(p.id, tx, ty) { '#' } else if g.explored(p.id, tx, ty) { '+' } else { '.' });
            }
            out.push(format!("what player {} sees (#) and has seen (+) of row {y}: {row}", p.id));
        }
    }
    out
}

/// Everything in a match the checks compare, with each place and player passed
/// through `place`, `block` and `player`: by id, or sorted where the two
/// matches number their units differently. With a `view` (the same reading
/// as `place` and `block`), what's inside each thing as well.
fn things(g: &Game, place: impl Fn(Pos) -> Pos, block: impl Fn(i32, i32, i32, i32) -> (i32, i32), player: impl Fn(u8) -> u8, by_id: bool, view: Option<&View>) -> BTreeMap<(u8, u32), Thing> {
    let mut all: Vec<(u32, Thing)> = Vec::new();
    for u in &g.world.units {
        let p = place(u.pos);
        all.push((
            u.id,
            Thing {
                id: u.id,
                owner: player(u.owner),
                kind: g.world.kinds[u.kind].id.clone(),
                at: (p.x, p.y),
                to: u.target().map(&place).map(|t| (t.x, t.y)),
                hp: g.fighters.get(&u.id).map_or(0, |f| f.hp),
                flag: u.hidden,
                more: (0, 0),
                building: false,
                inside: view.map_or(String::new(), |v| inside_a_unit(g, u, v)),
            },
        ));
    }
    for b in &g.buildings {
        let k = &g.building_kinds[b.kind];
        all.push((b.id, Thing { id: b.id, owner: player(b.owner), kind: k.id.clone(), at: block(b.x, b.y, k.w, k.h), to: None, hp: b.hp, flag: !b.complete, more: (b.build_ticks_left, b.queue.len()), building: true, inside: view.map_or(String::new(), |v| inside_a_building(b, v)) }));
    }
    if !by_id {
        // Each player's things in an order that doesn't go by their numbers
        // (which aren't the same in the two matches, and so aren't compared).
        for t in all.iter_mut() {
            t.1.id = 0;
        }
        all.sort_by(|a, b| a.1.cmp(&b.1));
        for (n, t) in all.iter_mut().enumerate() {
            t.0 = n as u32;
        }
    }
    all.into_iter().map(|(id, t)| ((t.building as u8, id), t)).collect()
}

/// What differs between two matches' things and players' stores, if anything.
fn differing(a: &BTreeMap<(u8, u32), Thing>, b: &BTreeMap<(u8, u32), Thing>, stores: [[(u64, u64, u32, u32); 2]; 2], names: [&str; 2]) -> Vec<String> {
    let mut out = Vec::new();
    for (p, (x, y)) in stores[0].into_iter().zip(stores[1]).enumerate() {
        if x != y {
            out.push(format!("player {}'s matter, energy and supply: {:.1}, {:.1}, {}/{} in {}, and {:.1}, {:.1}, {}/{} in {}", p + 1, x.0 as f64 / 1000.0, x.1 as f64 / 1000.0, x.2, x.3, names[0], y.0 as f64 / 1000.0, y.1 as f64 / 1000.0, y.2, y.3, names[1]));
        }
    }
    let mut unlike = 0;
    for (id, t) in a {
        match b.get(id) {
            Some(u) if u == t => {}
            Some(u) => {
                unlike += 1;
                if out.len() < 8 {
                    let mut line = format!("{}; in {}, {}", t.says(), names[1], u.says());
                    for (x, y) in t.inside.lines().zip(u.inside.lines()).filter(|(x, y)| x != y) {
                        let (part, here) = x.split_once(": ").unwrap_or(("", x));
                        let there = y.split_once(": ").map_or(y, |p| p.1);
                        let _ = write!(line, "\n      {part}: {here}; in {}, {there}", names[1]);
                    }
                    out.push(line);
                }
            }
            None => {
                unlike += 1;
                if out.len() < 8 {
                    out.push(format!("{}; {} has no such thing", t.says(), names[1]));
                }
            }
        }
    }
    for (id, u) in b {
        if !a.contains_key(id) {
            unlike += 1;
            if out.len() < 8 {
                out.push(format!("{} has no such thing; {} has {}", names[0], names[1], u.says()));
            }
        }
    }
    if unlike > 8 {
        out.push(format!("and {} more units or buildings", unlike - 8));
    }
    out
}

fn stores(g: &Game, player: impl Fn(u8) -> u8) -> [(u64, u64, u32, u32); 2] {
    let mut out = [(0, 0, 0, 0); 2];
    for p in &g.players {
        out[player(p.id) as usize - 1] = (p.matter_milli, p.energy_milli, p.supply_used2, p.supply_cap2);
    }
    out
}

/// Plays a match beside its image (each player at the other start) for so
/// many seconds of the game, and says where the two first weren't each
/// other's image: `None` if they were throughout.
///
/// Places in what's said are the match's own; the image's are given as their
/// twins in the match, so the two can be read side by side.
pub fn beside_its_image(setup: &Setup, seconds: u32) -> Result<Option<Difference>, String> {
    let (mut a, mut bots_a) = setup.start()?;
    let (mut b, mut bots_b) = Setup { map: setup.map.swapped()?, ..setup.clone() }.start()?;
    let image = Image::of(&a);
    let (va, vb) = (View::as_it_is(&a), View::imaged(&b));
    let same = |p: Pos| p;
    let block = |x: i32, y: i32, _: i32, _: i32| (x, y);
    let names = ["the match", "its image"];
    let unlike = |a: &Game, b: &Game, stepped: bool| {
        let ta = things(a, same, block, |p| p, true, Some(&va));
        let tb = things(b, |p| image.pos(p), |x, y, w, h| image.tiles(x, y, w, h), |p| p, true, Some(&vb));
        let mut what = differing(&ta, &tb, [stores(a, |p| p), stores(b, |p| p)], names);
        let with_sight = stepped && a.world.tick.is_multiple_of(4);
        let (ra, rb) = (the_rest(a, &va, with_sight), the_rest(b, &vb, with_sight));
        let mut more = 0;
        for (x, y) in ra.iter().zip(&rb).filter(|(x, y)| x != y) {
            more += 1;
            if more <= 4 {
                let (part, here) = x.split_once(": ").unwrap_or(("", x));
                let there = y.split_once(": ").map_or(y.as_str(), |p| p.1);
                what.push(format!("{part}: {here}; in {}, {there}", names[1]));
            }
        }
        if more > 4 {
            what.push(format!("and {} more such lines", more - 4));
        }
        what
    };
    let mut last: u32 = a.world.units.iter().map(|u| u.id).max().unwrap_or(0);
    for _ in 0..=seconds as u64 * TICKS_PER_SECOND as u64 {
        let mut what = unlike(&a, &b, true);
        if !what.is_empty() {
            // (A unit that's just appeared is where it was put, not where
            // it's walked to: worth knowing of one that's out of place.)
            let new: Vec<u32> = a.world.units.iter().map(|u| u.id).filter(|&id| id > last).collect();
            if !new.is_empty() {
                what.push(format!("units made in this step: {new:?}"));
            }
            return Ok(Some(Difference { tick: a.world.tick, bots: false, what }));
        }
        last = a.world.units.iter().map(|u| u.id).max().unwrap_or(last).max(last);
        if a.winner().is_some() {
            break;
        }
        // A tick is the bots' orders and then the game's step (`matches::
        // step`): looked at between the two, a difference is a bot's.
        // And what the bots say they went by (`trace`) is looked at before
        // what they ordered: it's where a difference in an order begins.
        crate::trace::listen();
        for bot in bots_a.iter_mut() {
            bot.act(&mut a);
        }
        let said_a = crate::trace::heard();
        crate::trace::listen();
        for bot in bots_b.iter_mut() {
            bot.act(&mut b);
        }
        let said_b = crate::trace::heard();
        let mut what: Vec<String> = said_a.iter().zip(&said_b).filter(|(x, y)| x != y).take(3).map(|(x, y)| format!("a bot went by something else. In {}: {x}\n      and in {}: {y}", names[0], names[1])).collect();
        if what.is_empty() && said_a.len() != said_b.len() {
            what.push(format!("a bot said {} things in {} and {} in {}", said_a.len(), names[0], said_b.len(), names[1]));
        }
        what.extend(unlike(&a, &b, false));
        if !what.is_empty() {
            return Ok(Some(Difference { tick: a.world.tick, bots: true, what }));
        }
        a.step();
        b.step();
    }
    Ok(None)
}

/// Plays a match beside the one where the two sides have each other's
/// players' numbers, each side at its own start with its own team, bot and
/// luck, and says where a side first played differently for having the other
/// number: `None` if neither did.
///
/// What's drawn for a player by its number goes with the side here: the
/// bot's own run of random numbers, and whose ticks it thinks on (`Bot::
/// think_on`). Anything else that goes by the number shows as a difference.
/// Once the two sides' units meet, the game itself takes player 1's first, so
/// only an opening can be expected to pass.
pub fn with_players_exchanged(setup: &Setup, seconds: u32) -> Result<Option<Difference>, String> {
    let (mut a, mut bots_a) = setup.start()?;
    let other = Setup {
        factions: [setup.factions[1], setup.factions[0]],
        bots: [setup.bots[1].clone(), setup.bots[0].clone()],
        custom: [setup.custom[1].clone(), setup.custom[0].clone()],
        map: setup.map.swapped()?,
        ..setup.clone()
    };
    let mut b = other.game()?;
    // (A bot's random numbers come from the seed and its player's number:
    // with both numbers' bits turned over, each side has the run it had.)
    let luck = setup.seed ^ (3 << 32);
    let mut bots_b = [Bot::new(&other.bots[0], &b, 1, luck)?, Bot::new(&other.bots[1], &b, 2, luck)?];
    bots_b[0].think_on(bots_a[1].turn());
    bots_b[1].think_on(bots_a[0].turn());
    let same = |p: Pos| p;
    let block = |x: i32, y: i32, _: i32, _: i32| (x, y);
    for _ in 0..=seconds as u64 * TICKS_PER_SECOND as u64 {
        let ta = things(&a, same, block, |p| p, false, None);
        let tb = things(&b, same, block, |p| 3 - p, false, None);
        let what = differing(&ta, &tb, [stores(&a, |p| p), stores(&b, |p| 3 - p)], ["the match", "the match with the numbers exchanged (given here with the first match's numbers)"]);
        if !what.is_empty() {
            return Ok(Some(Difference { tick: a.world.tick, bots: false, what }));
        }
        if a.winner().is_some() {
            break;
        }
        step(&mut a, &mut bots_a);
        step(&mut b, &mut bots_b);
    }
    Ok(None)
}

impl MapChoice {
    /// The map's text and its resources file's.
    pub fn texts(&self) -> Result<(String, String), String> {
        match self {
            MapChoice::Named(name) => {
                let (_, text, resources) = autorts_sim::game::MAPS.iter().find(|m| m.0 == name).ok_or_else(|| format!("no map called {name}"))?;
                Ok((text.to_string(), resources.to_string()))
            }
            MapChoice::Own { text, .. } if text.is_empty() => Err("the match's own map is missing".into()),
            MapChoice::Own { text, resources } => Ok((text.clone(), resources.clone())),
        }
    }

    /// The same map with the two starts' numbers exchanged: player 1 begins
    /// where player 2 did. It's what tells a start from a player: a side that
    /// wins more from one start on the map as drawn and from the same start
    /// on this one has the better start, and a side that wins more as the
    /// same player on both has something going by its number.
    pub fn swapped(&self) -> Result<MapChoice, String> {
        let (text, resources) = self.texts()?;
        let text = text
            .chars()
            .map(|c| match c {
                '1' => '2',
                '2' => '1',
                c => c,
            })
            .collect();
        Ok(MapChoice::Own { text, resources })
    }
}
