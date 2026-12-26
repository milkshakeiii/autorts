//! How the bot finishes a match it has won. With next to nothing left of the
//! enemy's army, one army walking from base to base takes minutes over it, while the enemy
//! makes a few more units in the bases it isn't at. So the army splits into parties, each
//! with a base of its own to take down, or a stretch of ground to look over. They come
//! together again as soon as one of them meets more than it should.

use super::*;

/// The enemy's army is next to nothing when this side's is so many times its worth; and once
/// the army's split, it stays split until it's only so many times.
const NOTHING: u64 = 4;
const STILL_NOTHING: u64 = 3;
/// Each party's at least this many fighters, and so many times the worth of all the enemy's
/// reckoned to have; and there are so many parties at most.
const FEWEST: usize = 6;
const STRONGER: u64 = 2;
const MOST: usize = 6;
/// How often it's looked at whether there should be more parties, in seconds, and how long the
/// army stays together once it's come together again. (Without that an army of thirteen split
/// and joined up seven times in two minutes, as enemies came in and out of sight.)
const LOOKS: u64 = 8;
const TOGETHER: u64 = 20;
/// Ground that was in sight this lately needs no looking over, in seconds; and a party that
/// hasn't got any nearer to its ground for so long gives it up.
const LATELY: u64 = 60;
const GIVES_UP: u64 = 10;
/// While there's a base known, no more than one in so many of the army goes looking for more.
/// (Seven took down a last base for a minute and a half while forty looked over empty ground.)
const LOOKERS: usize = 3;
/// How far round the enemy's home the ground's gone over again once no building's known, in tiles.
const ROUND_HOME: i64 = 16;

/// Some of the army with a place of its own to go to.
#[derive(Clone, Debug)]
pub(super) struct Part {
    pub ids: BTreeSet<u32>,
    pub to: Pos,
    /// Whether that's a base that's known.
    base: bool,
    /// Where it was when it last got anywhere, and when.
    was: (Pos, u64),
}

#[derive(Clone, Debug, Default)]
pub(super) struct Finish {
    pub parts: Vec<Part>,
    next: u64,
    /// Until when the army stays together.
    pub together_until: u64,
    /// Since when the army's stood among the enemy's buildings, and when it last did: what's
    /// there is known then.
    pub among: Option<(u64, u64)>,
    /// With no building known: the ground round the enemy's home that hasn't been in sight since
    /// there last was one.
    round_home: Option<Vec<Pos>>,
}

impl Tactics {
    /// Whether the army's split up to finish the enemy off.
    pub fn split(&self) -> usize {
        self.field.finish.parts.len()
    }

    /// What the enemy's army is reckoned to be worth, for finishing it: what's known of it, or
    /// what it's likely to have, whichever is more; half of that with a look at its base or
    /// the army standing in it lately, and a quarter once it's stood there for half a minute:
    /// what doesn't come out for that isn't there. (An army that's got as far as the enemy's
    /// first building and met nobody hasn't beaten anybody yet.)
    fn left_of_it(&self, g: &Game, intel: &Intel, looked: bool) -> u64 {
        let sec = TICKS_PER_SECOND as u64;
        let among = self.field.finish.among.filter(|a| g.world.tick < a.1 + 40 * sec);
        let (known, estimate) = self.enemy_worth(g, intel, false);
        // (Splitting up is for when it's sure: twice as many it hasn't seen as it would attack on.)
        let estimate = known + 2 * (estimate - known);
        let part = if among.is_some_and(|a| a.1 >= a.0 + 30 * sec) { 4 } else { 1 + (looked || among.is_some()) as u64 };
        (known as u64).max(estimate as u64 / part)
    }

