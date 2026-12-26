//! Scripted fights on a flat, open field, for checking combat against Brood War.
//! Player 1 is Terran and player 2 is Zerg. No upgrades, and no micro: each side
//! attack-moves at the other.

use crate::data::{RULES_TOML, Rules};
use crate::test_factions::{TERRAN_TOML, ZERG_TOML};
use crate::data::Faction;
use crate::game::{Game, MapResources};
use crate::map::Map;
use crate::terrain::{Pos, SUB, TILE};
use crate::world::TICKS_PER_SECOND;

/// A flat field of low ground, with no starting units or buildings.
pub fn flat_game(w: usize, h: usize) -> Game {
    let row = ".".repeat(w);
    game_on(&vec![row; h].join("\n"))
}

/// A game on a map given as text, with no resources.
pub fn game_on(text: &str) -> Game {
    game_drawn_as(text, &[])
}

/// A game on a map given as text, with no resources, with some unit kinds drawn as other
/// sprites: (unit id, sprite). A sprite brings its circle and its attacks' timing with it.
pub fn game_drawn_as(text: &str, sprites: &[(&str, &str)]) -> Game {
    let factions: Vec<Faction> = [TERRAN_TOML, ZERG_TOML]
        .iter()
        .map(|t| {
            let mut f = Faction::parse(t).unwrap();
            for u in &mut f.units {
                if let Some((_, s)) = sprites.iter().find(|(id, _)| *id == u.id) {
                    u.sprite = s.to_string();
                }
            }
            f
        })
        .collect();
    let mut g = Game::new(
        Map::parse(text).unwrap(),
        MapResources { matter_per_patch: 0, energy_per_node: 0 },
        Rules::parse(RULES_TOML).unwrap(),
        factions,
        &[0, 1],
    );
    // Plenty of supply, so nothing is held up by it.
    for p in g.players.iter_mut() {
        p.supply_cap2 = 400;
    }
    g
}

/// A flat field with the Terran and Zerg factions changed first, for trying out a unit with
/// another ability or attack.
pub fn game_changed(w: usize, h: usize, change: impl Fn(&mut Faction)) -> Game {
    let mut factions: Vec<Faction> = [TERRAN_TOML, ZERG_TOML].iter().map(|t| Faction::parse(t).unwrap()).collect();
    factions.iter_mut().for_each(change);
    FieldLike { rules: Rules::parse(RULES_TOML).unwrap(), factions, players: vec![0, 1] }.make(w, h)
}

/// A flat field with the same factions, rules and players as another game, so
/// its unit kinds have the same numbers. For trying a fight out.
pub fn field_like(g: &Game, w: usize, h: usize) -> Game {
    FieldLike::of(g).make(w, h)
}

/// What such a field is made from: the other game's factions, rules and
/// players. Taken from that game in one place, and made into the field in
/// another: on another thread, say.
pub struct FieldLike {
    rules: Rules,
    factions: Vec<Faction>,
    players: Vec<usize>,
}

impl FieldLike {
    pub fn of(g: &Game) -> FieldLike {
        FieldLike { rules: g.rules.clone(), factions: g.factions.clone(), players: g.players.iter().map(|p| p.faction).collect() }
    }

    pub fn make(self, w: usize, h: usize) -> Game {
        let row = ".".repeat(w);
        let mut field = Game::new(Map::parse(&vec![row; h].join("\n")).unwrap(), MapResources { matter_per_patch: 0, energy_per_node: 0 }, self.rules, self.factions, &self.players);
        for p in field.players.iter_mut() {
            p.supply_cap2 = 400;
        }
        field
    }
}

/// Puts `count` units of a kind, by its number, in a square block centred on a tile.
pub fn place_kind(g: &mut Game, owner: u8, k: usize, count: u32, center: (i32, i32)) -> Vec<u32> {
    let step = 2 * g.world.kinds[k].radius + 2 * SUB;
    let side = (count as f64).sqrt().ceil() as i32;
    let c = Pos::tile_center(center.0, center.1);
    (0..count as i32)
        .map(|i| {
            let (col, row) = (i % side, i / side);
            let p = Pos::new(c.x + (col * 2 - (side - 1)) * step / 2, c.y + (row * 2 - (side - 1)) * step / 2);
            g.spawn_unit(owner, k, p)
        })
        .collect()
}

