//! Which of its forms a unit takes: any unit that switches freely between two or more (`forms`),
//! by what the forms can do and never by what the unit's called.
//!
//! - **In a fight** a body of units that stand together takes the forms with which the fight with
//!   what's near them would go best (`forms_of_a_body`). Every way of putting them together is
//!   reckoned, by pools of health that wear each other down (`reckon`). A beetle takes to the air
//!   among those that only strike the ground, and comes down where it would shoot further.
//! - **On the way** somewhere a body takes the forms it's there soonest in all together, and
//!   where it was headed each goes back to the form it was made in (`forms_on_the_way`).
//! - **A form that can't move** is each unit's own business, for it depends on what's in reach of
//!   just there: a tank digs in with something to shell and nobody too close (`deploy`), and packs
//!   up when it's had nothing to shoot for a while (`pack`).
//!
//! What it's worth, and what was tried and given up, is in design/bots.md.

use super::*;
use autorts_sim::combat::AttackRules;

/// How often a body thinks about its forms, in ticks.
const EVERY: u64 = 2 * MICRO_EVERY;

// ---- A fight, reckoned by kinds ----

/// So many of a kind: a pool of health that does harm in proportion to what's left of it.
#[derive(Clone, Copy, Debug)]
struct Pool {
    kind: usize,
    building: bool,
    many: f64,
    /// The health they have between them, and what one of them has when it's whole.
    left: f64,
    health: f64,
    /// What they're worth between them, whole.
    worth: f64,
    at: (f64, f64),
    flies: bool,
    /// Tiles a second.
    speed: f64,
    /// Seconds before they can do anything: they're changing form.
    busy: f64,
    /// Workers, and buildings that don't shoot: gone for only once there's nobody else to hit.
    soft: bool,
}

impl Pool {
    fn worth_left(&self) -> f64 {
        self.worth * self.left / (self.many * self.health)
    }

    fn times(self, by: f64) -> Pool {
        Pool { many: self.many * by, left: self.left * by, worth: self.worth * by, ..self }
    }

    /// Puts one with others of its kind, where they are on average.
    fn join(self, pools: &mut Vec<Pool>) {
        let alike = |o: &Pool| (o.kind, o.building, o.busy > 0.0, o.soft) == (self.kind, self.building, self.busy > 0.0, self.soft);
        match pools.iter_mut().find(|o| alike(o)) {
            Some(o) => {
                let all = o.many + self.many;
                o.at = ((o.at.0 * o.many + self.at.0 * self.many) / all, (o.at.1 * o.many + self.at.1 * self.many) / all);
                (o.many, o.left, o.worth) = (all, o.left + self.left, o.worth + self.worth);
            }
            None => pools.push(self),
        }
    }
}

// How a fight's reckoned. These were fitted to 600 match-ups of armies that can change form,
// against every other kind there is, each played out in every combination of their forms
// (2026-12-26). Staying as they are is 9.3 points in 100 short of the best combination there is,
// and what's reckoned best is 1.2 short.

/// It's gone through in steps of this many seconds, for this many at most.
const STEP: f64 = 0.5;
const LASTS: f64 = 40.0;
/// How many can get round one enemy to strike it by hand, and how much more they do than they'd
/// do for being there one at a time (whoever's in front takes the next one on).
const ROOM: f64 = 2.0;
const BY_HAND: f64 = 2.0;
/// What a tile of reach is worth by itself, since more of a crowd's near enough to shoot; and
/// what each tile further than the other can reach is, who's shot at coming and stepped back from.
const REACH: f64 = 0.1;
const OUTREACH: f64 = 0.08;
/// A blow that spreads hits so many more for its size beside theirs, up to so many.
const SPREAD: f64 = 0.3;
const SPREAD_MOST: f64 = 5.0;

// What a body goes by.

/// Fighters this near each other, in tiles, are one body.
const TOGETHER: i64 = 10;
/// Enemies this near any of them count, in tiles.
const ABOUT: i64 = 12;
/// So do those that were this near this many seconds ago or less.
const LATELY_ABOUT: i64 = 20;
const LATELY: u64 = 12;
/// How much better other forms have to look, in the share of an army. (What's seen isn't all
/// there is, and nobody fights while they change. See design/bots.md.)
const BETTER: f64 = 0.35;
/// The most ways of putting forms together that are gone through.
const WAYS: usize = 81;
/// With the army at home, what stands this near it, in tiles, is what it's there to keep.
const KEEPS: i64 = 40;

/// The ground this near the hall, in tiles, is home.
const ROUND_HOME: i32 = 7;

// On the way.

/// Further than this, in tiles, is a way to go; and this near is there.
const A_WAY: i64 = 20;
const THERE: i64 = 10;

fn per_second(cooldown: u32) -> f64 {
    TICKS_PER_SECOND as f64 / cooldown.max(1) as f64
}

