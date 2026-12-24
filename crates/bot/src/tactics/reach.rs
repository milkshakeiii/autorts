//! What a unit does about an enemy it can't get at (from level 5).
//!
//! The game has a fighter go for the nearest enemy that fights, before any building, whatever's
//! in the way: one in a gap that's too narrow for it, or up a cliff, or over water. It walks as
//! near as it can and stands there for as long as that enemy's in sight. (Forty stood beside
//! what was left of an enemy's base for eighteen minutes, until the match ran out of time, for
//! one unit in the gap between two buildings: 2026-12-23.)
//!
//! So one that can't be got at isn't gone for. Who's after one strikes the nearest thing that
//! it can get at instead, another enemy or a building: for an enemy that's walled in, a building
//! beside it.
//!
//! (Those with no room to get at something for others of their side are left as they are. Sending
//! them on to the next building did no good when it was tried: nearly all were big ones that
//! fight hand to hand, whose walk the game then ended short of any wall. It walks them right up
//! to it now, each to a place of its own, till there's no more room round it: 2026-12-23.)

use super::*;
use autorts_sim::game::dist_to_rect;

/// How far off something else to strike may be, in tiles.
const NEARBY: i64 = 12;

/// What's been worked out this round about who can get at what, for the rest of it: for a target,
/// a kind of unit, and the stretch of ground it stands on.
#[derive(Default)]
pub(super) struct Reaches(BTreeMap<(Target, usize, u32), bool>);

/// What a unit's after just now, whether it was told to or chose it by itself.
fn after(f: &Fighter) -> Option<Target> {
    match f.order {
        Order::Attack(t) => Some(t),
        Order::Move(_) | Order::Cast { .. } => None,
        _ => f.target,
    }
}

/// The stretch of the map a target takes up: a unit's middle, or the whole of a building.
fn plot(g: &Game, t: Target) -> Option<(i32, i32, i32, i32)> {
    match t {
        Target::Unit(id) => g.world.unit(id).map(|u| (u.pos.x, u.pos.y, 0, 0)),
        Target::Building(id) => g.building(id).map(|b| (b.x * TILE, b.y * TILE, g.building_kinds[b.kind].w * TILE, g.building_kinds[b.kind].h * TILE)),
    }
}

impl Reaches {
    /// Whether a unit could strike something from anywhere on the ground that it stands on.
    pub(super) fn gets_at(&mut self, g: &Game, me: u8, m: &Me, t: Target) -> bool {
        let layer = &g.world.layers[g.world.kinds[m.kind].layer];
        let (x, y) = m.pos.tile();
        // (One that's standing where it couldn't have walked can't be asked about.)
        let Some(ground) = layer.ground(x, y) else { return true };
        *self.0.entry((t, m.kind, ground)).or_insert_with(|| {
            let Some((x0, y0, w, h)) = plot(g, t) else { return false };
            let (wide, flies) = match t {
                Target::Unit(id) => g.world.unit(id).map_or((0, false), |u| (g.world.kinds[u.kind].radius as i64, g.combat_kinds[u.kind].flies)),
                Target::Building(_) => (0, false),
            };
            let Some(range) = g.combat_kinds[m.kind].attacks.iter().filter(|a| a.hits(flies)).map(|a| g.attack_range(me, m.kind, a)).max() else { return false };
            // (One a tile wide or more has the ground it stands on end that much short of a
            // building: it's taken to get at one that it can stand right up against.)
            let kind = &g.world.kinds[m.kind];
            let against = if matches!(t, Target::Building(_)) && !kind.flies() { (kind.clearance() * TILE + TILE / 4) as i64 } else { 0 };
            let reach = (range + m.radius + wide).max(against);
            let out = (reach / T) as i32 + 1;
            (y0.div_euclid(TILE) - out..=(y0 + h).div_euclid(TILE) + out).any(|y| {
                (x0.div_euclid(TILE) - out..=(x0 + w).div_euclid(TILE) + out).any(|x| {
                    // (From the nearest point of the tile to the target's nearest.)
                    let dx = (x0 - (x + 1) * TILE).max(x * TILE - (x0 + w)).max(0) as i64;
                    let dy = (y0 - (y + 1) * TILE).max(y * TILE - (y0 + h)).max(0) as i64;
                    dx * dx + dy * dy < reach * reach && layer.ground(x, y) == Some(ground)
                })
            })
        })
    }
}