    /// Splits the army while the enemy's is next to nothing beside all this side has
    /// (`everyone`), and gives each party its place; says whether it's split. Once a second,
    /// while attacking.
    pub(super) fn finishing(&mut self, g: &Game, intel: &Intel, everyone: &[u32], army: &[u32], at: Pos, looked: bool) -> bool {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        if intel.known.values().any(|k| super::post::known_middle(g, k).dist(at) < 12 * T) {
            let since = self.field.finish.among.filter(|a| tick < a.1 + 40 * sec).map_or(tick, |a| a.0);
            self.field.finish.among = Some((since, tick));
        }
        let able: Vec<u32> = army.iter().copied().filter(|id| !self.stuck.contains(id)).collect();
        let worth_of = |ids: &mut dyn Iterator<Item = u32>| ids.filter_map(|id| g.world.unit(id)).map(|u| worth(g, u.kind) as u64).sum::<u64>();
        let mine = worth_of(&mut everyone.iter().copied().filter(|id| !self.stuck.contains(id)));
        let theirs = self.left_of_it(g, intel, looked);
        let split = !self.field.finish.parts.is_empty();
        if theirs * if split { STILL_NOTHING } else { NOTHING } > mine || tick < self.field.finish.together_until {
            if split {
                self.field.finish.together_until = self.field.finish.together_until.max(tick + TOGETHER * sec);
            }
            self.field.finish.parts.clear();
            return false;
        }
        for p in &mut self.field.finish.parts {
            p.ids.retain(|id| able.contains(id));
        }
        self.field.finish.parts.retain(|p| !p.ids.is_empty());
        // One that's met more than two thirds of what it is itself: everybody comes together there.
        for p in &self.field.finish.parts {
            let ids: Vec<u32> = p.ids.iter().copied().collect();
            let Some(here) = self.anchor(g, &ids) else { continue };
            let foes: u64 = self.enemy_near(g, intel, here, 14 * T).units.iter().map(|u| worth(g, u.kind) as u64).sum();
            // (With whoever else is there: another party, or a lot that's come up.)
            let with = |id: &u32| p.ids.contains(id) || g.world.unit(*id).is_some_and(|u| u.pos.dist(here) < 14 * T);
            if foes * 3 > 2 * worth_of(&mut everyone.iter().copied().filter(with)) {
                self.target = self.field.finish.parts.iter().map(|q| q.to).min_by_key(|q| (q.dist(here), intel.frame.key(*q)));
                self.field.finish.parts.clear();
                self.field.finish.together_until = tick + TOGETHER * sec;
                return false;
            }
        }

        let bases: Vec<Pos> = self.enemy_bases(g, intel).into_iter().map(|b| b.0).collect();
        // With none known and the match not won, there's one that was walked past, and most of
        // them stand round the enemy's home: so every tile of that is looked at again before
        // the rest of the map is. (By the squares below it had all been in sight just now, by
        // their middles: seventy went round the whole map for eighty seconds with a building
        // in the corner fifteen tiles from the enemy's hall. 2026-12-23.)
        if !bases.is_empty() {
            self.field.finish.round_home = None;
        } else {
            let map = &g.world.map;
            let home = intel.enemy_home;
            let left = self.field.finish.round_home.get_or_insert_with(|| {
                let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y))).filter(|&(x, y)| map.tile(x, y) != autorts_sim::map::Tile::Cliff);
                tiles.map(|(x, y)| Pos::tile_center(x as i32, y as i32)).filter(|p| p.dist(home) < ROUND_HOME * T).collect()
            });
            left.retain(|p| !g.visible(self.me, p.tile().0, p.tile().1));
        }
        // Whose place is done with gets another: a base that's still there is where its
        // buildings that are left are.
        let mut parts = std::mem::take(&mut self.field.finish.parts);
        let squares = Squares::of(g);
        let may_look = |parts: &[Part], i: usize| bases.is_empty() || parts.iter().enumerate().filter(|(j, p)| *j == i || !p.base).map(|(_, p)| p.ids.len()).sum::<usize>() * LOOKERS <= able.len();
        for i in 0..parts.len() {
            let ids: Vec<u32> = parts[i].ids.iter().copied().collect();
            let here = self.anchor(g, &ids).unwrap_or(at);
            let p = &mut parts[i];
            if here.dist(p.was.0) > 3 * T {
                p.was = (here, tick);
            }
            // (Ground it can't get any nearer to counts as looked over: it may be up a cliff.
            // Two parties stood below one for the last minute of a match with nothing left in
            // it but a depot up there.)
            if !p.base && tick >= p.was.1 + GIVES_UP * sec {
                self.seen_at.extend(squares.at(p.to).into_iter().map(|c| (c, tick)));
                if let Some(left) = &mut self.field.finish.round_home {
                    left.retain(|q| q.dist(p.to) > 4 * T);
                }
            }
            let p = &parts[i];
            let round_home = self.field.finish.round_home.as_ref().is_some_and(|left| left.contains(&p.to));
            let still = if round_home { Some(p.to) } else if p.base { bases.iter().copied().filter(|b| b.dist(p.to) < 8 * T).min_by_key(|b| (b.dist(p.to), intel.frame.key(*b))) } else { (!self.seen_lately(g, p.to, 5) && may_look(&parts, i)).then_some(p.to) };
            if let Some(to) = still {
                parts[i].to = to;
                continue;
            }
            let taken: Vec<Pos> = parts.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, q)| q.to).collect();
            if let Some((to, base)) = self.next_place(g, intel, &bases, here, &taken, may_look(&parts, i)) {
                (parts[i].to, parts[i].base, parts[i].was) = (to, base, (here, tick));
            }
        }
        // (With those on their way to it: they'll be of one party or another.)
        let out: Vec<u32> = able.iter().copied().chain(self.field.lots.iter().flat_map(|l| l.ids.iter().copied())).collect();
        let most = MOST.min(out.len() / FEWEST).min((worth_of(&mut out.iter().copied()) / (STRONGER * theirs).max(1)) as usize);
        if tick >= self.field.finish.next {
            self.field.finish.next = tick + LOOKS * sec;
            // The biggest is halved for as long as there are places nobody's at.
            while most >= 2 && parts.len() < most {
                let whole: Vec<u32> = match parts.iter().enumerate().max_by_key(|(i, p)| (p.ids.len(), std::cmp::Reverse(*i))) {
                    Some((i, p)) if p.ids.len() >= 2 * FEWEST => {
                        let ids = p.ids.iter().copied().collect();
                        // (It's put back below, the half of it that stays first.)
                        let p = parts.remove(i);
                        parts.push(p);
                        ids
                    }
                    Some(_) => break,
                    None => {
                        let here = self.anchor(g, &able).unwrap_or(at);
                        let Some((to, base)) = self.next_place(g, intel, &bases, here, &[], true) else { break };
                        parts.push(Part { ids: able.iter().copied().collect(), to, base, was: (here, tick) });
                        continue;
                    }
                };
                let here = self.anchor(g, &whole).unwrap_or(at);
                let taken: Vec<Pos> = parts.iter().map(|p| p.to).collect();
                let Some((to, base)) = self.next_place(g, intel, &bases, here, &taken, true).filter(|(to, _)| !taken.contains(to)) else { break };
                // (Those nearest the new place, for how far they are from the old one.)
                let old = parts.last().unwrap().to;
                let mut by: Vec<(i64, (i64, i64), u32)> = whole.iter().filter_map(|&id| g.world.unit(id)).map(|u| (u.pos.dist(to) - u.pos.dist(old), intel.frame.key(u.pos), u.id)).collect();
                by.sort();
                let go: BTreeSet<u32> = by.iter().take(whole.len() / 2).map(|b| b.2).collect();
                parts.last_mut().unwrap().ids.retain(|id| !go.contains(id));
                parts.push(Part { ids: go, to, base, was: (here, tick) });
            }
        }
        crate::trace::say(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            let read = |p: Pos| intel.frame.as_read(p, w, h);
            format!("player {}'s parties: {:?}", self.me, parts.iter().map(|p| (p.ids.len(), read(p.to), p.base, read(p.was.0), p.was.1)).collect::<Vec<_>>())
        });
        if parts.len() < 2 {
            return false;
        }
        // Whoever's new goes with the party whose place is nearest, of those at a base if any
        // are.
        for &id in able.iter().filter(|id| !parts.iter().any(|p| p.ids.contains(id))).collect::<Vec<_>>() {
            let Some(u) = g.world.unit(id) else { continue };
            if let Some(p) = parts.iter_mut().min_by_key(|p| (!p.base, p.to.dist(u.pos), intel.frame.key(p.to))) {
                p.ids.insert(id);
            }
        }
        self.field.finish.parts = parts;
        true
    }

    /// The next place for a party that's at `here`: the nearest base nobody else is at; or
    /// ground round the enemy's home that's to be gone over again; or
    /// ground nobody's looked at for a while, the places for bases first and what's nearer the
    /// enemy's home sooner; or a base another's at already (at once, if it's not to `look`).
    /// And whether it's a base.
    fn next_place(&self, g: &Game, intel: &Intel, bases: &[Pos], here: Pos, taken: &[Pos], look: bool) -> Option<(Pos, bool)> {
        let free = |p: &Pos| !taken.iter().any(|t| t.dist(*p) < 8 * T);
        let nearest = |ps: &mut dyn Iterator<Item = Pos>| ps.min_by_key(|p| (p.dist(here), intel.frame.key(*p)));
        if let Some(b) = nearest(&mut bases.iter().copied().filter(|p| free(p))) {
            return Some((b, true));
        }
        if !look && let Some(b) = nearest(&mut bases.iter().copied()) {
            return Some((b, true));
        }
        if let Some(p) = nearest(&mut self.field.finish.round_home.iter().flatten().copied().filter(|p| free(p))) {
            return Some((p, false));
        }
        let likely = |ps: &mut dyn Iterator<Item = Pos>| ps.min_by_key(|p| (p.dist(here) + p.dist(intel.enemy_home), intel.frame.key(*p)));
        let mine = |p: &Pos| g.buildings.iter().any(|b| b.owner == self.me && g.building_center(b).dist(*p) < 10 * T);
        let unseen = |p: &Pos| free(p) && !mine(p) && !self.seen_lately(g, *p, LATELY);
        let spots = g.base_spots().into_iter().map(|(x, y)| Pos::new((x + 2) * TILE, y * TILE + TILE * 3 / 2)).chain([intel.enemy_home]);
        if let Some(p) = likely(&mut spots.filter(|p| unseen(p))) {
            return Some((p, false));
        }
        let squares = Squares::of(g);
        let (across, down) = squares.count();
        let all = (0..down).flat_map(|y| (0..across).map(move |x| (x, y))).map(|c| squares.middle(c));
        if let Some(p) = likely(&mut all.filter(|p| unseen(p))) {
            return Some((p, false));
        }
        nearest(&mut bases.iter().copied()).map(|b| (b, true))
    }

    /// Whether the square a place is in (or one of them, on a line between two) has been in
    /// sight within so many seconds.
    fn seen_lately(&self, g: &Game, p: Pos, seconds: u64) -> bool {
        Squares::of(g).at(p).iter().filter_map(|c| self.seen_at.get(c)).any(|t| t + seconds * TICKS_PER_SECOND as u64 >= g.world.tick)
    }

    /// Orders for the parties, and where the biggest of them is headed.
    pub(super) fn finish_off(&mut self, g: &mut Game) -> Option<Pos> {
        let parts = self.field.finish.parts.clone();
        for p in &parts {
            let ids: Vec<u32> = p.ids.iter().copied().collect();
            self.send(g, &ids, p.to, 2 * T);
            self.field.apart.extend(ids.into_iter().map(|id| (id, p.to)));
        }
        parts.iter().max_by_key(|p| p.ids.len()).map(|p| p.to)
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    /// Buildings of the enemy's that each side knows of, each other's twins: where they stand as
    /// the first side sees them.
    fn known_at(g: &Game, bots: &mut [crate::Bot; 2], twin: impl Fn(Pos) -> Pos, places: &[Pos]) {
        // (One tile wide, so that its middle's twin is its twin's middle.)
        let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap().kind;
        let bk = &g.building_kinds[hall];
        for (i, b) in bots.iter_mut().enumerate() {
            b.intel.known.clear();
            for (n, p) in places.iter().enumerate() {
                let p = if i == 0 { *p } else { twin(*p) };
                let (x, y) = ((p.x - bk.w * TILE / 2) / TILE, (p.y - bk.h * TILE / 2) / TILE);
                b.intel.known.insert(9000 + n as u32, crate::intel::Known { kind: hall, x, y, ready_at: 0 });
            }
        }
    }

    /// With next to nothing left of the enemy's army this side's splits up, a base for each
    /// party, and nobody's left out; alike from both ends. When one of them meets more than it
    /// should they come together, and stay so for a while.
    #[test]
    fn the_army_splits_up_to_finish_a_match() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [Terran, Terran]);
            let marine = kind(&g, "marine");
            let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
            // (On whole and half tiles, so that both sides' buildings can stand on them.)
            let whole = |p: Pos| Pos::new(p.x / TILE * TILE, p.y / TILE * TILE + TILE / 2);
            let at = whole(off(home, enemy, 72, 0));
            let bases = [whole(off(home, enemy, 62, 22)), whole(off(home, enemy, 62, -22)), whole(off(home, enemy, 85, 0))];
            let mut ids = [Vec::new(), Vec::new()];
            for i in 0..24 {
                let p = Pos::new(at.x + (i % 6 - 3) * TILE + 11, at.y + (i / 6 - 2) * TILE + 7);
                ids[0].push(g.spawn_unit(1, marine, p));
                ids[1].push(g.spawn_unit(2, marine, twin(p)));
            }
            each_looks(&mut g, &mut bots);
            known_at(&g, &mut bots, twin, &bases);
            let split = |g: &Game, bots: &mut [crate::Bot; 2]| {
                [0, 1].map(|i| {
                    let (t, intel) = (bots[i].tactics.as_mut().unwrap(), &bots[i].intel);
                    t.mode = Mode::Attack;
                    let here = t.anchor(g, &ids[i]).unwrap();
                    t.finishing(g, intel, &ids[i], &ids[i], here, true)
                })
            };
            assert_eq!(split(&g, &mut bots), [true, true], "{map}");
            let parts = |bots: &[crate::Bot; 2], i: usize| -> Vec<(usize, Pos)> { bots[i].tactics.as_ref().unwrap().field.finish.parts.iter().map(|p| (p.ids.len(), if i == 0 { p.to } else { twin(p.to) })).collect() };
            let mine = parts(&bots, 0);
            assert_eq!(mine.len(), 4, "{map}: a party for each base and one to look round: {mine:?}");
            assert_eq!(mine.iter().map(|p| p.0).sum::<usize>(), 24, "{map}: everybody's in one");
            assert!(mine.iter().all(|p| p.0 >= FEWEST), "{map}: {mine:?}");
            for (n, b) in bases.iter().enumerate() {
                assert_eq!(mine.iter().filter(|p| p.1.dist(*b) < 4 * T).count(), 1, "{map}: base {n}: {mine:?}");
            }
            for (a, b) in mine.iter().zip(parts(&bots, 1)) {
                assert!(a.0 == b.0 && a.1.dist(b.1) <= T, "{map}: each other's twins: {a:?} {b:?}");
            }
            // Eight of the enemy's turn up where one of the parties is.
            for (i, foe) in [2, 1].into_iter().enumerate() {
                let t = bots[i].tactics.as_ref().unwrap();
                let some: Vec<u32> = t.field.finish.parts[0].ids.iter().copied().collect();
                let p = t.anchor(&g, &some).unwrap();
                for n in 0..8 {
                    g.spawn_unit(foe, marine, Pos::new(p.x + n * TILE / 2, p.y + 4 * TILE));
                }
            }
            each_looks(&mut g, &mut bots);
            assert_eq!(split(&g, &mut bots), [false, false], "{map}: together again");
            assert!(bots.iter().all(|b| b.tactics.as_ref().unwrap().split() == 0));
        }
    }

    /// With no building known any more the ground round the enemy's home is gone over again
    /// before the rest of the map is, even where it was in sight just now; alike from both ends.
    /// Once it has been, they go on to the rest.
    #[test]
    fn the_ground_round_the_enemys_home_is_gone_over_again_first() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [Terran, Terran]);
            let marine = kind(&g, "marine");
            let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
            let at = off(enemy, home, 12, 0);
            let row = |n: i32| Pos::new(at.x + (n % 6 - 3) * TILE + 11, at.y + (n / 6 - 2) * TILE + 7);
            let ids: [Vec<u32>; 2] = [0, 1].map(|i| (0..24).map(|n| g.spawn_unit(i + 1, marine, if i == 0 { row(n) } else { twin(row(n)) })).collect());
            each_looks(&mut g, &mut bots);
            let tick = 200 * TICKS_PER_SECOND as u64;
            g.world.tick = tick;
            let mut split = |gone_over: bool| -> [Vec<Pos>; 2] {
                [0, 1].map(|i| {
                    let b = &mut bots[i];
                    let t = b.tactics.as_mut().unwrap();
                    t.mode = Mode::Attack;
                    b.intel.known.clear();
                    // All of it was in sight a moment ago, by the squares' middles.
                    let near = b.intel.enemy_home;
                    let squares = Squares::of(&g);
                    let (across, down) = squares.count();
                    let all = (0..down).flat_map(|y| (0..across).map(move |x| (x, y)));
                    t.seen_at = all.filter(|c| squares.middle(*c).dist(near) < 30 * T).map(|c| (c, tick)).collect();
                    t.field.finish = Finish::default();
                    if gone_over {
                        t.field.finish.round_home = Some(Vec::new());
                    }
                    let here = t.anchor(&g, &ids[i]).unwrap();
                    assert!(t.finishing(&g, &b.intel, &ids[i], &ids[i], here, true), "{map}");
                    t.field.finish.parts.iter().map(|p| if i == 0 { p.to } else { twin(p.to) }).collect()
                })
            };
            let [mine, theirs] = split(false);
            assert!(mine.iter().all(|p| p.dist(enemy) < ROUND_HOME * T), "{map}: {:?}", mine.iter().map(|p| p.dist(enemy) / T).collect::<Vec<_>>());
            assert_eq!(mine, theirs, "{map}: each other's twins");
            let [mine, theirs] = split(true);
            assert!(mine.iter().all(|p| p.dist(enemy) > 20 * T), "{map}: on to the rest");
            assert_eq!(mine, theirs, "{map}: each other's twins");
        }
    }

    /// An army that's met nobody yet doesn't take it that there's nobody.
    #[test]
    fn an_army_that_has_beaten_nobody_stays_together() {
        let (mut g, mut bots, _) = begun("two-fronts", [Terran, Terran]);
        let marine = kind(&g, "marine");
        let at = off(bots[0].intel.enemy_home, bots[0].intel.home, 8, 0);
        let ids: Vec<u32> = (0..24).map(|i| g.spawn_unit(1, marine, Pos::new(at.x, at.y + (i - 12) * TILE / 2))).collect();
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        t.mode = Mode::Attack;
        // (It's made twice as much as there is, and lost the rest.)
        t.made_worth = 2 * 24 * worth(&g, marine) as u64;
        assert!(!t.finishing(&g, intel, &ids, &ids, at, true));
    }
}