/// The share of an attack that's let through.
fn past(defenses: &[i64; 3], a: &AttackRules) -> f64 {
    (1000 - defenses[type_index(a.kind)]) as f64 / 1000.0
}

fn seconds(ticks: u32) -> f64 {
    ticks as f64 / TICKS_PER_SECOND as f64
}

fn tiles(p: Pos) -> (f64, f64) {
    (p.x as f64 / T as f64, p.y as f64 / T as f64)
}

fn moves(g: &Game, kind: usize) -> bool {
    g.world.kinds[kind].mask != 0
}

impl Tactics {
    /// Has the units that have more than one form that moves take another where that's worth the
    /// time it takes.
    pub(super) fn take_forms(&mut self, g: &mut Game, intel: &Intel, mine: &[Me], buildings: &[(u32, Pos)]) {
        if !(g.world.tick / MICRO_EVERY).is_multiple_of(EVERY / MICRO_EVERY) || matches!(self.mode, Mode::Retreat(_)) {
            return;
        }
        let could = |m: &Me| {
            let info = &self.kinds[m.kind];
            info.mobile && info.forms.iter().any(|&f| moves(g, f)) && !info.worker && !self.is_scout(m.id) && g.fighter(m.id).is_some_and(|f| f.morph.is_none() && f.locked == 0 && f.casting.is_none())
        };
        // (Who could change, by where they are in `mine`, and what each is to take.)
        let free: Vec<bool> = mine.iter().map(could).collect();
        let mut takes: Vec<Option<usize>> = vec![None; mine.len()];
        for body in self.bodies(mine, &free) {
            if !self.forms_of_a_body(g, intel, mine, buildings, &body, &free, &mut takes) {
                self.forms_on_the_way(g, intel, mine, &body, &free, &mut takes);
            }
        }
        for (m, into) in mine.iter().zip(takes) {
            let Some(into) = into else { continue };
            let id = g.world.kinds[into].id.clone();
            if g.transform(m.id, &id).is_ok() {
                self.changing.insert(m.id);
            }
        }
    }

    /// The bodies of fighters that stand together, those that have somebody in them who could
    /// change form.
    fn bodies(&self, mine: &[Me], free: &[bool]) -> Vec<Vec<usize>> {
        let mut out = Vec::new();
        let mut taken = vec![false; mine.len()];
        for first in 0..mine.len() {
            if taken[first] || !free[first] {
                continue;
            }
            taken[first] = true;
            let mut body = vec![first];
            let mut n = 0;
            while n < body.len() {
                let at = mine[body[n]].pos;
                for (j, o) in mine.iter().enumerate() {
                    if !taken[j] && self.kinds[o.kind].fighter && o.pos.dist2(at) < (TOGETHER * T).pow(2) {
                        taken[j] = true;
                        body.push(j);
                    }
                }
                n += 1;
            }
            out.push(body);
        }
        out
    }

    /// Whether a unit could be in another form here and now, and get about from here in it.
    fn could_be(&self, g: &Game, m: &Me, form: usize) -> bool {
        g.check_transform(m.id, form).is_ok() && self.could_stand(g, m, form)
    }

    /// Whether a flier that came down here would stand on ground that it could walk home from.
    fn could_stand(&self, g: &Game, m: &Me, form: usize) -> bool {
        let (now, then) = (&g.world.kinds[m.kind], &g.world.kinds[form]);
        if now.layer == then.layer || then.mask == 0 || then.flies() {
            return true;
        }
        // (By the place itself and not its tile, and home is all the ground about the hall: its
        // middle is on the line between two tiles, and the one to the east of it was a walled-in
        // corner at one end of Causeways and the open at the other.)
        let layer = &g.world.layers[then.layer];
        let Some(at) = layer.open_near_of(m.pos, &[], Some(self.home)).filter(|t| Pos::tile_center(t.0, t.1).dist(m.pos) < 2 * T) else { return false };
        let here = layer.ground(at.0, at.1);
        let (x, y) = self.home.tile();
        (y - ROUND_HOME..=y + ROUND_HOME).flat_map(|y| (x - ROUND_HOME..=x + ROUND_HOME).map(move |x| (x, y))).filter(|t| Pos::tile_center(t.0, t.1).dist(self.home) < (ROUND_HOME as i64 - 1) * T).any(|t| layer.ground(t.0, t.1) == here)
    }

    // ---- In a fight ----