impl Tactics {
    /// Has a unit that's after something it can't get at strike the nearest thing that it can,
    /// nearest to it and to that both; or, where there's nothing, go on with the army, if it was
    /// told to strike it. (It'd stand there after the rest had gone.) Says whether it did.
    pub(super) fn strikes_instead(&self, g: &mut Game, intel: &Intel, m: &Me, f: &Fighter, near: &Near, buildings: &[(u32, Pos)], reaches: &mut Reaches) -> bool {
        let me = self.me;
        let Some(was_after) = after(f).filter(|t| !reaches.gets_at(g, me, m, *t)) else { return false };
        let Some((x, y, w, h)) = plot(g, was_after) else { return false };
        let there = Pos::new(x + w / 2, y + h / 2);
        let hurts = |defenses: [i64; 3], flies: bool| g.combat_kinds[m.kind].attacks.iter().any(|a| a.hits(flies) && defenses[type_index(a.kind)] < 1000);
        let units = near.within(m.pos, NEARBY * T).into_iter().map(|i| (Target::Unit(intel.seen[i].id), intel.seen[i].pos));
        let mut others: Vec<(i64, (i64, i64), Target)> = units
            .chain(buildings.iter().map(|b| (Target::Building(b.0), b.1)))
            .filter(|(t, _)| match t {
                Target::Unit(id) => g.world.unit(*id).is_some_and(|u| hurts(g.unit_defenses(*id, u.owner, u.kind), g.combat_kinds[u.kind].flies)),
                Target::Building(id) => g.building(*id).is_some_and(|b| hurts(g.building_combat[b.kind].defenses, false)),
            })
            .filter_map(|(t, at)| {
                let plot = plot(g, t)?;
                let off = dist_to_rect(m.pos, plot);
                (off < NEARBY * T).then(|| (off + dist_to_rect(there, plot), intel.frame.key(at), t))
            })
            .collect();
        others.sort();
        if let Some(o) = others.iter().find(|o| reaches.gets_at(g, me, m, o.2)) {
            g.order_attack(&[m.id], o.2);
        } else if f.order == Order::Attack(was_after) {
            order_to(g, (self.level, self.home), &[m.id], self.goal(m.id), true);
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;
    use autorts_sim::cards;

    /// A fight between two sides with the same units and the same of the enemy's buildings to
    /// strike, each other's image.
    struct Field<F> {
        g: Game,
        bots: [crate::Bot; 2],
        twin: F,
        ids: [Vec<u32>; 2],
        /// What each side's to strike, in the same order.
        buildings: [Vec<u32>; 2],
        /// How much each of those has lost.
        lost: [Vec<i64>; 2],
        /// Where they stand, as the first side has it.
        at: Pos,
    }

    /// Puts up depots in the open before each side, the enemy's or its own, with their corners so
    /// many tiles from a tile there, and so many units of a kind seven tiles short of it.
    fn field(map: &str, depots: &[(i32, i32)], own: bool, unit: &str, many: i32) -> Field<impl Fn(Pos) -> Pos + Copy> {
        let (mut g, bots, twin) = begun(map, [0, 0]);
        let depot = g.building_kinds.iter().position(|b| b.name == "Supply Depot").unwrap();
        let (w, h) = (g.building_kinds[depot].w, g.building_kinds[depot].h);
        // (A plot's twin: the corner of it that's nearest the map's.)
        let plots = |c: (i32, i32)| -> [Vec<(i32, i32)>; 2] {
            let mine: Vec<(i32, i32)> = depots.iter().map(|d| (c.0 + d.0, c.1 + d.1)).collect();
            let theirs = mine.iter().map(|p| {
                let (a, b) = (twin(Pos::new(p.0 * TILE, p.1 * TILE)), twin(Pos::new((p.0 + w) * TILE, (p.1 + h) * TILE)));
                (a.x.min(b.x) / TILE, a.y.min(b.y) / TILE)
            });
            [mine.clone(), theirs.collect()]
        };
        let owner = |i: usize| if own { i as u8 + 1 } else { 2 - i as u8 };
        let home = bots[0].intel.home;
        let k = kind(&g, unit);
        let layer = &g.world.layers[g.world.kinds[k].layer];
        let open = |p: Pos| layer.open(p.tile().0, p.tile().1);
        // (The spot nearest home that has room for it, well away from its twin.)
        let (across, down) = (g.world.map.width() as i32, g.world.map.height() as i32);
        let mut spots: Vec<Pos> = (0..down).flat_map(|y| (0..across).map(move |x| Pos::tile_center(x, y))).filter(|p| p.dist(home) > 14 * T && p.dist(twin(*p)) > 30 * T).collect();
        spots.sort_by_key(|p| (p.dist(home), p.y, p.x));
        let (at, stand) = spots
            .into_iter()
            .map(|at| (at, off(at, home, 7, 0)))
            .find(|(at, stand)| {
                let all = plots(at.tile());
                let clear = |p: Pos| (-5..=5).all(|y| (-5..=5).all(|x| open(Pos::new(p.x + x * TILE, p.y + y * TILE))));
                clear(*at) && clear(*stand) && (0..2).all(|i| all[i].iter().all(|p| g.can_place(owner(i), depot, p.0, p.1)))
            })
            .expect("room for it");
        let all = plots(at.tile());
        let buildings = [0, 1].map(|i| all[i].iter().map(|p| g.add_building(depot, owner(i), p.0, p.1, true)).collect());
        // (The game has a unit look for a target every sixth tick, by its number: so that twins
        // look together, there are six of them to a row, and one side's come after the other's.)
        assert_eq!(many % 6, 0);
        let row = |n: i32| Pos::new(stand.x + (n % 6 - 3) * TILE / 2 + 11, stand.y + (n / 6 - many / 12) * TILE / 2 + 7);
        let ids = [0, 1].map(|i| (0..many).map(|n| g.spawn_unit(i + 1, k, if i == 0 { row(n) } else { twin(row(n)) })).collect());
        let lost = [0, 1].map(|_| vec![0; depots.len()]);
        Field { g, bots, twin, ids, buildings, lost, at }
    }

    impl<F: Fn(Pos) -> Pos + Copy> Field<F> {
        /// Plays on for so many seconds with nothing but the small decisions, the army told to
        /// go for a place.
        fn play(&mut self, seconds: u32, to: Pos, advises: bool) {
            for n in 0..seconds * TICKS_PER_SECOND {
                if n.is_multiple_of(MICRO_EVERY as u32) {
                    each_looks(&mut self.g, &mut self.bots);
                    for (i, b) in self.bots.iter_mut().enumerate() {
                        let t = b.tactics.as_mut().unwrap();
                        t.advises = advises;
                        t.mode = Mode::Attack;
                        t.army = self.ids[i].iter().copied().collect();
                        t.objective = if i == 0 { to } else { (self.twin)(to) };
                        t.micro(&mut self.g, &b.intel);
                    }
                }
                self.g.step();
                // (They're as good as new again each tick, so that they stay up.)
                for (b, lost) in self.buildings.iter().flatten().zip(self.lost.iter_mut().flatten()) {
                    let b = self.g.buildings.iter_mut().find(|x| x.id == *b).unwrap();
                    let full = self.g.building_kinds[b.kind].hp;
                    *lost += full - b.hp;
                    b.hp = full;
                }
            }
        }

        /// How many of each side's are told to strike each of the buildings.
        fn told(&self) -> [Vec<usize>; 2] {
            let told = |id: u32, b: u32| self.g.fighter(id).is_some_and(|f| f.order == Order::Attack(Target::Building(b)));
            [0, 1].map(|i| self.buildings[i].iter().map(|b| self.ids[i].iter().filter(|id| told(**id, *b)).count()).collect())
        }
    }

    /// Four depots with one tile between them that's shut in all round.
    const RING: [(i32, i32); 4] = [(0, -2), (-3, -1), (-2, 1), (1, 0)];

    /// Puts an enemy that does no harm in the middle of a ring, before each side.
    fn walled_in<F: Fn(Pos) -> Pos + Copy>(f: &mut Field<F>) -> [u32; 2] {
        let medic = kind(&f.g, "medic");
        [f.g.spawn_unit(2, medic, f.at), f.g.spawn_unit(1, medic, (f.twin)(f.at))]
    }

    /// With an enemy walled in where they can't get at it, those who fight hand to hand strike
    /// the walls, and don't stand beside them; from both ends of the map alike, and for a
    /// person's side as well.
    #[test]
    fn those_who_cant_get_at_an_enemy_strike_what_walls_it_in() {
        for map in EVEN {
            for advises in [true, false] {
                let mut f = field(map, &RING, false, "zergling", 12);
                let medics = walled_in(&mut f);
                for i in 0..2 {
                    f.g.order_attack(&f.ids[i], Target::Unit(medics[i]));
                }
                let past = off(f.at, f.bots[0].intel.enemy_home, 5, 0);
                f.play(5, past, advises);
                let told = f.told();
                // (The rest strike one by themselves.)
                assert!(told[0].iter().sum::<usize>() >= 6, "{map}: {told:?}");
                assert_eq!(told[0], told[1], "{map}: each other's twins");
                assert!(f.lost.iter().all(|l| l.iter().sum::<i64>() > 200_000), "{map}: {:?}", f.lost);
            }
        }
    }

    /// Whoever can strike the ground can get at a building that stands in the open, the big ones
    /// with the shortest reach too: the ground they stand on ends a tile short of it.
    #[test]
    fn big_ones_get_at_a_building() {
        let mut short = 0;
        for seed in 0..12 {
            let team = cards::faction(&cards::Deck::drafted_on(0, seed)).unwrap().to_toml();
            let mut s = crate::matches::Setup::new([0, 0], ["v5", "idle"], 1, 5);
            s.custom = [Some(team.clone()), Some(team)];
            let (mut g, bots) = s.start().unwrap();
            let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap().id;
            let at = off(bots[0].intel.enemy_home, bots[0].intel.home, 7, 0);
            for k in 0..g.combat_kinds.len() {
                let Some(range) = g.combat_kinds[k].attacks.iter().filter(|a| a.hits(false)).map(|a| a.range).max() else { continue };
                let id = g.spawn_unit(1, k, at);
                let radius = g.world.kinds[k].radius as i64;
                let m = Me { id, kind: k, pos: at, hp: 1, radius };
                assert!(Reaches::default().gets_at(&g, 1, &m, Target::Building(hall)), "{}", g.world.kinds[k].id);
                short += (!g.world.kinds[k].flies() && range + radius <= (g.world.kinds[k].clearance() * TILE) as i64) as u32;
            }
        }
        assert!(short > 0, "one with too short a reach to do it by that alone");
    }

    /// Where there's nothing else to strike, one that was told to strike an enemy that it can't
    /// get at has the army's orders again.
    #[test]
    fn one_that_cant_get_at_an_enemy_goes_on_with_the_army() {
        for map in EVEN {
            let mut f = field(map, &RING, true, "zergling", 12);
            let medics = walled_in(&mut f);
            for i in 0..2 {
                f.g.order_attack(&f.ids[i], Target::Unit(medics[i]));
            }
            let past = off(f.at, f.bots[0].intel.enemy_home, 5, 0);
            f.play(5, past, true);
            for i in 0..2 {
                assert!(f.ids[i].iter().all(|id| !matches!(f.g.fighter(*id).unwrap().order, Order::Attack(_))), "{map}, side {i}");
            }
        }
    }
}
