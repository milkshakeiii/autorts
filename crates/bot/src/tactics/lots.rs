//! Those sent after an army that's already out attacking: they cross the map in
//! **lots**, each by itself, and are the army's once they've come up with it.
//!
//! New fighters used to be the army's as soon as they were sent, one after another: half of an
//! attacking army was always strung out over the map, one in twenty of a side's dead had died on
//! that road with nobody near, and the army's middle, which everything about an attack goes by,
//! was half way over while those in front fought and died at the enemy's door: for 21% of the
//! time an army was out, and 2% with this. It wins no more matches (52% of 112 against itself
//! without it, a point and a half either way), and an army that's laying siege to a base nobody
//! comes out of waits longer for its new ones: the campaign's eighth level takes half a minute
//! more. (2026-12-23.)
//!
//! They wait at the front door until there's a lot of them (`a_lot`), and walk over together:
//! whoever gets well ahead of the rest of its lot waits for them to come up.

use super::*;

/// So many fighters are enough to cross the map to the army, and so is a third of its strength.
const ENOUGH: usize = 6;
const PART: i64 = 3;
/// They've gathered once they're this near the place, in tiles.
const GATHERED: i64 = 8;
/// Whoever's this near the army's middle, or a party's, has come up with it, in tiles.
const BESIDE: i64 = 14;
/// One of a lot that's so many tiles ahead of its middle stops, and goes on once it's no more
/// than so many. (The slowest of a drafted army walk less than half as fast as the quickest.)
const AHEAD: i64 = 8;
const ABREAST: i64 = 2;

/// Some fighters on their way to the army.
#[derive(Clone, Debug, Default)]
pub(super) struct Lot {
    pub ids: BTreeSet<u32>,
    /// Where it's going, once it's been told. (It was a place from the start, the map's
    /// north-west corner: a base in that corner was then where a new lot was going already, and
    /// one in any other corner wasn't. design/even-sides.md, kind 2.)
    to: Option<Pos>,
    /// Those of it who wait for the rest of it to come up.
    halts: BTreeSet<u32>,
}

impl Lot {
    pub(super) fn of(ids: impl Iterator<Item = u32>) -> Lot {
        Lot { ids: ids.collect(), ..Lot::default() }
    }
}

impl Tactics {
    /// Those of some fighters who've gathered at a place, if they're enough to go after an army
    /// of such a strength by themselves; nobody otherwise.
    pub(super) fn a_lot(&self, g: &Game, intel: &Intel, ids: &[u32], at: Pos, army: i64) -> Vec<u32> {
        let there: Vec<u32> = ids.iter().copied().filter(|&id| !self.stuck.contains(&id) && g.world.unit(id).is_some_and(|u| u.pos.dist(at) < GATHERED * T)).collect();
        let strength = power(g, intel, &there);
        if there.len() >= ENOUGH || (strength > 0 && strength * PART >= army) { there } else { Vec::new() }
    }

    /// Whether a fighter's on its way to the army in a lot.
    pub(super) fn in_a_lot(&self, id: u32) -> bool {
        self.field.lots.iter().any(|l| l.ids.contains(&id))
    }

    /// Those who've been left so far behind an army that's attacking, at `at`, that they
    /// wouldn't be there for its fights: they come after it like those who are sent.
    pub(super) fn leave_behind(&mut self, g: &Game, at: Pos, target: Pos, tiles: i64) {
        let behind: Vec<(u32, Pos)> = self.army.iter().filter_map(|&id| g.world.unit(id)).filter(|u| u.pos.dist(at) > tiles * T && u.pos.dist(target) > at.dist(target)).map(|u| (u.id, u.pos)).collect();
        for (id, p) in behind {
            self.army.remove(&id);
            // (With whoever's near it already.)
            let near = self.field.lots.iter().position(|l| l.ids.iter().filter_map(|&o| g.world.unit(o)).any(|o| o.pos.dist(p) < AHEAD * T));
            match near {
                Some(i) => {
                    self.field.lots[i].ids.insert(id);
                }
                None => self.field.lots.push(Lot::of(std::iter::once(id))),
            }
        }
    }