    /// How much of a danger each enemy in sight is where it is, in thousandths: how much of this
    /// side's that's near it, by its worth, is what it can hit. (Of those that hit either the
    /// ground or the air, that is. The rest are all of one.)
    pub(super) fn menaces(&self, g: &Game, intel: &Intel, mine: &[Me]) -> Vec<i64> {
        let fighters: Vec<(Pos, bool, i64)> = mine.iter().filter(|m| self.kinds[m.kind].fighter).map(|m| (m.pos, g.world.kinds[m.kind].flies(), self.kinds[m.kind].worth.max(1) as i64)).collect();
        let of = |s: &Seen| {
            let hits = [false, true].map(|flies| g.combat_kinds[s.kind].attacks.iter().any(|a| a.hits(flies)));
            if hits[0] == hits[1] {
                return 1000;
            }
            let (mut can, mut all) = (0, 0);
            for (_, flies, worth) in fighters.iter().filter(|f| f.0.dist2(s.pos) < (TOGETHER * T).pow(2)) {
                all += worth;
                can += if hits[*flies as usize] { *worth } else { 0 };
            }
            if all > 0 { can * 1000 / all } else { 1000 }
        };
        intel.seen.iter().map(of).collect()
    }

    fn unit_pool(&self, g: &Game, kind: usize, hp: i64, at: Pos, busy: f64) -> Pool {
        let k = &g.world.kinds[kind];
        let speed = k.speed as f64 * TICKS_PER_SECOND as f64 / T as f64;
        let worth = self.kinds[kind].worth.max(1) as f64;
        Pool { kind, building: false, many: 1.0, left: hp as f64, health: g.combat_kinds[kind].health.max(1) as f64, worth, at: tiles(at), flies: k.flies(), speed, busy, soft: self.kinds[kind].worker }
    }

    fn building_pool(g: &Game, b: &autorts_sim::game::Building) -> Pool {
        let k = &g.building_kinds[b.kind];
        let worth = (k.cost.matter + k.cost.energy).max(1) as f64;
        let soft = g.building_combat[b.kind].attacks.is_empty();
        Pool { kind: b.kind, building: true, many: 1.0, left: b.hp as f64, health: k.hp.max(1) as f64, worth, at: tiles(g.building_center(b)), flies: false, speed: 0.0, busy: 0.0, soft }
    }

