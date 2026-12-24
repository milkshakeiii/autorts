//! Where bot v5's army waits while it isn't attacking (from level 5): a post out on the map,
//! on the way to the enemy, and not at home where it was built.
//!
//! - The **post** is a place on the path to the enemy. It creeps out as far as `FARTHEST` of
//!   the way, short of anything of the enemy's that's known (`post_wanted`), a few tiles at a
//!   time, and doesn't turn round for `TURNS` seconds. An attack that's called off comes back
//!   to a little behind where it was, not home.
//! - The **front door** is where the army used to wait: a little way in front of the bases.
//!   What's new waits there until there's enough of it to go out to the post together
//!   (`waves`), and it's as far as the army falls back when it would lose in the open. At its
//!   main building it stands only while the enemy's army is on its way.

use super::*;

/// How far out along the path to the enemy the post may be, in hundredths of it.
const FARTHEST: usize = 60;
/// And how far short of the enemy's nearest known building, in tiles.
const SHORT_OF: i64 = 24;
/// How often the post creeps, in seconds, and by how many tiles of the path: out, and back.
const CREEPS: u64 = 5;
const OUT: usize = 6;
const BACK: usize = 8;
/// How many tiles beyond the front door each fighter that's out is good for: a few of them
/// alone don't go as far out as an army.
const EACH: usize = 8;
/// How long after it last crept one way before it creeps the other, in seconds. (One fight
/// tried near even odds is a throw of the dice, and the army doesn't walk to and fro by it.)
const TURNS: u64 = 25;

/// Where the army's post is, and who's gone out to it.
#[derive(Clone, Debug, Default)]
pub(super) struct Post {
    /// How far along the path to the enemy, in tiles of it. (No nearer than the front door:
    /// `post_at`.)
    pub at: usize,
    next: u64,
    /// Whether it last crept out, and when.
    crept: Option<(bool, u64)>,
    /// The fighters that have gone out. The rest wait at the front door.
    pub out: BTreeSet<u32>,
    /// When the last lot went.
    pub last_wave: u64,
    /// Until when the army stands at home, once the enemy's has been seen coming.
    home_until: u64,
}

impl Tactics {
    /// How far along the path to the enemy the front door is: farther out with every base.
    pub(super) fn front_door(&self, g: &Game) -> usize {
        let n = self.paths4.0.len();
        let bases = g.buildings.iter().filter(|b| b.owner == self.me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).count().max(1);
        (16 + 8 * (bases - 1)).min(n / 3).min(n.saturating_sub(1))
    }

    /// How far along the path an army waits that would lose in the open: in front of the
    /// outermost of its bases on the way, and a quarter of the way at least.
    fn in_front(&self, g: &Game) -> usize {
        let n = self.paths4.0.len();
        let halls = g.buildings.iter().filter(|b| b.owner == self.me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).map(|b| g.building_center(b));
        let outermost = halls.map(|c| (self.along(c), c)).filter(|&(i, c)| self.on_path(i).dist(c) < 16 * T).map(|(i, _)| i + 10).max().unwrap_or(0);
        self.front_door(g).max(n / 4).max(outermost.min(n * 45 / 100))
    }

    /// The middle of a tile of the path to the enemy.
    pub(super) fn on_path(&self, i: usize) -> Pos {
        let path = &self.paths4.0;
        path.get(i.min(path.len().saturating_sub(1))).map_or(self.home, |t| Pos::tile_center(t.0, t.1))
    }

    /// The tile of the path nearest a place: of two as near, the one nearer home.
    pub(super) fn along(&self, p: Pos) -> usize {
        self.paths4.0.iter().enumerate().min_by_key(|(i, t)| (Pos::tile_center(t.0, t.1).dist2(p), *i)).map_or(0, |(i, _)| i)
    }

    /// Where the army's post is.
    pub(super) fn post_at(&self, g: &Game) -> Pos {
        self.on_path(self.field.post.at.max(self.front_door(g)))
    }

    /// The army falls back along the way it came: its post is now `tiles` behind a place, and
    /// it creeps out again from there.
    pub(super) fn step_back(&mut self, tick: u64, from: Pos, tiles: usize) {
        self.field.post.at = self.along(from).saturating_sub(tiles);
        self.field.post.crept = Some((false, tick));
        self.field.post.next = tick + CREEPS * TICKS_PER_SECOND as u64;
    }

    /// What the army went to answer is gone: its post is no farther out than where it is now, and
    /// creeps out again from there. (It marched straight back out to where it had waited before,
    /// past whoever had driven it home.)
    pub(super) fn no_farther(&mut self, tick: u64, at: Pos) {
        let here = self.along(at);
        if here < self.field.post.at {
            self.field.post.at = here;
            self.field.post.crept = None;
            self.field.post.next = tick + CREEPS * TICKS_PER_SECOND as u64;
        }
    }