/// Puts `count` units of a kind in a square block centred on a tile, a little
/// apart. Returns their ids.
pub fn place(g: &mut Game, owner: u8, kind: &str, count: u32, center: (i32, i32)) -> Vec<u32> {
    let k = g.world.kind_index(kind).unwrap_or_else(|| panic!("no unit kind {kind}"));
    place_kind(g, owner, k, count, center)
}

/// Who's left after a fight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// For each side, the unit kinds left and how many of each.
    pub left: [Vec<(String, usize)>; 2],
    pub seconds: u32,
}

impl Outcome {
    pub fn count(&self, side: usize) -> usize {
        self.left[side].iter().map(|(_, n)| n).sum()
    }

    /// 1 or 2 for the side with units left, if only one has.
    pub fn winner(&self) -> Option<u8> {
        match (self.count(0) > 0, self.count(1) > 0) {
            (true, false) => Some(1),
            (false, true) => Some(2),
            _ => None,
        }
    }
}

/// Runs until one side has no units that can fight (or none at all), or for
/// `max_seconds`.
pub fn run(g: &mut Game, max_seconds: u32) -> Outcome {
    let fighting = |g: &Game, p: u8| {
        g.world.units.iter().filter(|u| u.owner == p).any(|u| {
            let ck = &g.combat_kinds[u.kind];
            !ck.attacks.is_empty() || ck.abilities.iter().any(|a| matches!(a.rules, crate::combat::AbilityRules::Transform { .. }))
        })
    };
    let mut t = 0;
    while t < max_seconds * TICKS_PER_SECOND && fighting(g, 1) && fighting(g, 2) {
        g.step();
        t += 1;
    }
    let left = [1u8, 2].map(|p| {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for u in g.world.units.iter().filter(|u| u.owner == p) {
            let id = g.world.kinds[u.kind].id.clone();
            match counts.iter_mut().find(|c| c.0 == id) {
                Some(c) => c.1 += 1,
                None => counts.push((id, 1)),
            }
        }
        counts
    });
    Outcome { left, seconds: t / TICKS_PER_SECOND }
}

/// The two blocks attack-move at each other.
fn charge(g: &mut Game, a: &[u32], b: &[u32], a_at: (i32, i32), b_at: (i32, i32)) {
    g.order_attack_move(a, Pos::tile_center(b_at.0, b_at.1));
    g.order_attack_move(b, Pos::tile_center(a_at.0, a_at.1));
}

/// The stage 4 fights, by name, as written down in FIRST_PLAYABLE.md.
pub const FIGHTS: [&str; 6] = [
    "12 Marines vs 12 Zerglings",
    "3 sieged Siege Tanks vs 10 Hydralisks",
    "3 Siege Tanks (tank mode) vs 10 Hydralisks",
    "9 Mutalisks vs 3 Valkyries",
    "1 burrowed Lurker vs 8 Marines, no detection",
    "1 burrowed Lurker vs 8 Marines and a Science Vessel",
];

/// Sets up and runs one of the stage 4 fights.
pub fn fight(n: usize) -> Outcome {
    let mut g = fight_game(n).unwrap_or_else(|| panic!("no fight {n}"));
    run(&mut g, 120)
}

/// The middle of the fights' field, in world pixels.
pub fn fight_center() -> (i32, i32) {
    (26 * 32 + 16, 20 * 32 + 16)
}