    /// Has a body take the forms with which the fight with what's near it would go best. Whether
    /// there's anything near it to fight.
    #[allow(clippy::too_many_arguments)]
    fn forms_of_a_body(&self, g: &Game, intel: &Intel, mine: &[Me], buildings: &[(u32, Pos)], body: &[usize], free: &[bool], takes: &mut [Option<usize>]) -> bool {
        let near = |p: Pos, r: i64| body.iter().any(|&i| mine[i].pos.dist2(p) < (r * T).pow(2));
        // What there is of the enemy's: its fighters, and where this side attacks, its buildings
        // that shoot, or any with nobody there.
        let mut foes: Vec<Pool> = Vec::new();
        for s in intel.seen.iter().filter(|s| self.kinds[s.kind].fighter && near(s.pos, ABOUT)) {
            self.unit_pool(g, s.kind, s.hp, s.pos, 0.0).join(&mut foes);
        }
        if self.mode == Mode::Attack {
            let nobody = foes.is_empty();
            for b in buildings.iter().filter(|b| near(b.1, ABOUT)).filter_map(|b| g.building(b.0)) {
                if nobody || !g.building_combat[b.kind].attacks.is_empty() {
                    Tactics::building_pool(g, b).join(&mut foes);
                }
            }
        }
        if foes.is_empty() {
            return false;
        }
        // (Those that were about a moment ago most likely still are.)
        let seen: BTreeSet<u32> = intel.seen.iter().map(|s| s.id).collect();
        let since = |r: &crate::intel::Remembered| r.placed && r.tick + LATELY * TICKS_PER_SECOND as u64 >= g.world.tick && near(r.pos, LATELY_ABOUT);
        let (lately, others): (Vec<&crate::intel::Remembered>, Vec<&crate::intel::Remembered>) = intel.roster().filter(|r| !seen.contains(&r.id) && self.kinds[r.kind].fighter).partition(|r| since(r));
        for r in lately {
            self.unit_pool(g, r.kind, r.hp, r.pos, 0.0).join(&mut foes);
        }
        // And as many again of what else is known of its army, if there's as much: whoever's in
        // front comes into sight first, and the rest are behind.
        let worth = |pools: &[Pool]| pools.iter().map(Pool::worth_left).sum::<f64>();
        let mut behind_them: Vec<Pool> = Vec::new();
        for r in others {
            self.unit_pool(g, r.kind, r.hp, r.pos, 1.0).join(&mut behind_them);
        }
        if !behind_them.is_empty() {
            let many: f64 = foes.iter().map(|p| p.many).sum();
            let at = foes.iter().fold((0.0, 0.0), |a, p| (a.0 + p.at.0 * p.many / many, a.1 + p.at.1 * p.many / many));
            let part = (worth(&foes) / worth(&behind_them).max(1.0)).min(1.0);
            foes.extend(behind_them.into_iter().map(|p| Pool { at, ..p.times(part) }));
        }
        // What this side has here besides that they'd turn on with nobody else they could hit: its
        // workers and its buildings. (Those that shoot have their part in it, too.)
        let theirs = |p: Pos| intel.seen.iter().any(|s| self.kinds[s.kind].fighter && s.pos.dist2(p) < (ABOUT * T).pow(2));
        let kept = |p: Pos| theirs(p) || (self.mode == Mode::Gather && near(p, KEEPS));
        let mut behind_us: Vec<Pool> = Vec::new();
        for m in mine.iter().filter(|m| self.kinds[m.kind].worker && kept(m.pos)) {
            self.unit_pool(g, m.kind, m.hp, m.pos, 0.0).join(&mut behind_us);
        }
        for b in g.buildings.iter().filter(|b| b.owner == self.me && b.complete && kept(g.building_center(b))) {
            Tactics::building_pool(g, b).join(&mut behind_us);
        }
        // The kinds in it that could change, and into what: whatever half of them could be now.
        let mut kinds: Vec<(usize, Vec<usize>)> = Vec::new();
        for kind in body.iter().filter(|&&i| free[i]).map(|&i| mine[i].kind) {
            if kinds.iter().any(|k| k.0 == kind) {
                continue;
            }
            let all: Vec<&Me> = body.iter().filter(|&&i| free[i] && mine[i].kind == kind).map(|&i| &mine[i]).collect();
            let can = |f: usize| moves(g, f) && all.iter().filter(|m| self.could_be(g, m, f)).count() * 2 >= all.len();
            kinds.push((kind, std::iter::once(kind).chain(self.kinds[kind].forms.iter().copied().filter(|&f| can(f))).collect()));
        }
        if kinds.iter().all(|k| k.1.len() < 2) {
            return true;
        }
        // Every way of putting their forms together, up to so many: `way` is a form for each kind.
        let place = |i: usize| -> Option<usize> { kinds.iter().position(|k| k.0 == mine[i].kind).filter(|_| free[i]) };
        let goes = |way: &[usize]| {
            let mut ours = behind_us.clone();
            for &i in body {
                let m = &mine[i];
                let (kind, busy) = match place(i) {
                    Some(n) if way[n] != m.kind => (way[n], seconds(g.morph_ticks(m.kind, way[n]))),
                    _ => g.fighter(m.id).and_then(|f| f.morph).map_or((m.kind, 0.0), |(k, ticks)| (k, seconds(ticks))),
                };
                let hp = m.hp as f64 / g.combat_kinds[m.kind].health.max(1) as f64 * g.combat_kinds[kind].health as f64;
                self.unit_pool(g, kind, hp as i64, m.pos, busy).join(&mut ours);
            }
            Tactics::reckon(g, &ours, &foes)
        };
        let mut best: Vec<usize> = kinds.iter().map(|k| k.0).collect();
        let mut score = goes(&best) + BETTER;
        let mut ways: Vec<Vec<usize>> = vec![Vec::new()];
        for (_, forms) in &kinds {
            ways = ways.iter().flat_map(|w: &Vec<usize>| forms.iter().map(move |&f| w.iter().copied().chain([f]).collect())).take(WAYS).collect();
        }
        for way in ways {
            let s = goes(&way);
            // (Two that come to the same are the first's: not whichever the last digit favours,
            // which can be another at the other end of a map.)
            if s > score + 1e-9 {
                (best, score) = (way, s);
            }
        }
        for &i in body {
            if let Some(n) = place(i)
                && best[n] != mine[i].kind
                && self.could_be(g, &mine[i], best[n])
            {
                takes[i] = Some(best[n]);
            }
        }
        true
    }