    /// Whether the army's kept home just now: it would lose in the open, and the enemy's has been
    /// seen coming.
    pub(super) fn kept_home(&self, tick: u64) -> bool {
        self.hold_back && tick < self.field.post.home_until
    }

    /// Where the post should be: as far out as is short of the enemy's, or, with an army that
    /// would lose in the open, just in front of its bases.
    pub(super) fn post_wanted(&self, g: &Game, intel: &Intel) -> usize {
        let n = self.paths4.0.len();
        let door = self.front_door(g);
        let most = if self.hold_back { self.in_front(g) } else { (n * FARTHEST / 100).min(door + EACH * self.field.post.out.len()) };
        let theirs: Vec<Pos> = intel.known.values().map(|k| known_middle(g, k)).chain([intel.enemy_home]).collect();
        // (What guards a campaign's nest stands where it is for good: the army doesn't wait
        // within sight of it.)
        let guards: Vec<Pos> = if self.enemy_trains { Vec::new() } else { intel.roster().filter(|r| r.placed && intel.power[r.kind] > 0).map(|r| r.pos).collect() };
        let clear = |i: usize| {
            let p = self.on_path(i);
            theirs.iter().all(|t| t.dist(p) >= SHORT_OF * T) && guards.iter().all(|t| t.dist(p) >= 18 * T)
        };
        (door..most.max(door)).find(|&i| !clear(i + 1)).unwrap_or(most.max(door))
    }

    /// The post creeps toward where it should be.
    pub(super) fn creep(&mut self, g: &Game, intel: &Intel, tick: u64) {
        let sec = TICKS_PER_SECOND as u64;
        if tick < self.field.post.next {
            return;
        }
        self.field.post.next = tick + CREEPS * sec;
        let (now, want) = (self.field.post.at.max(self.front_door(g)), self.post_wanted(g, intel));
        let out = want > now;
        if want == now || self.field.post.crept.is_some_and(|(was, then)| was != out && tick < then + TURNS * sec) {
            return;
        }
        self.field.post.at = if out { (now + OUT).min(want) } else { now.saturating_sub(BACK).max(want) };
        self.field.post.crept = Some((out, tick));
    }

    /// Where the army waits this second.
    pub(super) fn waits_at(&mut self, g: &Game, intel: &Intel, tick: u64) -> Pos {
        if self.hold_back && self.coming_near(g, intel) {
            self.field.post.home_until = tick + 20 * TICKS_PER_SECOND as u64;
        }
        if self.kept_home(tick) { self.home_stand(g, intel) } else { self.post_at(g) }
    }

    /// Whether a good part of the enemy's army has been seen well on this side of the map
    /// lately. (What `safety` calls `incoming`, for a side with no build layer as well; and
    /// nearer than that has it, which goes for anything past the middle. Another bot v5's army
    /// has its post there, and this one stood at its hall for as long: half of all the time it
    /// was kept home, 2026-12-22.)
    pub(super) fn coming_near(&self, g: &Game, intel: &Intel) -> bool {
        let tick = g.world.tick;
        let stand = self.home_stand(g, intel);
        let reach = stand.dist(intel.enemy_home) * 2 / 5;
        let (mut all, mut close) = (0u64, 0u64);
        for r in intel.roster() {
            let w = worth(g, r.kind) as u64;
            all += w;
            if r.placed && r.tick + 15 * TICKS_PER_SECOND as u64 >= tick && r.pos.dist(stand) < reach {
                close += w;
            }
        }
        close > 0 && close * 4 >= all
    }

    /// Of the fighters, those who've gone out to the army and those still waiting at the front
    /// door. A lot goes out together: once it's a fifth of them all, or after twenty seconds a
    /// twelfth, or after forty whatever there is. With the post next to the door, or nobody
    /// out, they just go.
    pub(super) fn waves(&mut self, g: &Game, intel: &Intel, fighters: &[u32], tick: u64) -> (Vec<u32>, Vec<u32>) {
        let sec = TICKS_PER_SECOND as u64;
        let door = self.front_door(g);
        let post = &self.field.post;
        let waiting: Vec<u32> = fighters.iter().copied().filter(|id| !post.out.contains(id)).collect();
        let (new, all) = (power(g, intel, &waiting), power(g, intel, fighters));
        let since = tick.saturating_sub(post.last_wave);
        let near = self.mode != Mode::Attack && post.at < door + 12;
        // (To an army that's out attacking they've the whole map to cross: they go when there's
        // a lot of them, however long that takes.)
        if self.mode == Mode::Attack && waiting.len() < fighters.len() {
            let lot = self.a_lot(g, intel, &waiting, self.on_path(door), all - new);
            self.field.post.out.extend(lot);
            return fighters.iter().copied().partition(|id| self.field.post.out.contains(id));
        }
        if near || waiting.len() == fighters.len() || new * 5 >= all || (since >= 20 * sec && new * 12 >= all) || since >= 40 * sec {
            self.field.post.out.extend(waiting);
            self.field.post.last_wave = tick;
            return (fighters.to_vec(), Vec::new());
        }
        (fighters.iter().copied().filter(|id| self.field.post.out.contains(id)).collect(), waiting)
    }

