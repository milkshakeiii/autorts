//! What bot v5's army does (level 5): gather, attack, fall back or answer what's at home, once
//! a second (`decide5`).
//!
//! It began as what bot v4 does (`Tactics::decide` and `think`, with the fights asked about a
//! second ahead), and it's free to go its own way: nothing older comes through here. What
//! it's made of is still shared: what the enemy's reckoned to have, how a fight's tried, the
//! sending.
//!
//! Each second goes in this order, and each step has the ones before it to go by:
//! the enemies at home are sorted into parties; the scouts, the raids and the guards have who
//! they need, in that order (`jobs`); whoever's left is the army, which decides (`think5`) and
//! is sent; then those with no attack follow it, and the workers are told of what's theirs.
//!
//! An attack goes on while others are out: a fight's tried with the army alone, since the rest
//! wouldn't be there, and those who come back from a job wait with the reserve.
//!
//! The parts that have a file of their own: where the army waits (`post`), its attacks
//! (`attack`), those sent after it when it's out (`lots`), and what it does once there's next to
//! nothing left to beat (`finish`).

use super::*;

/// An enemy group this near the army is gone for if the army beats it, in tiles, as long as
/// it's within so many of the army's post or near a base.
const HUNTS: i64 = 22;
const LEASH: i64 = 24;
/// A group this near is upon the army: it's met or given way to, whatever it is.
const UPON: i64 = 14;
/// A group the army won't go for is let be for so long, in seconds, so that what the army does
/// next is thought about meanwhile.
const LET_BE: u64 = 6;
/// With nobody left in sight to answer, the army stays where it's got to for so long, in seconds,
/// before it goes back to its post. (Whoever it was has often only stepped out of sight, and is
/// met there again: a fifth of the times within eight seconds, most of those within three. Going
/// on to where they'd been seen, for eight seconds or for three, only had it turn round later and
/// from farther off: 2026-12-24.)
const STAYS: u64 = 4;
/// How meeting an enemy would go is asked of those this near it, in tiles. With one at home and
/// the army's middle farther off than this, it's asked of all of it, as if it had got so near.
const MEETS: i64 = 18;
const GOT_THERE: i64 = 12;
/// Neither goes for fewer than this: the first few make for whoever's in sight, as they always
/// have. (With these rules for them too the person's side won 58% of 55 matches against bot
/// rush for 65% without, four points either way: 2026-12-24.)
const AN_ARMY: usize = 6;

/// What the army's part of the layer keeps to itself.
#[derive(Clone, Debug, Default)]
pub(super) struct Field {
    /// The strength of every fighter this side has, whatever it's doing. (An attack that's
    /// called off waits until this has grown: a raid come home isn't a bigger army.)
    pub whole: i64,
    pub post: super::post::Post,
    pub finish: super::finish::Finish,
    /// Where those are headed that aren't with the rest of the army just now: waiting at the
    /// front door, holding still for those behind, or in a party of their own.
    pub apart: BTreeMap<u32, Pos>,
    /// Bad answers so far about the attack that's on its way.
    pub doubts: u8,
    /// How many times in a row it's come out that the army should hold back when it doesn't,
    /// or the other way round.
    pub otherwise: u8,
    /// Whether the last answer about the fight it's in was a bad one.
    pub wavers: bool,
    /// What the enemy's army was reckoned to be worth when the attack set out.
    pub reckoned_then: u32,
    /// What had been killed of the enemy's when an attack was last called off.
    pub killed_then: u64,
    /// A group that's let be: where, and until when.
    pub let_be: Option<(Pos, u64)>,
    /// Whether the attack that's been asked about is by everybody there is, and where and until
    /// when the army that's on its way waits for them to come up.
    pub with_all: bool,
    pub rest: Option<(Pos, u64)>,
    /// Since when the army's been closing up.
    pub closing: Option<u64>,
    /// Those sent after an army that's attacking who haven't come up with it yet (`lots`).
    pub lots: Vec<super::lots::Lot>,
    /// Whether what's being answered is a group out on the map that the army would have to go
    /// for (and not one that's upon it, or at home).
    pub hunting: bool,
    /// Where the army was when it last had somebody to answer, and until when it stays there with
    /// nobody left in sight.
    pub answered: Option<(Pos, u64)>,
}

/// How the attacks have gone, for working on them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ends {
    /// How many went out.
    pub out: u32,
    /// Broken off in a fight; turned back on the way; called home; and killed to the last.
    pub broken: u32,
    pub turned: u32,
    pub called: u32,
    pub killed: u32,
}

impl Tactics {
    /// Bot v5's big decisions, once a second.
    pub(super) fn decide5(&mut self, g: &mut Game, intel: &mut Intel) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        crate::trace::say(|| self.says(g, intel));
        self.mending.retain(|id| g.world.unit(*id).is_some());
        self.pulled.retain(|id, until| *until > tick && g.world.unit(*id).is_some());
        self.clouds.retain(|c| c.2 > tick);

        // Who does what.
        self.tidy_jobs(g);
        self.sort_parties(g, intel, tick);
        self.run_scouts(g, intel, tick);
        self.run_raids(g, intel, tick);
        self.send_guards(g, intel, tick);
        let fighters = self.fighters(g);
        self.field.whole = power(g, intel, &self.everyone(g));

        if self.advises {
            // (Asked a second ago.)
            if let Some(p) = self.answer(Q::Safety) {
                self.found_exposed(tick, !p.worth_it(HOLD) || Tactics::overrun(&p));
            }
            if tick >= self.next_safety {
                self.next_safety = tick + 4 * sec;
                self.safety(g, intel);
            }
        }
        let mut rally = self.waits_at(g, intel, tick);
        self.field.apart.clear();

