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
//! bot v4 at both starts is its image's for 147 seconds or more (three
//! seeds, 114 matches), and 51 of them are for five minutes. The tests ask for two
//! minutes. What parts the rest isn't traced. The five other maps' ground
//! isn't quite its own image (a north-facing cliff has no blocked row and
//! its twin has), so there a match parts from its image when a unit first
//! walks by such a cliff.
//!
//! One thing had to change in the game for any of that. A unit's tile is its
//! place rounded down, so a unit standing exactly on the line between two
//! tiles was in the eastern or southern one, and its twin, exactly on the
//! line too, in the tile that isn't the twin of that. Nothing stands on a
//! line any more (`terrain::short_of_lines`).

use std::collections::BTreeMap;

use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, TILE};
use autorts_sim::world::TICKS_PER_SECOND;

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
        write!(f, "at tick {} ({:.1} s):", self.tick, self.seconds())?;
        for line in &self.what {
            write!(f, "\n  {line}")?;
        }
        Ok(())
    }
}

/// One unit or building, as the checks compare it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Thing {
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
}

impl Thing {
    fn says(&self) -> String {
        let what = if self.building { "building" } else { "unit" };
        let to = self.to.map_or(String::new(), |t| format!(", ordered to {}, {}", t.0, t.1));
        let tile = if self.building { String::new() } else { format!(" (tile {}, {})", self.at.0.div_euclid(TILE), self.at.1.div_euclid(TILE)) };
        format!("player {}'s {} ({what}) at {}, {}{tile}{to}, health {}", self.owner, self.kind, self.at.0, self.at.1, self.hp)
    }
}

/// Everything in a match the checks compare, with each place and player passed
/// through `place`, `block` and `player`: by id, or sorted where the two
/// matches number their units differently.
fn things(g: &Game, place: impl Fn(Pos) -> Pos, block: impl Fn(i32, i32, i32, i32) -> (i32, i32), player: impl Fn(u8) -> u8, by_id: bool) -> BTreeMap<(u8, u32), Thing> {
    let mut all: Vec<(u32, Thing)> = Vec::new();
    for u in &g.world.units {
        let p = place(u.pos);
        all.push((
            u.id,
            Thing {
                owner: player(u.owner),
                kind: g.world.kinds[u.kind].id.clone(),
                at: (p.x, p.y),
                to: u.target().map(&place).map(|t| (t.x, t.y)),
                hp: g.fighters.get(&u.id).map_or(0, |f| f.hp),
                flag: u.hidden,
                more: (0, 0),
                building: false,
            },
        ));
    }
    for b in &g.buildings {
        let k = &g.building_kinds[b.kind];
        all.push((b.id, Thing { owner: player(b.owner), kind: k.id.clone(), at: block(b.x, b.y, k.w, k.h), to: None, hp: b.hp, flag: !b.complete, more: (b.build_ticks_left, b.queue.len()), building: true }));
    }
    if !by_id {
        // Each player's things in an order that doesn't go by their numbers.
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
                    out.push(format!("{}; in {}, {}", t.says(), names[1], u.says()));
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
    let same = |p: Pos| p;
    let block = |x: i32, y: i32, _: i32, _: i32| (x, y);
    for _ in 0..=seconds as u64 * TICKS_PER_SECOND as u64 {
        let ta = things(&a, same, block, |p| p, true);
        let tb = things(&b, |p| image.pos(p), |x, y, w, h| image.tiles(x, y, w, h), |p| p, true);
        let what = differing(&ta, &tb, [stores(&a, |p| p), stores(&b, |p| p)], ["the match", "its image"]);
        if !what.is_empty() {
            return Ok(Some(Difference { tick: a.world.tick, what }));
        }
        if a.winner().is_some() {
            break;
        }
        step(&mut a, &mut bots_a);
        step(&mut b, &mut bots_b);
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
        let ta = things(&a, same, block, |p| p, false);
        let tb = things(&b, same, block, |p| 3 - p, false);
        let what = differing(&ta, &tb, [stores(&a, |p| p), stores(&b, |p| 3 - p)], ["the match", "the match with the numbers exchanged (given here with the first match's numbers)"]);
        if !what.is_empty() {
            return Ok(Some(Difference { tick: a.world.tick, what }));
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