    /// Who'd set out now: those of the army that are together, and not whoever's still on the
    /// way out to it.
    pub(super) fn who_goes(&self, g: &Game, fighters: &[u32]) -> Vec<u32> {
        let able: Vec<u32> = fighters.iter().copied().filter(|id| !self.stuck.contains(id)).collect();
        let out: Vec<u32> = able.iter().copied().filter(|id| self.field.post.out.contains(id)).collect();
        match self.anchor(g, if out.is_empty() { &able } else { &out }) {
            Some(at) => able.into_iter().filter(|&id| g.world.unit(id).is_some_and(|u| u.pos.dist(at) < 24 * T)).collect(),
            None => able,
        }
    }
}

/// The middle of an enemy building that's known.
pub(super) fn known_middle(g: &Game, k: &crate::intel::Known) -> Pos {
    let bk = &g.building_kinds[k.kind];
    Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2)
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    const SEC: u64 = TICKS_PER_SECOND as u64;

    /// Each side's army of so many, near its home.
    fn armies(g: &mut Game, home: Pos, twin: impl Fn(Pos) -> Pos, n: i32) -> [Vec<u32>; 2] {
        let marine = kind(g, "marine");
        let at = |i: i32| Pos::new(home.x + (i % 6) * TILE + 7, home.y + (6 + i / 6) * TILE + 5);
        [(0..n).map(|i| g.spawn_unit(1, marine, at(i))).collect(), (0..n).map(|i| g.spawn_unit(2, marine, twin(at(i)))).collect()]
    }

    /// The post creeps out over the map a few tiles at a time, as far as it may, and stays well
    /// short of any building of the enemy's that turns up; held back, it comes back to a quarter
    /// of the way, and not sooner than it's been going one way for a while. Alike from both ends.
    #[test]
    fn the_post_creeps_out_and_stops_short_of_the_enemy() {
        for map in EVEN {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let ids = armies(&mut g, bots[0].intel.home, twin, 12);
            each_looks(&mut g, &mut bots);
            let mut tick = 0;
            let mut creep = |bots: &mut [crate::Bot; 2], seconds: u64| {
                let mut most = 0;
                for _ in 0..seconds {
                    tick += SEC;
                    let at = [0, 1].map(|i| {
                        let (t, intel) = (bots[i].tactics.as_mut().unwrap(), &bots[i].intel);
                        t.field.post.out = ids[i].iter().copied().collect();
                        let was = t.post_at(&g);
                        t.creep(&g, intel, tick);
                        most = most.max(t.post_at(&g).dist(was) / T);
                        t.post_at(&g)
                    });
                    assert_eq!(twin(at[0]), at[1], "{map}: each other's twins after {tick}");
                }
                assert!(most <= 12, "{map}: {most} tiles at once");
                bots[0].tactics.as_ref().unwrap().field.post.at
            };
            let n = bots[0].tactics.as_ref().unwrap().paths4.0.len();
            assert_eq!(creep(&mut bots, 90), n * 6 / 10, "{map}: of {n}");
            // A building of the enemy's on the way.
            let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap().kind;
            let there = bots[0].tactics.as_ref().unwrap().on_path(n * 7 / 10);
            for (i, p) in [there, twin(there)].into_iter().enumerate() {
                let (x, y) = p.tile();
                bots[i].intel.known.insert(9000, crate::intel::Known { kind: hall, x, y, ready_at: 0 });
            }
            let known: Vec<Pos> = bots.iter().map(|b| known_middle(&g, &b.intel.known[&9000])).collect();
            if twin(known[0]) == known[1] {
                creep(&mut bots, 60);
                for (b, k) in bots.iter().zip(&known) {
                    assert!(b.tactics.as_ref().unwrap().post_at(&g).dist(*k) >= SHORT_OF * T, "{map}");
                }
            }
            for b in &mut bots {
                b.intel.known.clear();
            }
            creep(&mut bots, 90);
            bots.iter_mut().for_each(|b| b.tactics.as_mut().unwrap().hold_back = true);
            assert_eq!(creep(&mut bots, 90), n / 4, "{map}: held back");
        }
    }

    /// Told to turn round just after it's crept one way, it waits a while.
    #[test]
    fn the_post_doesnt_turn_round_at_every_word() {
        let (mut g, mut bots, twin) = begun("two-fronts", [0, 0]);
        let ids = armies(&mut g, bots[0].intel.home, twin, 12);
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        t.field.post.out = ids[0].iter().copied().collect();
        t.creep(&g, intel, 100 * SEC);
        let out = t.field.post.at;
        t.hold_back = true;
        // (Every other second it's told one thing and then the other.)
        for s in 101..114 {
            t.hold_back = s % 2 == 0;
            t.creep(&g, intel, s * SEC);
            assert!(t.field.post.at >= out, "after {s} s");
        }
        t.hold_back = true;
        for s in 114..160 {
            t.creep(&g, intel, s * SEC);
        }
        assert!(t.field.post.at <= out.max(t.paths4.0.len() / 4));
    }

    /// A few alone don't go as far out as an army does.
    #[test]
    fn a_few_stay_nearer_the_door() {
        let (mut g, mut bots, twin) = begun("two-fronts", [0, 0]);
        let ids = armies(&mut g, bots[0].intel.home, twin, 12);
        each_looks(&mut g, &mut bots);
        let t = bots[0].tactics.as_mut().unwrap();
        let door = t.front_door(&g);
        t.field.post.out = ids[0].iter().copied().take(2).collect();
        assert_eq!(t.post_wanted(&g, &bots[0].intel), door + 2 * EACH);
    }

    /// New units wait at the front door, and go out once there's a fair part of the army of
    /// them, or once they've waited long enough.
    #[test]
    fn what_is_new_goes_out_together() {
        let (mut g, mut bots, twin) = begun("two-fronts", [0, 0]);
        let ids = armies(&mut g, bots[0].intel.home, twin, 20);
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        t.field.post.at = 60;
        let mut tick = 100 * SEC;
        let (first, rest) = ids[0].split_at(12);
        assert_eq!(t.waves(&g, intel, first, tick), (first.to_vec(), vec![]), "nobody's out: they go");
        tick += SEC;
        assert_eq!(t.waves(&g, intel, &ids[0][..13], tick), (first.to_vec(), rest[..1].to_vec()), "one waits");
        tick += 21 * SEC;
        assert_eq!(t.waves(&g, intel, &ids[0][..13], tick).1.len(), 1, "a thirteenth isn't enough after twenty seconds");
        assert_eq!(t.waves(&g, intel, &ids[0][..14], tick).1.len(), 0, "a seventh is");
        tick += SEC;
        assert_eq!(t.waves(&g, intel, &ids[0][..18], tick).1.len(), 0, "and a fifth goes at once");
        tick += SEC;
        assert_eq!(t.waves(&g, intel, &ids[0][..19], tick).1.len(), 1);
        tick += 40 * SEC;
        assert_eq!(t.waves(&g, intel, &ids[0][..19], tick).1.len(), 0, "nobody waits for ever");
    }

    /// An army that would lose in the open waits in front of its bases, and stands at home only
    /// while a good part of the enemy's is well on this side of the map, and a little after. One
    /// that wouldn't lose stays at its post whatever comes.
    #[test]
    fn the_army_stands_at_home_only_for_a_real_army() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (marine, scv) = (kind(&g, "marine"), kind(&g, "scv"));
        let n = bots[0].tactics.as_ref().unwrap().paths4.0.len();
        let mut waits = |part: usize, held: bool| {
            let at = bots[0].tactics.as_ref().unwrap().on_path(n * part / 100);
            g.world.units.retain(|u| u.kind != marine);
            for i in 0..12 {
                g.spawn_unit(2, marine, Pos::new(at.x + (i % 4) * TILE, at.y + (i / 4) * TILE));
            }
            // (Somebody's near enough to see them.)
            g.spawn_unit(1, scv, at);
            g.world.tick += 60 * SEC;
            each_looks(&mut g, &mut bots);
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
            t.hold_back = held;
            let stand = t.home_stand(&g, intel);
            let tick = g.world.tick;
            let home = t.waits_at(&g, intel, tick) == stand;
            // (Once they're gone from sight.)
            bots[0].intel.seen.clear();
            g.world.tick += 40 * SEC;
            let after = bots[0].tactics.as_mut().unwrap().waits_at(&g, &bots[0].intel, tick + 40 * SEC) == stand;
            (home, after)
        };
        assert_eq!(waits(55, true), (false, false), "at the middle");
        assert_eq!(waits(25, true), (true, false), "nearly here");
        assert_eq!(waits(25, false), (false, false), "nearly here, and it'd be beaten");
    }
}