/// One of the stage 4 fights, set up and given its orders, ready to run.
pub fn fight_game(n: usize) -> Option<Game> {
    let mut g = flat_game(64, 40);
    let (west, east) = ((20, 20), (32, 20));
    match n {
        0 => {
            let m = place(&mut g, 1, "marine", 12, west);
            let z = place(&mut g, 2, "zergling", 12, east);
            charge(&mut g, &m, &z, west, east);
        }
        1 | 2 => {
            let tank = if n == 1 { "siege_tank_sieged" } else { "siege_tank" };
            let far = (west.0 + 14, west.1);
            let t = place(&mut g, 1, tank, 3, west);
            let h = place(&mut g, 2, "hydralisk", 10, far);
            charge(&mut g, &t, &h, west, far);
        }
        3 => {
            let m = place(&mut g, 2, "mutalisk", 9, east);
            let v = place(&mut g, 1, "valkyrie", 3, west);
            charge(&mut g, &v, &m, west, east);
        }
        4 | 5 => {
            let l = place(&mut g, 2, "lurker_burrowed", 1, east);
            g.cast(l[0], "Burrowed", crate::combat::CastTarget::Myself).unwrap();
            let mut m = place(&mut g, 1, "marine", 8, west);
            if n == 5 {
                m.extend(place(&mut g, 1, "science_vessel", 1, (west.0 - 2, west.1)));
            }
            g.order_attack_move(&m, Pos::tile_center(east.0, east.1));
            let _ = l;
        }
        _ => return None,
    }
    Some(g)
}

/// Which units `dinosaur_game` draws as which dinosaur: the Marines as ostriches (their wing
/// bursts), the Zerglings as raptors (their katanas), the Hydralisks as raptors too (their eye
/// beams) and the Guardians as pterosaurs (their paired eye bolts).
pub const DINOSAURS: [(&str, &str); 4] = [("marine", "ostrich"), ("zergling", "raptor"), ("hydralisk", "raptor"), ("guardian", "pterosaur_air")];

/// The dinosaurs in a fight, to see their art in a match (2026-12-12): 16 Marines against 4
/// Zerglings, 3 Hydralisks and 2 Guardians, drawn as `DINOSAURS` has them, attack-moving
/// at each other. Every kind dies in it: the Marines win in about 13 seconds, 5 of them left.
pub fn dinosaur_game() -> Game {
    let mut g = game_drawn_as(&vec![".".repeat(64); 40].join("\n"), &DINOSAURS);
    let (west, east) = ((20, 20), (32, 20));
    let m = place(&mut g, 1, "marine", 16, west);
    let mut z = place(&mut g, 2, "zergling", 4, (east.0, east.1 - 3));
    z.extend(place(&mut g, 2, "hydralisk", 3, east));
    z.extend(place(&mut g, 2, "guardian", 2, (east.0 + 3, east.1 + 3)));
    charge(&mut g, &m, &z, west, east);
    g
}