    /// The lots' second: whoever's come up with the army is of it, and the rest walk on. The
    /// army's where each of `bodies` says: where it is, and where it's going. (One, or its
    /// parties when it's split.) Gives back who's come up, and with which of those.
    pub(super) fn lead_lots(&mut self, g: &mut Game, intel: &Intel, bodies: &[(Pos, Pos)]) -> Vec<(u32, usize)> {
        let mut come = Vec::new();
        for mut lot in std::mem::take(&mut self.field.lots) {
            let ids: Vec<u32> = lot.ids.iter().copied().collect();
            let Some(middle) = self.anchor(g, &ids) else { continue };
            // (It keeps to where it's going as long as somebody else is.)
            let going = |to: Pos| lot.to.is_some_and(|was| to.dist(was) <= ABREAST * T);
            let Some((i, &(at, to))) = bodies.iter().enumerate().min_by_key(|(_, b)| (!going(b.1), b.1.dist(middle), intel.frame.key(b.1))) else { continue };
            crate::trace::say(|| {
                let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
                let read = |p: Pos| intel.frame.as_read(p, w, h);
                format!("player {}'s lot of {} at {:?}, headed for {:?}, goes to {:?}", self.me, ids.len(), read(middle), lot.to.map(read), read(to))
            });
            lot.to = Some(to);
            let foes = |p: Pos| intel.seen.iter().any(|s| intel.power[s.kind] > 0 && s.pos.dist(p) < 12 * T);
            let calm = !ids.iter().filter_map(|&id| g.world.unit(id)).any(|u| foes(u.pos));
            let (mut go, mut halt) = (Vec::new(), Vec::new());
            for u in ids.iter().filter_map(|&id| g.world.unit(id)) {
                let ahead = u.pos.dist(to) < middle.dist(to);
                if u.pos.dist(at) < BESIDE * T || u.pos.dist(to) < at.dist(to) {
                    lot.ids.remove(&u.id);
                    come.push((u.id, i));
                } else if calm && ahead && u.pos.dist(middle) > if lot.halts.contains(&u.id) { ABREAST } else { AHEAD } * T {
                    halt.push((u.id, u.pos));
                } else {
                    go.push(u.id);
                }
            }
            lot.halts = halt.iter().map(|h| h.0).collect();
            self.field.apart.extend(go.iter().map(|&id| (id, to)).chain(halt.iter().copied()));
            let stop: Vec<u32> = halt.iter().map(|h| h.0).filter(|&id| g.fighter(id).is_some_and(|f| f.target.is_none() && matches!(f.order, Order::AttackMove(_) | Order::Move(_)))).collect();
            if !stop.is_empty() {
                g.order_stop_units(&stop);
            }
            self.send(g, &go, to, 2 * T);
            if !lot.ids.is_empty() {
                self.field.lots.push(lot);
            }
        }
        come
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    const SEC: u64 = TICKS_PER_SECOND as u64;

    /// While the army's out attacking, new ones wait at the front door until six have gathered
    /// there, or as many as are a third of the army's strength; whoever hasn't got there yet
    /// waits for the next lot.
    #[test]
    fn new_ones_leave_in_lots_for_an_army_thats_attacking() {
        let (mut g, mut bots, _) = begun("two-fronts", [Terran, Terran]);
        let marine = kind(&g, "marine");
        let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
        let t = bots[0].tactics.as_ref().unwrap();
        let door = t.on_path(t.front_door(&g));
        let far = off(home, enemy, 60, 0);
        let army: Vec<u32> = (0..20).map(|i| g.spawn_unit(1, marine, Pos::new(far.x + (i % 5) * TILE, far.y + (i / 5) * TILE))).collect();
        let new: Vec<u32> = (0..7).map(|i| g.spawn_unit(1, marine, if i == 5 { off(door, home, 12, 0) } else { Pos::new(door.x + (i % 3) * TILE, door.y + (i / 3) * TILE) })).collect();
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        t.mode = Mode::Attack;
        t.field.post.out = army.iter().copied().collect();
        let with = |n: usize| army.iter().chain(&new[..n]).copied().collect::<Vec<u32>>();
        let waiting = |t: &mut Tactics, ids: &[u32], s: u64| t.waves(&g, intel, ids, s * SEC).1;
        assert_eq!(waiting(t, &with(5), 100), new[..5].to_vec(), "five wait, however long they've waited");
        assert_eq!(waiting(t, &with(6), 200), new[..6].to_vec(), "and a sixth who isn't there yet makes no lot");
        assert_eq!(waiting(t, &with(7), 201), vec![new[5]], "six who are there go, and leave the one who isn't");
        // Two are a third of what an army of six is.
        t.field.post.out = army[..6].iter().copied().collect();
        let few: Vec<u32> = army[..6].iter().chain(&new[..2]).copied().collect();
        assert_eq!(waiting(t, &few, 300), vec![], "two are enough for six");
    }

    /// A lot walks over together, the quick waiting for the slow, and is the army's as each of
    /// them comes up with it, not sooner. Alike from both ends.
    #[test]
    fn a_lot_crosses_the_map_together() {
        for map in EVEN {
            // (Each side by itself: the two would meet in the middle.)
            let mut come = [Vec::new(), Vec::new()];
            let mut widest = 0;
            for (i, come) in come.iter_mut().enumerate() {
                let (mut g, mut bots, twin) = begun(map, [Terran, Terran]);
                let (slow, quick) = (kind(&g, "marine"), kind(&g, "vulture"));
                let t = bots[0].tactics.as_ref().unwrap();
                let n = t.paths.0.len();
                let (from, at, to) = (t.on_path(n / 5), t.on_path(n * 3 / 5), t.on_path(n * 7 / 10));
                let own = |p: Pos| if i == 0 { p } else { twin(p) };
                let ids: Vec<u32> = (0..6).map(|n| g.spawn_unit(i as u8 + 1, if n < 3 { slow } else { quick }, own(Pos::new(from.x + (n % 3) * TILE + 7, from.y + (n / 3) * TILE + 5)))).collect();
                bots[i].tactics.as_mut().unwrap().field.lots = vec![Lot::of(ids.iter().copied())];
                for s in 0..120 {
                    each_looks(&mut g, &mut bots);
                    let (t, intel) = (bots[i].tactics.as_mut().unwrap(), &bots[i].intel);
                    for (id, body) in t.lead_lots(&mut g, intel, &[(own(at), own(to))]) {
                        let p = g.world.unit(id).unwrap().pos;
                        assert!(body == 0 && (p.dist(own(at)) < BESIDE * T || p.dist(own(to)) < own(at).dist(own(to))), "{map}: it's come up with the army");
                        come.push(s);
                    }
                    let left: Vec<Pos> = t.field.lots.iter().flat_map(|l| places(&g, &l.ids.iter().copied().collect::<Vec<_>>())).collect();
                    widest = widest.max(left.iter().flat_map(|a| left.iter().map(|b| a.dist(*b))).max().unwrap_or(0) / T);
                    (0..SEC).for_each(|_| g.step());
                }
            }
            assert!(come.iter().all(|c| c.len() == 6), "{map}: they all get there: {come:?}");
            assert!(widest <= 2 * AHEAD, "{map}: {widest} tiles from one end of it to the other");
            assert!(come[0][5] - come[0][0] <= 12, "{map}: {come:?}");
            assert!(come[0].iter().zip(&come[1]).all(|(a, b): (&i32, &i32)| (a - b).abs() <= 1), "{map}: {come:?}");
        }
    }

    /// A new lot goes where the nearest of the army's parties is headed, whichever corner of the
    /// map another of them is headed for. (With one headed for a base in the north-west corner
    /// it went there, across the map: a new lot was taken to be on its way to that corner
    /// already. Four matches of drafted decks in 32 on Causeways parted from their images there.)
    #[test]
    fn a_new_lot_goes_to_the_nearest_party_whatever_corner_anothers_in() {
        for map in EVEN {
            let (mut g, mut bots, _) = begun(map, [Terran, Terran]);
            let marine = kind(&g, "marine");
            let homes = [bots[0].intel.home, bots[1].intel.home];
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            let lots = [0, 1].map(|i| -> Vec<u32> { (0..6).map(|n| g.spawn_unit(i as u8 + 1, marine, off(homes[i], homes[1 - i], 20, n))).collect() });
            each_looks(&mut g, &mut bots);
            for i in 0..2 {
                let (t, intel) = (bots[i].tactics.as_mut().unwrap(), &bots[i].intel);
                let near = off(homes[i], homes[1 - i], 38, 0);
                for corner in [(12_000, 8_000), (w - 12_000, 8_000), (12_000, h - 8_000), (w - 12_000, h - 8_000)].map(|(x, y)| Pos::new(x, y)) {
                    t.field.lots = vec![Lot::of(lots[i].iter().copied())];
                    t.lead_lots(&mut g, intel, &[(corner, corner), (near, near)]);
                    assert_eq!(t.field.lots[0].to, Some(near), "{map}: side {}, with a party headed for {corner:?}", i + 1);
                }
            }
        }
    }

    /// Those who fall far behind an army that's attacking aren't counted as being with it any
    /// more: they come after it as a lot. Those out in front of it are.
    #[test]
    fn whoever_falls_far_behind_comes_after_the_army() {
        let (mut g, mut bots, _) = begun("two-fronts", [Terran, Terran]);
        let marine = kind(&g, "marine");
        let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
        let at = off(home, enemy, 60, 0);
        let ahead: Vec<u32> = (0..8).map(|i| g.spawn_unit(1, marine, off(home, enemy, if i == 0 { 90 } else { 60 }, i - 4))).collect();
        let behind: Vec<u32> = (0..3).map(|i| g.spawn_unit(1, marine, off(home, enemy, 20, i - 1))).collect();
        let t = bots[0].tactics.as_mut().unwrap();
        t.army = ahead.iter().chain(&behind).copied().collect();
        t.leave_behind(&g, at, enemy, 28);
        assert_eq!(t.army, ahead.iter().copied().collect());
        assert_eq!(t.field.lots.iter().map(|l| l.ids.clone()).collect::<Vec<_>>(), vec![behind.iter().copied().collect()], "in one lot");
        assert!(behind.iter().all(|&id| t.in_a_lot(id)));
    }
}