        // The army and the reserve; and of all the fighters, those who've gone out to the army
        // and those who wait at the front door for more.
        self.army.retain(|id| fighters.contains(id));
        self.field.post.out.retain(|id| g.world.unit(*id).is_some());
        for lot in &mut self.field.lots {
            lot.ids.retain(|id| fighters.contains(id) && !self.army.contains(id) && !self.stuck.contains(id));
        }
        if self.mode != Mode::Attack {
            self.army = fighters.iter().copied().collect();
            self.field.lots.clear();
        }
        let (out, waiting) = self.waves(g, intel, &fighters, tick);
        let army: Vec<u32> = if self.mode == Mode::Attack { self.army.iter().copied().collect() } else { out.clone() };
        let reserve: Vec<u32> = fighters.iter().copied().filter(|&id| !self.army.contains(&id) && !self.in_a_lot(id)).collect();
        let anchor = self.anchor(g, &army);
        self.think5(g, intel, &fighters, &army, &reserve, anchor, rally);

        // Orders for the army.
        let threat_at = self.parties.army.map(|(p, _)| {
            let (tx, ty) = intel.tile_of(p);
            Pos::tile_center(tx, ty)
        });
        let door = self.on_path(self.front_door(g));
        let mut with = anchor.unwrap_or(rally);
        let answered = (fighters.len() >= AN_ARMY).then_some((with, tick + STAYS * sec));
        match self.mode {
            Mode::Gather if threat_at.is_some() => {
                self.meet_at(g, &fighters, self.defend_at.or(threat_at).unwrap_or(rally));
                self.field.answered = answered;
            }
            Mode::Gather => {
                if let Some(at) = self.defend_at {
                    self.meet_at(g, &out, at);
                    self.field.answered = answered;
                } else if let Some((at, _)) = self.field.answered.filter(|a| tick < a.1 && !self.kept_home(tick)) {
                    self.objective = self.wait_at(g, intel, &out, at);
                } else {
                    if self.field.answered.take().is_some() {
                        self.no_farther(tick, with);
                        rally = self.waits_at(g, intel, tick);
                    }
                    self.creep(g, intel, tick);
                    self.objective = self.wait_at(g, intel, &out, rally);
                }
                self.wait_apart(g, intel, &waiting, door);
            }
            Mode::Attack => {
                self.field.answered = None;
                // (Who's in it may just have been decided.)
                let army: Vec<u32> = self.army.iter().copied().collect();
                let reserve: Vec<u32> = out.iter().copied().filter(|&id| !self.army.contains(&id) && !self.in_a_lot(id)).collect();
                with = self.press_on(g, intel, &army, &reserve, &waiting, with, threat_at, rally);
            }
            Mode::Retreat(_) => {
                self.objective = rally;
                let go: Vec<u32> = army
                    .iter()
                    .copied()
                    .filter(|&id| g.world.unit(id).is_some_and(|u| self.kinds[u.kind].mobile && u.pos.dist(rally) > 4 * T) && !matches!(g.fighter(id).map(|f| &f.order), Some(Order::Move(p)) if *p == rally))
                    .collect();
                if !go.is_empty() {
                    order_to(g, (self.level, self.home), &go, rally, false);
                }
                self.wait_apart(g, intel, &waiting, door);
            }
        }