    /// How a fight would go, reckoned by kinds and not blow by blow: the share of its army's worth
    /// that this side would have left, less the share the enemy would.
    fn reckon(g: &Game, ours: &[Pool], theirs: &[Pool]) -> f64 {
        /// What one of a pool does to one of another in a second, how long before it's near enough
        /// to, and whether it strikes by hand.
        type Does = Option<(f64, f64, bool)>;
        let attacks = |p: &Pool| if p.building { &g.building_combat[p.kind].attacks } else { &g.combat_kinds[p.kind].attacks };
        let defenses = |p: &Pool| if p.building { g.building_combat[p.kind].defenses } else { g.combat_kinds[p.kind].defenses };
        let radius = |p: &Pool| if p.building { g.building_kinds[p.kind].w as f64 / 2.0 } else { g.world.kinds[p.kind].radius as f64 / T as f64 };
        let does = |a: &Pool, b: &Pool| -> Does {
            // (Not `hypot`: its last bits depend on the machine, and a match mustn't.)
            let (x, y) = (a.at.0 - b.at.0, a.at.1 - b.at.1);
            let gap = ((x * x + y * y).sqrt() - radius(a) - radius(b)).max(0.0);
            let of = |x: &AttackRules| {
                let range = x.range as f64 / T as f64;
                let speed = a.speed + b.speed;
                let after = if gap <= range { 0.0 } else if speed > 0.0 { (gap - range) / speed } else { f64::MAX };
                let spread = x.area.map_or(1.0, |r| 1.0 + (SPREAD * (r.1 as f64 / T as f64 / radius(b).max(0.1)).powi(2)).min(SPREAD_MOST).min((b.many - 1.0) * 0.5));
                let back = attacks(b).iter().filter(|y| y.hits(a.flies)).map(|y| y.range).max().map_or(range, |r| r as f64 / T as f64);
                let reach = if range < 1.5 { 1.0 } else { 1.0 + REACH * (range - 1.0) } * (1.0 + OUTREACH * (range - back)).clamp(0.5, 2.0);
                (x.damage as f64 * per_second(x.cooldown) * spread * reach * past(&defenses(b), x), after, range < 1.5)
            };
            attacks(a).iter().filter(|x| x.hits(b.flies)).map(of).max_by(|x, y| x.0.total_cmp(&y.0))
        };
        let table = |xs: &[Pool], ys: &[Pool]| -> Vec<Vec<Does>> { xs.iter().map(|x| ys.iter().map(|y| does(x, y)).collect()).collect() };
        let does = [table(ours, theirs), table(theirs, ours)];
        let sides = [ours, theirs];
        let mut left = sides.map(|s| s.iter().map(|p| p.left).collect::<Vec<f64>>());
        let mut now = 0.0;
        while now < LASTS {
            let mut hurt = sides.map(|s| vec![0.0; s.len()]);
            let mut any = false;
            for s in 0..2 {
                let (us, them) = (sides[s], sides[1 - s]);
                for (i, a) in us.iter().enumerate().filter(|(i, _)| left[s][*i] > 0.0) {
                    let can = |j: usize| left[1 - s][j] > 0.0 && does[s][i][j].is_some_and(|d| d.0 > 0.0);
                    any |= (0..them.len()).any(can);
                    if a.busy > now {
                        continue;
                    }
                    // Whoever could hit any of this side's is gone for first, and of those in reach
                    // each gets its share.
                    let harms = |j: usize| !them[j].soft && (0..us.len()).any(|k| left[s][k] > 0.0 && does[1 - s][j][k].is_some());
                    let first = (0..them.len()).any(|j| can(j) && harms(j));
                    let on: Vec<usize> = (0..them.len()).filter(|&j| can(j) && (!first || harms(j)) && does[s][i][j].is_some_and(|d| d.1 <= now)).collect();
                    let there: f64 = on.iter().map(|&j| left[1 - s][j]).sum();
                    for j in on {
                        let (much, _, by_hand) = does[s][i][j].unwrap();
                        let mut hands = left[s][i] / a.health * left[1 - s][j] / there;
                        if by_hand {
                            hands = (hands * BY_HAND).min(ROOM * (left[1 - s][j] / them[j].health).ceil());
                        }
                        hurt[1 - s][j] += hands * much * STEP;
                    }
                }
            }
            for (l, h) in left.iter_mut().flatten().zip(hurt.iter().flatten()) {
                *l = (*l - h).max(0.0);
            }
            now += STEP;
            if !any || left.iter().any(|l| l.iter().all(|x| *x <= 0.0)) {
                break;
            }
        }
        // (What this side has standing by isn't of its army: it's all to be lost.)
        let share = |s: usize| {
            let all: f64 = sides[s].iter().filter(|p| !p.soft || s == 1).map(Pool::worth_left).sum();
            let rest: f64 = sides[s].iter().zip(&left[s]).map(|(p, l)| p.worth * l / (p.many * p.health)).sum();
            rest / all.max(1.0)
        };
        share(0) - share(1)
    }

    // ---- On the way ----