/// A unit's distance from a point, in tiles (for tests).
pub fn tiles_between(a: Pos, b: Pos) -> f64 {
    a.dist(b) as f64 / TILE as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marine_kills_a_zergling_that_stands_still() {
        let mut g = flat_game(20, 10);
        let m = place(&mut g, 1, "marine", 1, (5, 5));
        let z = place(&mut g, 2, "zergling", 1, (8, 5));
        g.order_hold(&z);
        g.order_attack(&m, crate::combat::Target::Unit(z[0]));
        let out = run(&mut g, 30);
        assert_eq!(out.winner(), Some(1));
        // 35 health, 6 a shot every 0.63 s: 6 shots, about 3.2 s.
        assert!(out.seconds <= 4, "took {} s", out.seconds);
    }

    /// The predictions in FIRST_PLAYABLE.md, written before the combat code. The
    /// first fight missed its prediction (it wasn't close); that's recorded there,
    /// and here it's only checked that the Marines win. Fight 5's changed with
    /// Henry's invisibility rule.
    #[test]
    fn the_stage_4_fights_come_out_as_predicted() {
        let o: Vec<Outcome> = (0..FIGHTS.len()).map(fight).collect();
        // Fight 1 turned with attack timing from the art (2026-12-10): a Marine (the 1x1
        // beetle) throws its stone at frame 5 of its slingshot and it flies, about 0.65 s
        // from starting to landing, where a Zergling's strike lands in under 0.2 s. The
        // Zerglings won. With each unit's circle its sprite's (2026-12-11), wider for the
        // Zergling (9 px from 8), fewer reach a Marine at once, and the Marines win again.
        assert_eq!(o[0].winner(), Some(1), "1: {o:?}", o = o[0]);
        assert!(o[1].winner() == Some(1) && o[1].count(0) >= 2, "2: {:?}", o[1]);
        assert!(o[2].winner() == Some(2) && o[2].count(1) >= 6, "3: {:?}", o[2]);
        // The new 1x1 wingbeats reduced the Mutalisks' radius from 18 px to 17 px.
        // The Valkyries win again, within the original prediction of 1 to 3 survivors.
        // It's a near thing, and which side has it turns on where the Mutalisks
        // start, to the tile. So it's had from the 49 places within three tiles of
        // theirs: the Valkyries win 30 of them, with 1.5 left on average. (As
        // placed, the Valkyries won with 2 left until a unit's neighbours were
        // pushed apart in the order made, 2026-12-13, and the Mutalisks win with 2
        // since; from the 49 places it was 28 before and 30 after.)
        let (mut won, mut left) = (0, 0);
        for dx in -3..=3 {
            for dy in -3..=3 {
                let mut g = flat_game(64, 40);
                let (west, east) = ((20, 20), (32 + dx, 20 + dy));
                let m = place(&mut g, 2, "mutalisk", 9, east);
                let v = place(&mut g, 1, "valkyrie", 3, west);
                charge(&mut g, &v, &m, west, east);
                let out = run(&mut g, 120);
                if out.winner() == Some(1) {
                    won += 1;
                    left += out.count(0);
                }
            }
        }
        assert!((25..=40).contains(&won) && (won..=won * 3).contains(&left), "4: the Valkyries won from {won} places of 49, with {left} left in all; as placed, {:?}", o[3]);
        // Fight 5's prediction was made under Brood War's rules, where a burrowed
        // Lurker stays hidden while it attacks. Under Henry's rule (2026-12-05),
        // attacking breaks invisibility, so the Marines see it and win.
        assert!(o[4].winner() == Some(1), "5: {:?}", o[4]);
        assert!(o[5].winner() == Some(1) && o[5].left[0].iter().find(|(k, _)| k == "marine").map_or(0, |c| c.1) >= 5, "6: {:?}", o[5]);
    }

    /// Who won fights between two equal groups of Zerglings charging each other on
    /// an open field: the side whose units were made first (player 1's, always),
    /// and the other. Each fight is had twice, with player 1 on the west and then
    /// on the east, so nothing but being made first tells the two sides apart.
    ///
    /// Each fight begins at a tick of its own. Which way round different
    /// players' units are pushed apart is drawn from the tick (`World::
    /// separate`), and a fight that's exactly its own image stays so until
    /// that draw tells the sides apart. Begun at the same tick, every fight
    /// here had the same run of draws as the two sides met, and they all leaned
    /// the way that run happened to: 3,000 fights at sixteen a side went 1,637
    /// to 1,359 to the side made first with the draw as it is, and 1,413 to
    /// 1,565 with it taken from other bits of the same number. From ticks of
    /// their own, 1,510 to 1,472. (It showed on 2026-12-13, when nothing was
    /// let stand exactly on the line between two tiles any more,
    /// `terrain::short_of_lines`: until then a fight stopped being its own
    /// image sooner, at the first unit to come to rest on a line.)
    fn even_fights(a_side: u32, fights: u64) -> [i32; 2] {
        let like = flat_game(2, 2);
        let zergling = like.world.kind_index("zergling").unwrap();
        let mut won = [0; 2];
        for trial in 0..fights {
            let mut rng = crate::rng::Rng::new(trial * 977 + 5);
            let west = (14 + rng.below(4) as i32, 16 + rng.below(9) as i32);
            let east = (33 + rng.below(4) as i32, 16 + rng.below(9) as i32);
            for (first_at, second_at) in [(west, east), (east, west)] {
                let mut g = FieldLike::of(&like).make(64, 40);
                let a = place_kind(&mut g, 1, zergling, a_side, first_at);
                let b = place_kind(&mut g, 2, zergling, a_side, second_at);
                g.world.tick = rng.below(100_000);
                charge(&mut g, &a, &b, first_at, second_at);
                if let Some(winner) = run(&mut g, 90).winner() {
                    won[winner as usize - 1] += 1;
                }
            }
        }
        won
    }

    /// Being made first mustn't win a fight. It did: units that overlap were pushed
    /// apart in one pass in the order they were made, and the side made first won
    /// 352 of these fights to 142 at two a side and 389 to 208 at sixteen. (With
    /// different players' units pushed apart after each player's own: 234 to 256,
    /// and 299 to 298. Chance alone is worth about 35 either way. Each begun at a
    /// tick of its own, as they are since 2026-12-13: see `even_fights`.)
    #[test]
    fn an_even_fight_doesnt_go_to_the_side_made_first() {
        for a_side in [2, 16] {
            let won = even_fights(a_side, 300);
            println!("{a_side} Zerglings a side: the side made first won {} and the other {}", won[0], won[1]);
            assert!((won[0] - won[1]).abs() <= 100, "{a_side} Zerglings a side: the side made first won {} and the other {}", won[0], won[1]);
        }
    }
    /// A fight mustn't depend on which way it faces. Two blocks of twelve, one the
    /// other turned half way round, charge each other along four lines. Such a
    /// fight is its own image turned half way round, so it has to end with as
    /// many left on one side as on the other, and with both blocks made in the
    /// same order it does: with nobody. It didn't. A unit was pushed apart from
    /// its neighbours cell by cell, the north-western ones first, and of 200
    /// such fights between Zerglings the western block won 150 and the eastern
    /// 45; between Marines 70 and 130. (Twelve a side so that both sides look
    /// about them on the same ticks.)
    ///
    /// The last four kinds are drawn as the 2x2 beetle, whose shot is drawn
    /// leaving sooner facing north than facing south. While the game timed an
    /// attack by the facing as drawn, that told: of 100 such fights along each
    /// line, Hydralisks went to the eastern block 76 times and never to the
    /// western, and Vultures to the western block every time. An attack is timed
    /// the same whichever way its unit faces now (`art::TIMED`; Henry,
    /// 2026-12-13: "the shot timing shouldn't depend on facing"), and they draw
    /// like the rest.
    #[test]
    fn a_fight_turned_half_way_round_comes_out_the_same() {
        let like = flat_game(2, 2);
        for kind in ["marine", "zergling", "firebat", "goliath", "hydralisk", "vulture", "wraith", "battlecruiser"] {
            let k = like.world.kind_index(kind).unwrap();
            let step = 2 * like.world.kinds[k].radius + 2 * SUB;
            for (line, dir) in [("west against east", (1, 0)), ("north against south", (0, 1)), ("north-west against south-east", (1, 1)), ("south-west against north-east", (1, -1))] {
                for trial in 0..4 {
                    let mut rng = crate::rng::Rng::new(trial * 977 + 5);
                    // The middle of the fight, and how far from it each block starts.
                    let mid = (30 + rng.below(5) as i32, 30 + rng.below(5) as i32);
                    let far = 7 + rng.below(4) as i32;
                    let far = if dir.0 != 0 && dir.1 != 0 { far * 5 / 7 } else { far };
                    let low = (mid.0 - dir.0 * far, mid.1 - dir.1 * far);
                    let high = (mid.0 + dir.0 * far, mid.1 + dir.1 * far);
                    for low_first in [true, false] {
                        let mut g = FieldLike::of(&like).make(64, 64);
                        // Four by three about a tile's middle: as it is, or turned half way round.
                        let block = |g: &mut Game, owner: u8, at: (i32, i32), turn: i32| -> Vec<u32> {
                            let c = Pos::tile_center(at.0, at.1);
                            (0..12).map(|i| g.spawn_unit(owner, k, Pos::new(c.x + turn * (i % 4 * 2 - 3) * step / 2, c.y + turn * (i / 4 * 2 - 2) * step / 2))).collect()
                        };
                        let (first, second) = if low_first { ((low, 1), (high, -1)) } else { ((high, -1), (low, 1)) };
                        let a = block(&mut g, 1, first.0, first.1);
                        let b = block(&mut g, 2, second.0, second.1);
                        charge(&mut g, &a, &b, first.0, second.0);
                        // (Twelve Battlecruisers a side take up to 110 seconds over it.)
                        let out = run(&mut g, 150);
                        assert_eq!(out.count(0), out.count(1), "{kind}, {line}, place {trial}, the {} block made first: {} left against {}", if low_first { "first-named" } else { "second-named" }, out.count(0), out.count(1));
                        assert!(out.seconds < 150, "{kind}, {line}: they fought");
                    }
                }
            }
        }
    }
}