        // (Those with no attack go with the army, wherever it is on its way to its post.)
        let gathered = if with.dist(rally) < 8 * T { rally } else { with };
        self.support(g, intel, with, gathered);
        self.warn_workers(g, intel);
    }

    /// The workers fight or flee from each party that's theirs to mind, or go back to work.
    pub(super) fn warn_workers(&mut self, g: &mut Game, intel: &Intel) {
        let from = self.parties.workers.clone();
        if from.is_empty() {
            self.workers(g, intel, None, &[]);
        }
        for t in &from {
            let others: Vec<Pos> = from.iter().map(|o| o.0).filter(|o| *o != t.0).collect();
            self.workers(g, intel, Some(*t), &others);
        }
    }

    /// Where the army's been told to wait, while it's gathered with nothing to answer (for
    /// working on it: how steady the place is).
    pub fn waits(&self) -> Option<Pos> {
        (self.mode == Mode::Gather && self.defend_at.is_none() && self.parties.army.is_none()).then_some(self.objective)
    }

    /// How the army stands, for working on it.
    pub fn describe_army(&self, g: &Game) -> String {
        let fighters = self.fighters(g);
        let at = self.anchor(g, &self.army.iter().copied().collect::<Vec<_>>()).map(|p| self.along(p));
        format!(
            "path {}: door {}, post {}, army at {at:?} headed for {}; {} fighters, {} waiting at the door; target {:?}, split {:?}, doubts {}, answering {:?}, attacks {:?}",
            self.paths4.0.len(),
            self.front_door(g),
            self.field.post.at,
            self.along(self.objective),
            fighters.len(),
            fighters.iter().filter(|id| !self.field.post.out.contains(id)).count(),
            self.headed_for().map(|p| p.tile()),
            self.field.finish.parts.iter().map(|p| (p.ids.len(), p.to.tile())).collect::<Vec<_>>(),
            self.field.doubts,
            self.defend_at.map(|p| self.along(p)),
            self.ends
        ) + &if self.mode == Mode::Attack { format!("\n     attack: {}", self.attack_notes) } else { String::new() }
    }

    /// Orders for those who answer an enemy somewhere.
    fn meet_at(&mut self, g: &mut Game, ids: &[u32], at: Pos) {
        self.objective = at;
        self.send(g, ids, at, 2 * T);
    }

    /// Those who aren't with the army wait somewhere of their own.
    pub(super) fn wait_apart(&mut self, g: &mut Game, intel: &Intel, ids: &[u32], at: Pos) {
        if ids.is_empty() {
            return;
        }
        let to = self.wait_at(g, intel, ids, at);
        self.field.apart.extend(ids.iter().map(|&id| (id, to)));
    }

    /// Orders for those who wait at a place, and where exactly that is.
    fn wait_at(&self, g: &mut Game, intel: &Intel, ids: &[u32], at: Pos) -> Pos {
        let me = self.me;
        // (Henry, 2026-12-07: "I'd prefer if the units sat still while idle rather than
        // making jiggly clumps".) The place to stand is never inside a building, which
        // nothing can get to: it's just outside, on the enemy's side.
        let mut to = at;
        let area: i64 = ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| (g.world.kinds[u.kind].radius as i64).pow(2)).sum();
        // (About the room they take up, standing together.)
        let room = area.isqrt() * 13 / 10;
        let inside = g.buildings.iter().filter(|b| b.owner == me).find(|b| in_or_on(to, (b.x, b.y, g.building_kinds[b.kind].w, g.building_kinds[b.kind].h), intel.alike));
        if let Some(b) = inside {
            let k = &g.building_kinds[b.kind];
            let c = g.building_center(b);
            let out = k.w.max(k.h) as i64 * T / 2 + T / 2 + room / 2;
            let d = c.dist(intel.enemy_home).max(1);
            let stand = Pos::new(c.x + ((intel.enemy_home.x - c.x) as i64 * out / d) as i32, c.y + ((intel.enemy_home.y - c.y) as i64 * out / d) as i32);
            let (tx, ty) = intel.tile_of(stand);
            if !g.world.is_blocked(tx, ty) {
                to = stand;
            }
        }
        // Near enough is where they all have room: any nearer and they'd push at each other
        // for a spot for ever. A unit that gets that near stops there.
        let close = (3 * T + (ids.len() as i64).min(60) * T / 12).max(T + room);
        let there: Vec<u32> = ids
            .iter()
            .copied()
            // (Sent to where it was a moment ago counts: the place moves a little as the
            // army's room does.)
            .filter(|&id| g.fighter(id).is_some_and(|f| f.target.is_none() && matches!(f.order, Order::AttackMove(p) if p.dist(to) <= T)) && g.world.unit(id).is_some_and(|u| u.pos.dist(to) <= close))
            .collect();
        if !there.is_empty() {
            g.order_stop_units(&there);
        }
        self.send_or_recall(g, intel, ids, to, close);
        to
    }

    /// Sends those who wait somewhere there (`send`). Nobody chases off across the map, though:
    /// a fighter that's got well out in front of where it's wanted, and isn't at a base either,
    /// is called back, and comes without stopping to fight.
    ///
    /// Not out of a fight that it's in, though: walking away from what's shooting at it, it
    /// would only be shot in the back. (One that's running after somebody who can't reach it
    /// isn't in a fight: two followed a scout home across the map.)
    fn send_or_recall(&self, g: &mut Game, intel: &Intel, ids: &[u32], to: Pos, close: i64) {
        let me = self.me;
        let far = to.dist(intel.enemy_home);
        let (strayed, rest): (Vec<u32>, Vec<u32>) = ids.iter().copied().partition(|&id| {
            g.world.unit(id).is_some_and(|u| {
                self.kinds[u.kind].mobile
                    && u.pos.dist(to) > 14 * T
                    && u.pos.dist(intel.enemy_home) + 4 * T < far
                    && !g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(u.pos) < 10 * T)
                    && (u.pos.dist(to) > 30 * T || !self.in_contact(g, intel, u))
            })
        });
        let recall: Vec<u32> = strayed.into_iter().filter(|&id| !matches!(g.fighter(id).map(|f| &f.order), Some(Order::Move(p)) if *p == to)).collect();
        if !recall.is_empty() {
            order_to(g, (self.level, self.home), &recall, to, false);
        }
        self.send(g, &rest, to, close);
    }

    /// Whether an enemy that fights is near enough a unit to hit it, or all but.
    fn in_contact(&self, g: &Game, intel: &Intel, u: &autorts_sim::world::Unit) -> bool {
        let radius = |k: usize| g.world.kinds[k].radius as i64;
        intel.seen.iter().any(|s| intel.power[s.kind] > 0 && g.units[s.kind].gather.is_empty() && s.pos.dist(u.pos) <= self.kinds[s.kind].range + T + radius(u.kind) + radius(s.kind))
    }

    /// Once a second: whether to attack, and where; whether to carry on; where to stand when
    /// attacked. As `think`, with every fight asked about on one second and answered the next.
    #[allow(clippy::too_many_arguments)]
    fn think5(&mut self, g: &Game, intel: &Intel, fighters: &[u32], army: &[u32], reserve: &[u32], anchor: Option<Pos>, rally: Pos) {
        let tick = g.world.tick;
        let me = self.me;
        let sec = TICKS_PER_SECOND as u64;
        let supply = g.player(me).supply_used2 as f64 / (g.rules.max_supply * 2.0);
        let maxed = supply >= 0.92;
        if supply < 0.7 {
            self.committed = false;
        }
        let all_power = power(g, intel, fighters);
        let looked = self.looked_at.is_some_and(|t| tick < t + 40 * sec);
        self.keep_count(g, intel, fighters, anchor.unwrap_or(rally));
        // (What was asked in one mode is no use in another.)
        if self.mode != Mode::Gather {
            self.forget_gathering();
        }
        if self.mode != Mode::Attack {
            self.carry_asked = None;
            self.way_asked = None;
            self.forget(&[Q::CarryOn, Q::CarryOnRun, Q::OnTheWay]);
            self.field.closing = None;
            self.field.with_all = false;
            self.field.rest = None;
            self.field.finish.parts.clear();
        }
        match self.mode {
            Mode::Gather => {
                // Attacked at home, or with some of the enemy's near this army: meet them,
                // unless that would go badly.
                let from = anchor.unwrap_or(rally);
                let threat = self.parties.army;
                let coming = threat.map(|t| t.0).or_else(|| self.nearby(g, intel, from, rally, all_power, tick));
                // Shelled from out of sight: what's doing it is most likely what was last seen
                // nearby. With nothing remembered there, the army gets out from under it.
                let hidden = if tick < self.shelled_until && coming.is_none() {
                    let about = self.enemy_about(g, intel, from, 14 * T, 22 * T, 40);
                    Some(intel.frame.mean(about.units.iter().map(|u| u.pos)))
                } else {
                    None
                };
                let home = |at: Pos| g.buildings.iter().filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).map(|b| g.building_center(b)).min_by_key(|c| (c.dist(at), intel.frame.key(*c)));
                if let Some(None) = hidden {
                    self.defend_at = home(from);
                    self.forget_gathering();
                    return;
                }
                let far = hidden.is_some();
                // (Only so far, though: the army isn't drawn out across the map after whatever
                // shows itself. Beyond reach of its post and the bases, it lets them come.)
                let leash = |at: &Pos| threat.is_some() || at.dist(rally) < LEASH * T || g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(*at) < 12 * T);
                if let Some(at) = coming.or(hidden.flatten()).filter(leash) {
                    self.field.hunting = threat.is_none() && !far && at.dist(from) >= UPON * T;
                    self.defend5(g, intel, fighters, from, at, far, home(at));
                    return;
                }
                self.defend_at = None;
                self.gather5(g, intel, fighters, from, looked, maxed, all_power);
            }
            Mode::Attack => {
                let Some(at) = anchor else {
                    self.ends.killed += 1;
                    self.mode = Mode::Gather;
                    return;
                };
                // (Not those at the front door, nor those on their way.)
                if self.finishing(g, intel, fighters, army, at, looked) {
                    self.army = army.iter().copied().collect();
                    self.field.post.out.extend(army.iter().copied());
                    self.carry_asked = None;
                    self.way_asked = None;
                    self.forget(&[Q::CarryOn, Q::CarryOnRun, Q::OnTheWay]);
                } else {
                    self.attack5(g, intel, army, at, looked);
                }
                if self.mode == Mode::Attack
                    && let Some((_, threat)) = self.parties.army
                {
                    // A serious attack at home that the reserve can't handle: come back.
                    let home: i64 = power(g, intel, reserve);
                    if threat * 10 > home * 12 && threat * 10 > all_power * 3 {
                        self.ends.called += 1;
                        self.mode = Mode::Gather;
                        self.next_think = tick;
                    }
                }
            }
            Mode::Retreat(until) => {
                let back = anchor.is_none_or(|at| at.dist(rally) < 6 * T);
                if back || tick >= until {
                    self.mode = Mode::Gather;
                }
            }
        }
    }

    /// The enemies near the army to do something about, by the nearest of them to it: a group
    /// that's upon it, or one farther off that's more than a stray scout and isn't let be. (Not
    /// whoever the guards are seeing to.)
    fn nearby(&self, g: &Game, intel: &Intel, from: Pos, rally: Pos, all_power: i64, tick: u64) -> Option<Pos> {
        let near: Vec<(Pos, i64)> = intel
            .seen
            .iter()
            .filter(|s| intel.power[s.kind] > 0 && g.units[s.kind].gather.is_empty() && s.pos.dist(from) < HUNTS * T && !self.parties.guarded(s.id))
            .map(|s| (s.pos, s.power))
            .collect();
        // (Of what's near, whatever's nearest and those with it: the middle of two groups is
        // neither.)
        let nearest = near.iter().map(|n| n.0).min_by_key(|p| (p.dist(from), intel.frame.key(*p)))?;
        let group: Vec<(Pos, i64)> = near.into_iter().filter(|(p, _)| p.dist(nearest) < 10 * T).collect();
        let at = intel.frame.mean(group.iter().map(|m| m.0))?;
        let strength: i64 = group.iter().map(|m| m.1).sum();
        let upon = at.dist(from) < UPON * T && group.len() >= 3;
        let left = self.field.let_be.is_some_and(|(p, until)| tick < until && p.dist(at) < 12 * T);
        (upon || (strength * 12 >= all_power && !left && at.dist(rally) < LEASH * T)).then_some(at)
    }

    /// Counts what's been made, and notices who's boxed in and whether the army's being shot at
    /// from out of sight.
    fn keep_count(&mut self, g: &Game, intel: &Intel, fighters: &[u32], at: Pos) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        // (Every fighter counts as made, whatever job it's got: one that comes back from a job
        // it was given as soon as it was made isn't a new one.)
        let everyone = self.everyone(g);
        for &id in &everyone {
            if self.made.insert(id)
                && let Some(u) = g.world.unit(id)
            {
                self.made_worth += worth(g, u.kind) as u64;
                self.last_made = tick;
            }
        }
        // (And a guard can be boxed in as well as anyone.)
        if (tick / sec).is_multiple_of(20) {
            let mut now: BTreeMap<u32, Pos> = BTreeMap::new();
            self.stuck.clear();
            for &id in &everyone {
                let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { continue };
                let going = match &f.order {
                    Order::Move(p) | Order::AttackMove(p) => p.dist(u.pos) > 8 * T,
                    _ => false,
                };
                if going && self.kinds[u.kind].mobile && f.target.is_none() && self.was_at.get(&id).is_some_and(|was| was.dist(u.pos) < T) {
                    self.stuck.insert(id);
                }
                now.insert(id, u.pos);
            }
            self.was_at = now;
        }
        // Under fire from something out of sight (it outranges what the army can see): a
        // fighter hurt with no enemy in view anywhere near it. (One of the army, that is, which
        // is at `at`, and not of what poisoned it earlier: half the times the army ran home from
        // nobody, it was a scout or somebody new that had been hit, or the poison: 2026-12-23.)
        let mut now: BTreeMap<u32, i64> = BTreeMap::new();
        for &id in fighters {
            let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { continue };
            if u.pos.dist(at) > 14 * T || !f.poisons.is_empty() {
                continue;
            }
            now.insert(id, f.hp);
            if self.health.get(&id).is_some_and(|&was| f.hp < was) && !intel.seen.iter().any(|s| intel.power[s.kind] > 0 && s.pos.dist(u.pos) < 9 * T) {
                self.shelled_until = tick + 4 * sec;
            }
        }
        self.health = now;
    }

    /// Something's near or coming, at `at`: meet it, or give way (at home, to `stand`)? Asked
    /// about every two seconds; the answer to the last asking is acted on here.
    #[allow(clippy::too_many_arguments)]
    fn defend5(&mut self, g: &Game, intel: &Intel, fighters: &[u32], from: Pos, at: Pos, far: bool, stand: Option<Pos>) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        self.attack_asked = None;
        self.forget(&[Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome, Q::NoArmy]);
        let at_home = self.parties.army.is_some();
        let hunting = self.field.hunting;
        // (Where to meet it if it's not a threat at home, which has a place of its own.)
        let meet = (!at_home).then_some(at);
        if let Some((fallen_back, ran)) = self.defend_asked.take() {
            let p = self.answer(Q::Defend).unwrap_or_default();
            let run = self.answer(Q::DefendRun).filter(|_| ran);
            self.last_tried = Some(p);
            if hunting && !p.worth_it(120) {
                // Not worth going for: it's let be, and the army stays at its post.
                self.field.let_be = Some((at, tick + LET_BE * sec));
                self.field.answered = None;
                self.defend_at = None;
                return;
            }
            self.defend_at = meet;
            // (Having fallen back, it takes a clearly better fight to come out again.)
            if !p.worth_it(if fallen_back { 110 } else { 80 }) && !Tactics::cheap(&p) && (fallen_back || !Tactics::stay(&p, run)) {
                self.defend_at = stand;
                if !at_home {
                    // There's ground to give: it falls back along the way it came.
                    if !fallen_back {
                        self.step_back(tick, from, 16);
                    }
                    self.defend_at = Some(self.post_at(g));
                }
            }
        }
        if tick >= self.next_defend {
            self.next_defend = tick + 2 * sec;
            let mut mine = self.side_of(g, intel, fighters, at, if hunting { HUNTS + 4 } else { MEETS } * T);
            let off = from.dist(at);
            if at_home && off >= MEETS * T && fighters.len() >= AN_ARMY {
                // (There was nobody near it to ask about, or the first few. An army that had
                // fallen back to a hall farther off than this set out again at once, with the
                // fight as lost as before, and fell back again on the way: 2026-12-24.)
                // (Of those who could get there: one that's boxed in, or stands where it is for
                // good, is no help.)
                let walks = |kind: usize| self.kinds[kind].mobile || self.kinds[kind].packs_to.is_some();
                let all: Vec<(usize, i64)> = fighters.iter().filter(|id| !self.stuck.contains(id)).filter_map(|&id| Some((g.world.unit(id)?.kind, g.fighter(id)?.hp))).filter(|&(kind, _)| walks(kind)).collect();
                let there = Pos::new(at.x + ((from.x - at.x) as i64 * GOT_THERE * T / off) as i32, at.y + ((from.y - at.y) as i64 * GOT_THERE * T / off) as i32);
                mine.units = Tactics::placed(&all, there, self.facing(at), Tactics::ties(intel));
            }
            let theirs = if far { self.enemy_about(g, intel, at, 14 * T, 14 * T, 40) } else { self.enemy_near(g, intel, at, 14 * T) };
            if !theirs.is_empty() && !mine.units.is_empty() {
                let fallen_back = self.defend_at.is_some_and(|d| d.dist(at) > 4 * T);
                // (Running is only weighed by an army that hasn't fallen back.)
                let ran = !fallen_back && !hunting && !theirs.units.is_empty();
                let sides = (mine, theirs);
                self.ask(Q::Defend, g, &sides, 20, false);
                if ran {
                    self.ask(Q::DefendRun, g, &sides, 12, true);
                }
                self.defend_asked = Some((fallen_back, ran));
            } else {
                self.defend_at = meet;
            }
        }
    }

    /// Gathered, with nothing coming: whether to go and attack. Asked about every five seconds,
    /// and decided a second on.
    #[allow(clippy::too_many_arguments)]
    fn gather5(&mut self, g: &Game, intel: &Intel, fighters: &[u32], from: Pos, looked: bool, maxed: bool, all_power: i64) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        self.defend_asked = None;
        self.forget(&[Q::Defend, Q::DefendRun]);
        // (The guards would be there if the enemy came: for holding home, they count.)
        let at_home = self.at_home(g);
        if fighters.is_empty() {
            // With no army at all, the build layer still wants to know whether the enemy has one.
            self.attack_asked = None;
            self.forget(&[Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome]);
            if let Some(p) = self.answer(Q::NoArmy) {
                self.towers_wanted = !p.worth_it(130);
            }
            if tick >= self.next_think {
                self.next_think = tick + 5 * sec;
                match self.at_home_plan(g, intel, &at_home, looked) {
                    Ok(beaten) => self.towers_wanted = beaten,
                    Err(sides) => self.ask(Q::NoArmy, g, &sides, 25, false),
                }
            }
            return;
        }
        self.forget(&[Q::NoArmy]);
        if let Some(p) = self.answer(Q::AtHome) {
            self.towers_wanted = !p.worth_it(130);
        }
        if let Some(asked) = self.attack_asked.take() {
            // The answers to what was asked a second ago, put together: the fight with the
            // workers called out counts if the first came out well, or there wasn't one.
            let tried = asked.plan.map(|(centre, first, with_workers)| {
                let mut p = self.answer(Q::Attack).filter(|_| first);
                let called_out = self.answer(Q::AttackWorkers).filter(|_| with_workers);
                if called_out.is_some() && p.is_none_or(|p| p.decisive()) {
                    p = called_out;
                }
                (centre, p)
            });
            if !self.set_out(g, intel, fighters, looked, maxed, all_power, tried) {
                // Not going: then is the army safe out in front, or should it wait at home,
                // with what shoots there?
                let out = match asked.outmatched {
                    Asked::Nothing => None,
                    Asked::Known(out) => Some(out),
                    Asked::Fight => self.answer(Q::Outmatched).map(|p| self.outmatched_by(p)),
                };
                if let Some(out) = out {
                    // (Twice in a row, unless they're coming: near even odds the answer turns
                    // with every unit made, and the army would walk to and fro by it.)
                    self.field.otherwise = if out == self.hold_back { 0 } else { self.field.otherwise + 1 };
                    if self.field.otherwise >= 2 || (out && self.coming_near(g, intel)) {
                        self.hold_back = out;
                        self.field.otherwise = 0;
                    }
                    if !out {
                        self.towers_wanted = false;
                    } else {
                        // (Only asked about when it's wanted: before, it was tried with the
                        // rest every time.)
                        match self.at_home_plan(g, intel, &at_home, looked) {
                            Ok(beaten) => self.towers_wanted = beaten,
                            Err(sides) => self.ask(Q::AtHome, g, &sides, 25, false),
                        }
                    }
                }
            }
            self.forget(&[Q::Attack, Q::AttackWorkers, Q::Outmatched]);
            return;
        }
        if tick < self.next_think {
            return;
        }
        self.next_think = tick + 5 * sec;
        // (Those that would go are together, and they close up on the way.)
        let go = self.who_goes(g, fighters);
        let plan = self.plan5(g, intel, &go, from, looked, false);
        if let Some(plan) = &plan {
            if let Some(sides) = &plan.first {
                self.ask(Q::Attack, g, sides, 30, false);
            }
            if let Some(sides) = &plan.with_workers {
                self.ask(Q::AttackWorkers, g, sides, 30, false);
            }
        }
        // Not going, the army may be better off nearer home: asked about now too, in case.
        let outmatched = match self.outmatched_plan(g, intel, &at_home, from, looked) {
            None => Asked::Nothing,
            Some(Ok(out)) => Asked::Known(out),
            Some(Err(sides)) => {
                self.ask(Q::Outmatched, g, &sides, 20, false);
                Asked::Fight
            }
        };
        self.attack_asked = Some(AttackAsked { plan: plan.map(|p| (p.centre, p.first.is_some(), p.with_workers.is_some())), outmatched, at_home: Asked::Nothing });
    }

}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    const SEC: u64 = TICKS_PER_SECOND as u64;

    /// Two barracks of the enemy's, seen when this side has none, and no second base: it's all
    /// in, and it's taken to have most of the army they could have made. With as many places of
    /// this side's own it isn't, nor once a second base of its is known, and then it's taken to
    /// have what's been seen and a little.
    #[test]
    fn an_enemy_that_only_makes_fighters_is_believed_to_have_them() {
        for (own, second) in [(false, false), (true, false), (false, true)] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            each_looks(&mut g, &mut bots);
            let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
            let theirs = g.buildings.iter().find(|b| b.owner == 2).unwrap();
            let (hall, at) = (theirs.kind, (theirs.x, theirs.y));
            let barracks = g.building_kind_index(g.player(2).faction, "barracks").unwrap();
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &mut bots[0].intel);
            t.looked_at = Some(u64::MAX / 2);
            for (id, kind, (x, y)) in [(9001, hall, at), (9002, barracks, off(enemy, home, 8, 0).tile()), (9003, barracks, off(enemy, home, 12, 0).tile())] {
                intel.known.insert(id, crate::intel::Known { kind, x, y, ready_at: 0 });
            }
            if own {
                for ahead in [8, 12] {
                    let (x, y) = off(home, enemy, ahead, 6).tile();
                    g.add_building(barracks, 1, x, y, true);
                }
            }
            // (Three minutes: the barracks have to be paid for first.)
            for _ in 0..45 {
                g.world.tick += 4 * SEC;
                t.safety(&g, intel);
            }
            assert_eq!(t.all_in, !own, "own places {own}");
            if second {
                let (x, y) = off(enemy, home, 30, 0).tile();
                intel.known.insert(9004, crate::intel::Known { kind: hall, x, y, ready_at: g.world.tick + 60 * SEC });
                t.safety(&g, intel);
                assert!(!t.all_in, "a second base, though it's still going up");
            }
            let (places, money) = t.enemy_could_have(intel);
            let could = places.min(money);
            assert!(could > 200, "{could}");
            assert_eq!(t.reckoned as u64 * 2 > could, !own && !second, "own places {own}, second base {second}: reckoned {} of the {could} there could be", t.reckoned);
        }
    }

    /// While an enemy that's all in loses what it sends, it's taken to have no more on its way
    /// than it's just made; and once it's sent none for a while, whatever it could have again.
    #[test]
    fn an_enemy_whose_fighters_keep_dying_has_no_army_hidden() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        each_looks(&mut g, &mut bots);
        let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
        let barracks = g.building_kind_index(g.player(2).faction, "barracks").unwrap();
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &mut bots[0].intel);
        t.looked_at = Some(u64::MAX / 2);
        for (id, ahead) in [(9002, 8), (9003, 12)] {
            let (x, y) = off(enemy, home, ahead, 0).tile();
            intel.known.insert(id, crate::intel::Known { kind: barracks, x, y, ready_at: 0 });
        }
        let mut reckoned = |seconds: u64, killed: u64| {
            intel.killed_worth += killed;
            for _ in 0..seconds / 4 {
                g.world.tick += 4 * SEC;
                t.safety(&g, intel);
            }
            assert!(t.all_in);
            (t.reckoned as u64, t.enemy_rate)
        };
        let (before, rate) = reckoned(180, 0);
        assert!(before > rate * 40, "nothing killed: {before}, at {rate} a second");
        let (scout, rate) = reckoned(4, 60);
        assert!(scout > rate * 40, "one killed, which may have been a scout: {scout}, at {rate} a second");
        let (after, rate) = reckoned(4, 60);
        assert!(after > 0 && after <= rate * 30, "two killed just now: {after}, at {rate} a second");
        let (later, rate) = reckoned(SENDING_FOR + 4, 0);
        assert!(later > rate * 40, "none for a while: {later}, at {rate} a second");
    }

    /// An enemy that's all in isn't taken to have grown as this side has.
    #[test]
    fn an_enemy_that_only_makes_fighters_has_its_own_workers_to_pay_for_them() {
        let (_, mut bots, _) = begun("two-fronts", [0, 0]);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        (t.enemy_made, t.enemy_income, t.enemy_spent) = (3000, 900, 300);
        (t.enemy_income_like_mine, t.enemy_spent_like_mine) = (3500, 1000);
        for (all_in, money) in [(false, 2500), (true, 600)] {
            t.all_in = all_in;
            assert_eq!(t.enemy_could_have(intel), (3000, money), "all in {all_in}");
        }
    }

    /// A base isn't held if the enemy's left standing in it, however many it lost; and against
    /// an enemy that's all in it has to have been held a while.
    #[test]
    fn a_fair_trade_that_loses_the_base_isnt_holding_it() {
        let fight = |mine, mine_lost, theirs, theirs_lost| Prediction { mine, mine_lost, theirs, theirs_lost };
        let even = fight(180, 180, 540, 190);
        assert!(even.worth_it(HOLD) && Tactics::overrun(&even), "three for three of nine");
        assert!(Tactics::overrun(&fight(120, 0, 400, 100)), "two that can't be hit, over a base that's gone");
        assert!(!Tactics::overrun(&fight(300, 200, 300, 250)) && !Tactics::overrun(&fight(100, 100, 100, 100)));

        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &mut bots[0].intel);
        // (One wraith over ten firebats, who can't shoot up.)
        let of = |id: &str, n: i32, ahead: i64| {
            let kind = kind(&g, id);
            let units = (0..n).map(|i| SimUnit { kind, pos: off(intel.home, intel.enemy_home, ahead, (i - n / 2) as i64), hp: g.max_hp(kind) }).collect();
            Side { units, buildings: Vec::new() }
        };
        let sides = (of("wraith", 1, 6), of("firebat", 10, 12));
        t.ask(Q::Safety, &g, &sides, 25, false);
        t.next_safety = u64::MAX;
        t.decide5(&mut g, intel);
        assert!(t.exposed, "nothing lost, and the base is gone");
        for all_in in [false, true] {
            t.all_in = all_in;
            t.found_exposed(100 * SEC, true);
            assert!(t.exposed);
            for (later, still) in [(4, all_in), (HELD_FOR - 1, all_in), (HELD_FOR, false)] {
                t.found_exposed((100 + later) * SEC, false);
                assert_eq!(t.exposed, still, "{later} s on, all in {all_in}");
            }
        }
    }

    /// A small group near the army is gone for, a big one's let be and the army stays at its
    /// post, and one that's far from the post isn't chased; alike from both ends.
    #[test]
    fn a_group_the_army_beats_is_gone_for() {
        for map in EVEN {
            // (How many of them, how far along the way from the army, and whether they're gone for.)
            for (n, tiles, gone_for) in [(3, 15, true), (30, 15, false), (3, 32, false)] {
                let (mut g, mut bots, twin) = begun(map, [0, 0]);
                let marine = kind(&g, "marine");
                let post = bots[0].tactics.as_ref().unwrap().paths4.0.len() / 4;
                let at = bots[0].tactics.as_ref().unwrap().on_path(post);
                let there = bots[0].tactics.as_ref().unwrap().on_path(post + tiles);
                let mut ids = [Vec::new(), Vec::new()];
                for i in 0..12 {
                    let p = Pos::new(at.x + (i % 4 - 2) * TILE, at.y + (i / 4 - 1) * TILE);
                    ids[0].push(g.spawn_unit(1, marine, p));
                    ids[1].push(g.spawn_unit(2, marine, twin(p)));
                }
                for i in 0..n {
                    let p = Pos::new(there.x + (i % 6 - 3) * TILE, there.y + (i / 6 - 2) * TILE);
                    g.spawn_unit(2, marine, p);
                    g.spawn_unit(1, marine, twin(p));
                }
                // (A worker of each side's is near enough to see them.)
                let eye = bots[0].tactics.as_ref().unwrap().on_path(post + tiles - 4);
                let scv = kind(&g, "scv");
                g.spawn_unit(1, scv, eye);
                g.spawn_unit(2, scv, twin(eye));
                each_looks(&mut g, &mut bots);
                assert!(bots.iter().all(|b| b.intel.seen.iter().filter(|s| s.kind == marine).count() >= n as usize), "{map}: they're in sight");
                let goes = [0, 1].map(|i| {
                    let (t, intel) = (bots[i].tactics.as_mut().unwrap(), &bots[i].intel);
                    t.field.post.at = post;
                    t.field.post.out = ids[i].iter().copied().collect();
                    let from = t.anchor(&g, &ids[i]).unwrap();
                    let all = power(&g, intel, &ids[i]);
                    let near = t.nearby(&g, intel, from, from, all, 1000 * SEC);
                    let Some(near) = near else { return None };
                    t.field.hunting = near.dist(from) >= UPON * T;
                    // Asked, and answered a second on.
                    t.defend5(&g, intel, &ids[i], from, near, false, None);
                    t.defend5(&g, intel, &ids[i], from, near, false, None);
                    t.defend_at.map(|p| if i == 0 { p } else { twin(p) })
                });
                match goes {
                    [Some(a), Some(b)] => assert!(gone_for && a.dist(b) <= T / 4 && a.dist(there) < 5 * T, "{map}, {n} at {tiles}: {goes:?}"),
                    [None, None] => assert!(!gone_for, "{map}, {n} at {tiles}"),
                    _ => panic!("{map}, {n} at {tiles}: {goes:?}"),
                }
            }
        }
    }

    /// An army that's on its way to a group stays where it's got to for a while when the group
    /// steps out of sight, and only then goes back to its post; and if that's farther out than
    /// the army is, not even then. Alike from both ends.
    #[test]
    fn an_army_stays_a_while_where_it_lost_sight_of_who_it_went_for() {
        for (map, farther) in EVEN.into_iter().flat_map(|map| [(map, false), (map, true)]) {
            let (mut g, mut bots, twin) = begun(map, [0, 0]);
            let marine = kind(&g, "marine");
            let (door, at, there) = {
                let t = bots[0].tactics.as_ref().unwrap();
                let door = t.front_door(&g);
                (door, t.on_path(door + 11), t.on_path(door + 22))
            };
            let mut ids = [Vec::new(), Vec::new()];
            for i in 0..12 {
                let p = Pos::new(at.x + (i % 4 - 2) * TILE, at.y + (i / 4 - 1) * TILE);
                ids[0].push(g.spawn_unit(1, marine, p));
                ids[1].push(g.spawn_unit(2, marine, twin(p)));
            }
            let mut group = Vec::new();
            for i in 0..3 {
                let p = Pos::new(there.x + (i - 1) * TILE, there.y);
                group.extend([g.spawn_unit(2, marine, p), g.spawn_unit(1, marine, twin(p))]);
            }
            // (A worker of each side's is near enough to see them.)
            let eye = bots[0].tactics.as_ref().unwrap().on_path(door + 18);
            let scv = kind(&g, "scv");
            g.spawn_unit(1, scv, eye);
            g.spawn_unit(2, scv, twin(eye));
            for (i, b) in bots.iter_mut().enumerate() {
                let t = b.tactics.as_mut().unwrap();
                (t.next_safety, t.next_think) = (u64::MAX, u64::MAX);
                t.field.post.at = if farther { door + 21 } else { door };
                t.field.post.out = ids[i].iter().copied().collect();
            }
            // Where each side's army is sent after another second, with the group in sight or not.
            let mut second = |bots: &mut [crate::Bot; 2], shown: bool| {
                g.world.tick += SEC;
                each_looks(&mut g, bots);
                let sent = [0, 1].map(|i| {
                    let b = &mut bots[i];
                    b.intel.seen.retain(|s| shown || !group.contains(&s.id));
                    let t = b.tactics.as_mut().unwrap();
                    t.decide5(&mut g, &mut b.intel);
                    t.objective
                });
                assert!(sent[0].dist(twin(sent[1])) <= T, "{map}: each other's twins: {sent:?}");
                sent[0]
            };
            for _ in 0..3 {
                second(&mut bots, true);
            }
            assert!(second(&mut bots, true).dist(there) < 5 * T, "{map}: they're gone for");
            for s in 1..STAYS {
                assert!(second(&mut bots, false).dist(at) < 3 * T, "{map}, post farther out {farther}: after {s} s out of sight");
            }
            let back = second(&mut bots, false);
            assert_eq!(back.dist(at) < 3 * T, farther, "{map}, post farther out {farther}: then to {:?}", back.tile());
        }
    }

    /// An army that's fallen back to a hall far from who's at another base doesn't set out
    /// again for a fight it would lose, though none of it's near enough to try; and it does for
    /// one that it wins, unless most of it's boxed in. The first few just go, as they always
    /// have.
    #[test]
    fn an_army_far_from_home_asks_before_it_goes() {
        for (mine, n, boxed_in, goes) in [(10, 24, 0, false), (10, 4, 0, true), (10, 4, 8, false), (AN_ARMY as i64 - 1, 24, 0, true)] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let marine = kind(&g, "marine");
            let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
            let at = off(home, enemy, 34, 0);
            let ids: Vec<u32> = (0..mine).map(|i| g.spawn_unit(1, marine, off(home, enemy, 4 + i / 5, i % 5 - 2))).collect();
            for i in 0..n {
                g.spawn_unit(2, marine, off(at, enemy, i / 6, i % 6 - 3));
            }
            g.spawn_unit(1, kind(&g, "scv"), off(at, home, 1, 0));
            each_looks(&mut g, &mut bots);
            assert!(bots[0].intel.seen.len() >= n as usize, "they're in sight");
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
            t.parties.army = Some((at, 1000));
            t.stuck = ids[..boxed_in].iter().copied().collect();
            t.defend_at = Some(home);
            for _ in 0..3 {
                t.next_defend = 0;
                t.defend5(&g, intel, &ids, home, at, false, Some(home));
            }
            assert_eq!(t.defend_at, if goes { None } else { Some(home) }, "{mine} against {n}, {boxed_in} boxed in");
        }
    }

    /// A fighter of the army's that's hurt with nobody in sight near it has the army get out from
    /// under whatever that is. One that's hurt far from the army, or by the poison it was given
    /// earlier, has not. (The whole army ran home for those, half the times it did.)
    #[test]
    fn only_the_army_itself_is_shelled() {
        let hurt = |tiles: i64, poisoned: bool| {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let marine = kind(&g, "marine");
            let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
            let at = off(home, enemy, 30, 0);
            let mut ids: Vec<u32> = (0..8).map(|i| g.spawn_unit(1, marine, Pos::new(at.x + (i % 4) * TILE, at.y + (i / 4) * TILE))).collect();
            ids.push(g.spawn_unit(1, marine, off(at, enemy, tiles, 0)));
            each_looks(&mut g, &mut bots);
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
            t.keep_count(&g, intel, &ids, at);
            let f = g.fighters.get_mut(&ids[8]).unwrap();
            f.hp -= 1000;
            if poisoned {
                f.poisons.push((10, 100, true));
            }
            g.world.tick += SEC;
            t.keep_count(&g, intel, &ids, at);
            t.shelled_until > g.world.tick
        };
        assert!(hurt(3, false));
        assert!(!hurt(25, false), "one that's gone off by itself");
        assert!(!hurt(3, true), "poison");
    }

    /// Whether the army would lose to the enemy's whole army in the open is asked of everybody
    /// at home, wherever they stand: they'd be there by the time it came. (Asked of those who
    /// happened to be near the middle, an army half as strong again stood in its base.)
    #[test]
    fn everybody_counts_when_its_asked_who_is_stronger() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let marine = kind(&g, "marine");
        let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
        let ids: Vec<u32> = (0..12).map(|i| g.spawn_unit(1, marine, off(home, enemy, if i < 6 { 10 } else { 36 }, i % 6))).collect();
        for i in 0..8 {
            g.spawn_unit(2, marine, off(home, enemy, 42, i - 4));
        }
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_ref().unwrap(), &bots[0].intel);
        let from = off(home, enemy, 10, 3);
        let Some(Err((mine, _))) = t.outmatched_plan(&g, intel, &ids, from, true) else { panic!("there's a fight to try") };
        assert_eq!(mine.units.len(), 12);
        let place = |u: &SimUnit| u.pos.dist(from) / T;
        assert!(mine.units.iter().all(|u| place(u) < 8), "as if they'd gathered: {:?}", mine.units.iter().map(place).collect::<Vec<_>>());
    }
}