    /// Has a body with no enemy about take the forms it gets where it's headed soonest in, all
    /// together: the last of them there settles when that is, so nobody hurries ahead of who
    /// can't. Who's there goes back to the form it was made in.
    fn forms_on_the_way(&self, g: &Game, intel: &Intel, mine: &[Me], body: &[usize], free: &[bool], takes: &mut [Option<usize>]) {
        let since = |r: &crate::intel::Remembered| r.placed && self.kinds[r.kind].fighter && r.tick + LATELY * TICKS_PER_SECOND as u64 >= g.world.tick;
        if intel.roster().any(|r| since(r) && body.iter().any(|&i| mine[i].pos.dist2(r.pos) < (LATELY_ABOUT * T).pow(2))) {
            return;
        }
        // (On foot it's further than it looks, by about as much as from one home to the other.)
        let long: f64 = self.paths.0.windows(2).map(|w| if w[0].0 != w[1].0 && w[0].1 != w[1].1 { std::f64::consts::SQRT_2 } else { 1.0 }).sum();
        let round = (long * T as f64 / self.home.dist(intel.enemy_home).max(1) as f64).max(1.0);
        let lasts = |far: i64, kind: usize| {
            let k = &g.world.kinds[kind];
            far as f64 / (k.speed as f64).max(1.0) / TICKS_PER_SECOND as f64 * if k.flies() { 1.0 } else { round }
        };
        // Who's on the way: how far each has to go, and what it is or is turning into.
        let mut going: Vec<(usize, i64, usize)> = Vec::new();
        for &i in body {
            let (m, Some(f)) = (&mine[i], g.fighter(mine[i].id)) else { continue };
            let (far, kind) = (self.goal(m.id).dist(m.pos), f.morph.map_or(m.kind, |x| x.0));
            // (A raid goes by a way of its own, found for what they were when they set out.)
            if self.raid_of(m.id).is_some() || !moves(g, kind) {
                continue;
            }
            if far > A_WAY * T && !matches!(f.order, Order::Idle | Order::Hold) {
                going.push((i, far, kind));
            } else if free[i] && far < THERE * T {
                let made = self.kinds[m.kind].made_as;
                if made != m.kind && moves(g, made) && self.kinds[m.kind].forms.contains(&made) && self.could_be(g, m, made) {
                    takes[i] = Some(made);
                }
            }
        }
        // All on the ground, or all in the air, those who can be either.
        let forms = |i: usize, fly: bool| -> Vec<usize> {
            let m = &mine[i];
            let could = |f: usize| g.world.kinds[f].flies() == fly && (f == m.kind || (moves(g, f) && self.could_be(g, m, f)));
            if free[i] { std::iter::once(m.kind).chain(self.kinds[m.kind].forms.iter().copied()).filter(|&f| could(f)).collect() } else { Vec::new() }
        };
        let soonest = |fly: bool| going.iter().map(|&(i, far, kind)| forms(i, fly).into_iter().map(|f| lasts(far, f)).min_by(f64::total_cmp).unwrap_or(lasts(far, kind))).fold(0.0, f64::max);
        let (ground, air) = (soonest(false), soonest(true));
        let (fly, then) = if air < ground { (true, air) } else { (false, ground) };
        let now = going.iter().map(|&(_, far, kind)| lasts(far, kind)).fold(0.0, f64::max);
        // (It takes a change now and another where there's somebody to fight.)
        let change = going.iter().flat_map(|&(_, _, k)| self.kinds[k].forms.iter().map(move |&f| seconds(g.morph_ticks(k, f)))).fold(0.0, f64::max);
        if then + 2.0 * change + 1.0 > now * 0.9 {
            return;
        }
        for &(i, far, kind) in &going {
            if !free[i] || (g.world.kinds[kind].flies() == fly && lasts(far, kind) <= then) {
                continue;
            }
            // (No quicker than it has to be.)
            let to = forms(i, fly).into_iter().filter(|&f| lasts(far, f) <= then).max_by(|&a, &b| lasts(far, a).total_cmp(&lasts(far, b)).then(b.cmp(&a)));
            takes[i] = to.filter(|&f| f != kind);
        }
    }

    // ---- Digging in ----

    /// Switches a unit to the form that can't move, if there's something for that
    /// form to shoot and nothing too close. Returns whether it did.
    pub(super) fn deploy(&mut self, g: &mut Game, intel: &Intel, m: &Me, form: usize, near: &Near, buildings: &[(u32, Pos)]) -> bool {
        let fk = &g.combat_kinds[form];
        let range = fk.attacks.iter().map(|a| a.range).max().unwrap_or(0);
        let min = fk.attacks.iter().map(|a| a.min_range).max().unwrap_or(0);
        let hits = |flies: bool| fk.attacks.iter().any(|a| a.hits(flies));
        let foes = near.within(m.pos, range + 2 * T);
        let in_band = foes.iter().any(|&i| {
            let s = &intel.seen[i];
            let d = s.pos.dist(m.pos) - m.radius;
            hits(s.flies) && d <= range - T && d >= min + T / 2
        }) || (hits(false) && self.mode == Mode::Attack && buildings.iter().any(|(_, c)| c.dist(m.pos) <= range - T / 2));
        let too_close = foes.iter().filter(|&&i| intel.seen[i].pos.dist(m.pos) - m.radius < min + T).count();
        let can_fight_here = !g.combat_kinds[m.kind].attacks.is_empty();
        if !in_band || (too_close > 0 && can_fight_here) {
            return false;
        }
        let id = g.world.kinds[form].id.clone();
        if g.transform(m.id, &id).is_ok() {
            self.last_busy.insert(m.id, g.world.tick);
            return true;
        }
        false
    }

    /// Switches a deployed unit back to the form that moves, once it's had nothing
    /// to shoot for a few seconds.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pack(&mut self, g: &mut Game, intel: &Intel, m: &Me, form: usize, near: &Near, buildings: &[(u32, Pos)], tick: u64) {
        let ck = &g.combat_kinds[m.kind];
        let range = ck.attacks.iter().map(|a| a.range).max().unwrap_or(0);
        let hits = |flies: bool| ck.attacks.iter().any(|a| a.hits(flies));
        let busy = near.within(m.pos, range + 2 * T).iter().any(|&i| hits(intel.seen[i].flies))
            || (hits(false) && self.mode == Mode::Attack && buildings.iter().any(|(_, c)| c.dist(m.pos) <= range + T));
        if busy {
            self.last_busy.insert(m.id, tick);
            return;
        }
        let since = *self.last_busy.entry(m.id).or_insert(tick);
        let leaving = matches!(self.mode, Mode::Retreat(_)) && self.army.contains(&m.id);
        if tick >= since + 4 * TICKS_PER_SECOND as u64 || leaving {
            let id = g.world.kinds[form].id.clone();
            if g.transform(m.id, &id).is_ok() {
                self.last_busy.remove(&m.id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::Switches;
    use crate::tests::{gained, lab_made};
    use crate::{Bot, matches::step};
    use autorts_sim::data::{Ability, Faction, Movement, Targets, Unit};
    use autorts_sim::fights::{FieldLike, place};
    use autorts_sim::test_factions::TestFaction::{Terran, Zerg};

    fn turns_into(u: &mut Unit, into: &str) {
        u.abilities.push(Ability::Transform { name: "Change".into(), into: vec![into.into()], cooldown: 3.0, research: None });
    }

    fn armed(u: &mut Unit, health: f64, damage: f64, range: f64, targets: Targets) {
        u.health = health;
        (u.attacks[0].damage, u.attacks[0].range, u.attacks[0].targets) = (damage, range, targets);
    }

    /// Only the first form of each is made anywhere, as in a real team.
    fn unmade(f: &mut Faction) {
        for b in &mut f.buildings {
            b.trains.retain(|t| t != "bug_air" && t != "wheels");
        }
    }

    /// A bug that shoots further and is harder to kill on the ground than in the air; what only
    /// strikes the ground, by hand; what shoots at both; and a slow walker that drives as well.
    fn lab() -> Game {
        let bug = |u: &mut Unit| {
            armed(u, 80.0, 9.0, 5.0, Targets::Both);
            turns_into(u, "bug_air");
        };
        let bug_air = |u: &mut Unit| {
            armed(u, 70.0, 4.0, 3.5, Targets::Both);
            u.movement = vec![Movement::Fly];
            u.speed = 3.6;
            u.build_time = 1.0;
            turns_into(u, "bug");
        };
        let brute = |u: &mut Unit| {
            armed(u, 120.0, 14.0, 0.5, Targets::Ground);
            u.attacks[0].kind = autorts_sim::data::AttackType::Melee;
            u.speed = 3.5;
        };
        let guard = |u: &mut Unit| armed(u, 80.0, 9.0, 5.0, Targets::Both);
        let walker = |u: &mut Unit| {
            armed(u, 120.0, 14.0, 5.0, Targets::Both);
            u.speed = 1.8;
            turns_into(u, "wheels");
        };
        let wheels = |u: &mut Unit| {
            armed(u, 70.0, 4.0, 3.0, Targets::Ground);
            u.speed = 5.0;
            u.build_time = 1.0;
            turns_into(u, "walker");
        };
        lab_made(&[("bug", &bug), ("bug_air", &bug_air), ("brute", &brute), ("guard", &guard), ("walker", &walker), ("wheels", &wheels)], unmade)
    }

    const AS_IT_IS: Option<Switches> = Some(Switches { pull_back: true, focus: true, kite: true, changes: false });

    fn kind(g: &Game, id: &str) -> usize {
        g.world.kind_index(id).unwrap()
    }

    /// How many of a side's units are of a kind.
    fn are(g: &Game, player: u8, id: &str) -> usize {
        g.count_units(player, kind(g, id))
    }

    /// Up in the air, what only strikes the ground can't touch it.
    #[test]
    fn it_takes_off_from_what_only_strikes_the_ground() {
        assert!(gained(&lab(), &[("bug", 8)], &[("brute", 8)], AS_IT_IS, 60) > 300);
    }

    /// Among what shoots at both it's better off on the ground: it never goes up, and one that's
    /// up comes down.
    #[test]
    fn it_fights_on_the_ground_what_shoots_up() {
        let g = lab();
        assert_eq!(gained(&g, &[("bug", 8)], &[("guard", 8)], AS_IT_IS, 60), 0);
        assert!(gained(&g, &[("bug_air", 8)], &[("guard", 8)], AS_IT_IS, 60) > 100);
    }

    /// Nobody comes down where they couldn't walk home from, or where there's nothing to stand on.
    #[test]
    fn it_lands_only_where_it_could_walk_home_from() {
        // A start at each end, and a pit in the middle with cliffs all round it. (Each
        // hall has a wall close round it: the ground outside that is home too.)
        let mut rows = vec![vec!['.'; 60]; 24];
        for y in 5..19 {
            for x in 22..38 {
                rows[y][x] = if (9..15).contains(&y) && (26..34).contains(&x) { '.' } else { '#' };
            }
        }
        for (x, y) in (8..15).flat_map(|y| (2..10).map(move |x| (x, y))).filter(|&(x, y)| x == 2 || x == 9 || y == 8 || y == 14) {
            (rows[y][x], rows[y][x + 48]) = ('#', '#');
        }
        for y in 10..13 {
            for x in 4..8 {
                (rows[y][x], rows[y][x + 48]) = ('1', '2');
            }
        }
        let map = rows.into_iter().map(|r| r.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n");
        let f = lab().factions[0].clone();
        let mut g = Game::on_map_with(&map, autorts_sim::game::MAPS[0].2, vec![f.clone(), f], &[0, 1]).unwrap();
        let t = Tactics::new(&g, &Intel::new(&g, 1), 1);
        let (up, down) = (kind(&g, "bug_air"), kind(&g, "bug"));
        for (at, could) in [((15, 12), true), ((24, 12), false), ((30, 12), false), ((45, 12), true)] {
            let pos = Pos::tile_center(at.0, at.1);
            let id = g.spawn_unit(1, up, pos);
            let me = Me { id, kind: up, pos, hp: 70_000, radius: g.world.kinds[up].radius as i64 };
            assert_eq!(t.could_be(&g, &me, down), could, "{at:?}");
        }
    }

    /// A unit in any of its forms is the one that's made.
    #[test]
    fn a_form_goes_by_what_was_made() {
        let g = lab();
        for (id, made) in [("bug", "bug"), ("bug_air", "bug"), ("wheels", "walker"), ("brute", "brute")] {
            assert_eq!(trained_as(&g, kind(&g, id)), kind(&g, made), "{id}");
        }
    }

    /// An army with a long way to go drives there all together, and gets out to fight.
    #[test]
    fn it_drives_where_its_far_to_go() {
        // When it first does the enemy any harm, how many of it were driving at once before that,
        // and how many are on foot by then.
        let there = |changes: bool| -> (u64, usize, usize) {
            let mut g = lab();
            let mut bots = [Bot::new("tactics5", &g, 1, 1).unwrap(), Bot::new("idle", &g, 2, 1).unwrap()];
            bots[0].tactics.as_mut().unwrap().changes = changes;
            let (x, y) = bots[0].intel.home.tile();
            for i in 0..6 {
                g.spawn_unit(1, kind(&g, "walker"), Pos::tile_center(x + 6 + i % 3, y + 6 + i / 3));
            }
            let theirs = |g: &Game| g.buildings.iter().filter(|b| b.owner == 2 && b.complete).map(|b| b.hp as i64).min();
            let (before, mut driving) = (theirs(&g), 0);
            while theirs(&g) == before {
                step(&mut g, &mut bots);
                driving = driving.max(are(&g, 1, "wheels"));
                assert!(g.world.tick < 240 * TICKS_PER_SECOND as u64);
            }
            (g.world.tick, driving, are(&g, 1, "walker"))
        };
        let (drove, walked) = (there(true), there(false));
        // (One of the six is out scouting.)
        assert!(drove.1 >= 5 && drove.2 >= 5, "{drove:?}");
        assert_eq!(walked.1, 0);
        assert!(drove.0 + 3 * (TICKS_PER_SECOND as u64) < walked.0, "{} ticks for {}", drove.0, walked.0);
    }

    /// A tank digs in with something to shell, and packs up again when it's had nothing to shoot
    /// for a while, and not at once.
    #[test]
    fn a_tank_digs_in_and_packs_up() {
        let base = Game::test_match(&[Terran, Zerg]);
        let mut g = FieldLike::of(&base).make(64, 40);
        let tank = place(&mut g, 1, "siege_tank", 1, (20, 20))[0];
        let foe = place(&mut g, 2, "hydralisk", 1, (30, 20))[0];
        g.order_hold(&[foe]);
        g.see_now();
        let mut intel = Intel::new(&g, 1);
        let mut t = Tactics::new(&g, &intel, 1);
        let mut dug_in = |g: &mut Game, seconds: u32| {
            for _ in 0..seconds * TICKS_PER_SECOND {
                t.skirmish(g, &mut intel, Pos::tile_center(45, 20));
                g.step();
            }
            !moves(g, g.world.unit(tank).unwrap().kind)
        };
        assert!(dug_in(&mut g, 6));
        g.world.despawn(foe);
        assert!(dug_in(&mut g, 3));
        assert!(!dug_in(&mut g, 6));
    }
}
