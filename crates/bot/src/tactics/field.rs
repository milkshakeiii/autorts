//! What bot v5's army does (level 5): gather, attack, fall back or answer what's at home, once
//! a second (`decide5`).
//!
//! It began as what bot v4 does (`Tactics::decide` and `think`, with the fights asked about a
//! second ahead), and it's free to go its own way: nothing older comes through here. What
//! it's made of is still shared: what an attack would be tried with (`attack_plan`), where the
//! army waits (`rally`, `home_stand`), what the enemy's reckoned to have, the sending.
//!
//! Each second goes in this order, and each step has the ones before it to go by:
//! the enemies at home are sorted into parties; the scouts, the raids and the guards have who
//! they need, in that order (`jobs`); whoever's left is the army, which decides (`think5`) and
//! is sent; then those with no attack follow it, and the workers are told of what's theirs.
//!
//! An attack goes on while others are out: a fight's tried with the army alone, since the rest
//! wouldn't be there, and those who come back from a job wait with the reserve.

use super::*;

/// What the army's part of the layer keeps to itself.
#[derive(Clone, Debug, Default)]
pub(super) struct Field {
    /// The strength of every fighter this side has, whatever it's doing. (An attack that's
    /// called off waits until this has grown: a raid come home isn't a bigger army.)
    whole: i64,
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
            if self.ready(&[Q::Safety], tick)
                && let Some(p) = self.answer(Q::Safety)
            {
                self.exposed = !p.worth_it(HOLD);
            }
            if tick >= self.next_safety {
                self.next_safety = tick + 4 * sec;
                self.safety(g, intel);
            }
        }
        let rally = if self.hold_back { self.home_stand(g, intel) } else { self.rally(g, intel) };

        // The army and the reserve.
        self.army.retain(|id| fighters.contains(id));
        if self.mode != Mode::Attack {
            self.army = fighters.iter().copied().collect();
        }
        let army: Vec<u32> = self.army.iter().copied().collect();
        let reserve: Vec<u32> = fighters.iter().copied().filter(|id| !self.army.contains(id)).collect();
        let anchor = self.anchor(g, &army);
        self.think5(g, intel, &fighters, &army, &reserve, anchor, rally);

        // Orders for the army.
        let threat_at = self.parties.army.map(|(p, _)| {
            let (tx, ty) = intel.tile_of(p);
            Pos::tile_center(tx, ty)
        });
        match self.mode {
            Mode::Gather => self.gather_at(g, intel, &fighters, threat_at, rally),
            Mode::Attack => self.press_on(g, intel, &army, &reserve, anchor.unwrap_or(rally), threat_at, rally),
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
            }
        }

        self.support(g, intel, anchor.unwrap_or(rally), rally);
        self.workers(g, intel, self.parties.workers);
    }

    /// Orders for an army that's gathered: to what it answers at home, or to where it waits.
    fn gather_at(&mut self, g: &mut Game, intel: &Intel, fighters: &[u32], threat_at: Option<Pos>, rally: Pos) {
        let me = self.me;
        self.objective = self.defend_at.or(threat_at).unwrap_or(rally);
        let mut close = if threat_at.is_some() || self.defend_at.is_some() { 2 * T } else { 3 * T + (fighters.len() as i64).min(60) * T / 12 };
        if threat_at.is_none() {
            // (Henry, 2026-12-07: "I'd prefer if the units sat still while idle rather than
            // making jiggly clumps".) The place to stand is never inside a building, which
            // nothing can get to: it's just outside, on the enemy's side.
            let to = self.objective;
            let area: i64 = fighters.iter().filter_map(|&id| g.world.unit(id)).map(|u| (g.world.kinds[u.kind].radius as i64).pow(2)).sum();
            // (About the room the army takes up, standing together.)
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
                    self.objective = stand;
                }
            }
            // Near enough is where the whole army has room: any nearer and they'd push at each
            // other for a spot for ever. A unit that gets that near stops there.
            let to = self.objective;
            close = close.max(T + room);
            let there: Vec<u32> = fighters
                .iter()
                .copied()
                // (Sent to where it was a moment ago counts: the place moves a little as the
                // army's room does.)
                .filter(|&id| g.fighter(id).is_some_and(|f| f.target.is_none() && matches!(f.order, Order::AttackMove(p) if p.dist(to) <= T)) && g.world.unit(id).is_some_and(|u| u.pos.dist(to) <= close))
                .collect();
            if !there.is_empty() {
                g.order_stop_units(&there);
            }
        }
        self.send_or_recall(g, fighters, self.objective, close);
    }

    /// Sends those who wait at home somewhere (`send`). Nobody chases off across the map,
    /// though: a fighter that's got far from where it's wanted, and isn't at a base either, is
    /// called back, and comes without stopping to fight.
    fn send_or_recall(&self, g: &mut Game, ids: &[u32], to: Pos, close: i64) {
        let me = self.me;
        let (strayed, rest): (Vec<u32>, Vec<u32>) = ids
            .iter()
            .copied()
            .partition(|&id| g.world.unit(id).is_some_and(|u| self.kinds[u.kind].mobile && u.pos.dist(to) > 14 * T && !g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(u.pos) < 10 * T)));
        let recall: Vec<u32> = strayed.into_iter().filter(|&id| !matches!(g.fighter(id).map(|f| &f.order), Some(Order::Move(p)) if *p == to)).collect();
        if !recall.is_empty() {
            order_to(g, (self.level, self.home), &recall, to, false);
        }
        self.send(g, &rest, to, close);
    }

    /// Orders for an army that's attacking, from where it is (`at`), and for the reserve.
    #[allow(clippy::too_many_arguments)]
    fn press_on(&mut self, g: &mut Game, intel: &mut Intel, army: &[u32], reserve: &[u32], at: Pos, threat_at: Option<Pos>, rally: Pos) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        let target = match self.target {
            Some(t) => t,
            None => intel.attack_target(g, at),
        };
        // Keep together on the way: if the army is strung out and nothing's in sight, close up
        // on its middle first.
        let mut spread: Vec<i64> = army.iter().filter_map(|&id| g.world.unit(id)).filter(|u| self.kinds[u.kind].mobile).map(|u| u.pos.dist(at)).collect();
        spread.sort();
        let wide = spread.get(spread.len() * 4 / 5).copied().unwrap_or(0);
        let quiet = !intel.seen.iter().any(|s| s.pos.dist(at) < 12 * T);
        let limit = 6 * T + (army.len() as i64).min(80) * T / 8;
        let gathered = at.dist(target) < 10 * T;
        let mut close_up = quiet && wide > limit && !gathered;
        if close_up && tick >= self.no_closing_until {
            let since = *self.closing_since.get_or_insert(tick);
            if tick >= since + 20 * sec {
                self.no_closing_until = tick + 60 * sec;
                self.closing_since = None;
            }
        } else {
            self.closing_since = None;
        }
        close_up &= tick >= self.no_closing_until;
        self.objective = if close_up { at } else { target };
        crate::trace::say(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            format!("player {} attacks: target {:?}, from {:?}, strung out {wide} of {limit}, quiet {quiet}, gathered {gathered}, closing up {close_up}", self.me, intel.frame.as_read(target, w, h), intel.frame.as_read(at, w, h))
        });
        self.attack_notes = format!(
            "army {} reserve {} target {:?} anchor {:?} wide {}t limit {}t quiet {} gathered {} closing {} threat {:?} committed {}",
            army.len(),
            reserve.len(),
            target.tile(),
            at.tile(),
            wide / T,
            limit / T,
            quiet,
            gathered,
            close_up,
            threat_at.map(|t| t.tile()),
            self.committed
        );
        self.send(g, army, self.objective, 2 * T);
        // The reserve defends, or waits at the rally point until it's worth sending. (Four of it
        // followed one scout from home into the enemy's base, before they were called back as a
        // gathered army is: 2026-12-22.)
        if let Some(t) = threat_at {
            self.send_or_recall(g, reserve, t, 2 * T);
        } else {
            self.send_or_recall(g, reserve, rally, 4 * T);
            let rp = power(g, intel, reserve);
            let ap = power(g, intel, army);
            if rp > 0 && (rp * 4 >= ap || rp >= self.bar / 2) {
                self.army.extend(reserve.iter().copied());
            }
        }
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
        self.keep_count(g, intel, fighters);
        // (What was asked in one mode is no use in another.)
        if self.mode != Mode::Gather {
            self.forget_gathering();
        }
        if self.mode != Mode::Attack {
            self.carry_asked = None;
            self.way_asked = None;
            self.forget(&[Q::CarryOn, Q::CarryOnRun, Q::OnTheWay]);
        }
        match self.mode {
            Mode::Gather => {
                // Attacked at home, or with the enemy's army coming up to this one: meet it,
                // unless that would go badly. Then stand at the nearest main building, with
                // whatever shoots there and the new units coming out.
                let from = anchor.unwrap_or(rally);
                let threat = self.parties.army;
                let coming = threat.map(|t| t.0).or_else(|| {
                    // (Not whoever the guards are seeing to.)
                    let near: Vec<Pos> = intel.seen.iter().filter(|s| intel.power[s.kind] > 0 && g.units[s.kind].gather.is_empty() && s.pos.dist(from) < 14 * T && !self.parties.guarded(s.id)).map(|s| s.pos).collect();
                    if near.len() >= 3 { intel.frame.mean(near.into_iter()) } else { None }
                });
                // Shelled from out of sight: what's doing it is most likely what was last seen
                // nearby. With nothing remembered there, the army gets out from under it.
                let hidden = if tick < self.shelled_until && coming.is_none() {
                    let about = self.enemy_about(g, intel, from, 14 * T, 22 * T, 40);
                    Some(intel.frame.mean(about.units.iter().map(|u| u.pos)))
                } else {
                    None
                };
                let home = |at: Pos| g.buildings.iter().filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).map(|b| g.building_center(b)).min_by_key(|c| c.dist(at));
                if let Some(None) = hidden {
                    self.defend_at = home(from);
                    self.forget_gathering();
                    return;
                }
                let far = hidden.is_some();
                // (Only so far, though: the army isn't drawn out across the map after whatever
                // shows itself. Beyond reach of the gathering place and the bases, it lets
                // them come.)
                let leash = |at: &Pos| threat.is_some() || at.dist(rally) < 12 * T || g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(*at) < 12 * T);
                if let Some(at) = coming.or(hidden.flatten()).filter(leash) {
                    self.defend5(g, intel, fighters, at, far, home(at));
                    return;
                }
                self.defend_at = None;
                self.gather5(g, intel, fighters, from, looked, maxed, all_power);
            }
            Mode::Attack => {
                let Some(at) = anchor else {
                    self.mode = Mode::Gather;
                    return;
                };
                self.attack5(g, intel, army, at, looked);
                if self.mode == Mode::Attack
                    && let Some((_, threat)) = self.parties.army
                {
                    // A serious attack at home that the reserve can't handle: come back.
                    let home: i64 = power(g, intel, reserve);
                    if threat * 10 > home * 12 && threat * 10 > all_power * 3 {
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

    /// Counts what's been made, and notices who's boxed in and whether the army's being shot at
    /// from out of sight.
    fn keep_count(&mut self, g: &Game, intel: &Intel, fighters: &[u32]) {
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
        // fighter hurt with no enemy in view anywhere near it.
        let mut now: BTreeMap<u32, i64> = BTreeMap::new();
        for &id in fighters {
            let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { continue };
            now.insert(id, f.hp);
            if self.health.get(&id).is_some_and(|&was| f.hp < was) && !intel.seen.iter().any(|s| intel.power[s.kind] > 0 && s.pos.dist(u.pos) < 9 * T) {
                self.shelled_until = tick + 4 * sec;
            }
        }
        self.health = now;
    }

    /// Something's coming, at `at`: meet it, or make the stand at home (`stand`)? Asked about
    /// every two seconds; the answer to the last asking is acted on here.
    fn defend5(&mut self, g: &Game, intel: &Intel, fighters: &[u32], at: Pos, far: bool, stand: Option<Pos>) {
        let tick = g.world.tick;
        self.attack_asked = None;
        self.forget(&[Q::Attack, Q::AttackWorkers, Q::Outmatched, Q::AtHome, Q::NoArmy]);
        // (Where to meet it if it's not a threat at home, which has a place of its own.)
        let meet = self.parties.army.is_none().then_some(at);
        if self.ready(&[Q::Defend, Q::DefendRun], tick)
            && let Some((fallen_back, ran)) = self.defend_asked.take()
        {
            let p = self.answer(Q::Defend).unwrap_or_default();
            let run = self.answer(Q::DefendRun).filter(|_| ran);
            self.last_tried = Some(p);
            self.defend_at = meet;
            // (Having fallen back, it takes a clearly better fight to come out again.)
            if !p.worth_it(if fallen_back { 110 } else { 80 }) && (fallen_back || !Tactics::stay(&p, run)) {
                self.defend_at = stand;
            }
        }
        if tick >= self.next_defend {
            self.next_defend = tick + 2 * TICKS_PER_SECOND as u64;
            let mine = self.side_of(g, intel, fighters, at, 18 * T);
            let theirs = if far { self.enemy_about(g, intel, at, 14 * T, 14 * T, 40) } else { self.enemy_near(g, intel, at, 14 * T) };
            if !theirs.is_empty() && !mine.units.is_empty() {
                let fallen_back = self.defend_at.is_some_and(|d| d.dist(at) > 4 * T);
                // (Running is only weighed by an army that hasn't fallen back.)
                let ran = !fallen_back && !theirs.units.is_empty();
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
            if self.ready(&[Q::NoArmy], tick)
                && let Some(p) = self.answer(Q::NoArmy)
            {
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
        if self.ready(&[Q::AtHome], tick)
            && let Some(p) = self.answer(Q::AtHome)
        {
            self.towers_wanted = !p.worth_it(130);
        }
        if self.ready(&[Q::Attack, Q::AttackWorkers, Q::Outmatched], tick)
            && let Some(asked) = self.attack_asked.take()
        {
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
                    self.hold_back = out;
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
        // (The whole army counts, wherever it stands: they close up on the way.)
        let plan = self.attack_plan(g, intel, fighters, from, looked, false);
        if let Some(plan) = &plan {
            if let Some(sides) = &plan.first {
                self.ask(Q::Attack, g, sides, 30, false);
            }
            if let Some(sides) = &plan.with_workers {
                self.ask(Q::AttackWorkers, g, sides, 30, false);
            }
        }
        // Not going, the army may be better off at home: asked about now too, in case.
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

    /// Whether to go and attack, on how the attack tried came out (`tried`: the base, and the
    /// fight there if there was one to try); and if so, it's off.
    #[allow(clippy::too_many_arguments)]
    fn set_out(&mut self, g: &Game, intel: &Intel, fighters: &[u32], looked: bool, maxed: bool, all_power: i64, tried: Option<(Pos, Option<Prediction>)>) -> bool {
        let tick = g.world.tick;
        let me = self.me;
        let sec = TICKS_PER_SECOND as u64;
        // With nothing known of the enemy's army: wait for a big army, or a look that finds the
        // enemy's small.
        let enough = (self.bar / 2).max(intel.enemy_power * 14 / 10);
        let big = if looked { all_power >= enough } else { all_power >= self.bar };
        let (_, estimate) = self.enemy_worth(g, intel, looked);
        // (Called off once, it waits till there's more of an army than there was, or there's a
        // good deal less of the enemy's, or a minute and a half has gone by: a side that can't
        // grow any more would otherwise wait for ever.)
        let again = self.retry.is_none_or(|(power, then)| self.field.whole >= power || (estimate as u64) * 10 <= then as u64 * 7) || tick > self.retry_at + 90 * sec;
        let look_first = !looked && all_power >= enough && self.scouts.is_empty();
        let go = match tried {
            None | Some((_, None)) => {
                if look_first {
                    self.next_scout = self.next_scout.min(tick);
                }
                // (An enemy with nothing that makes a fighter has no more coming than have been
                // seen: once something of it has been, and none of its army is known to be
                // left, there's no bigger army to wait for. Before that it's a scout's to look:
                // an army sent blind goes in one at a time as it's made.)
                let seen = !intel.kinds_seen.is_empty() || !intel.buildings_seen.is_empty();
                (if self.enemy_trains { big } else { tried.is_some() && seen }) && again
            }
            Some((_, Some(p))) => {
                self.last_tried = Some(p);
                // It would go well on what's known: a look would settle it.
                if look_first {
                    self.next_scout = self.next_scout.min(tick);
                }
                // With nothing more coming (no fighter made this last minute), there's nothing
                // to wait for: a good trade will do.
                let stagnant = tick > self.last_made + 60 * sec;
                // With more bases than the enemy's seen to have (after a look), time is on this
                // side, and so is wearing each other down. A trade that's a little the better,
                // and takes a bigger share of their army than of this one, will do.
                let mine = g.buildings.iter().filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).count();
                let theirs = intel.known.values().filter(|k| !g.building_kinds[k.kind].dropoff.is_empty()).count();
                let richer = looked && mine > theirs.max(1);
                let wearing = richer && p.worth_it(110) && p.theirs_lost as u64 * p.mine as u64 >= p.mine_lost as u64 * p.theirs as u64;
                (p.decisive() || (stagnant && p.worth_it(120)) || wearing) && again
            }
        };
        // At full supply there's nothing to wait for, as long as the fight isn't a plain waste,
        // or there's money enough to make the army again.
        let full = maxed && (tried.is_none_or(|t| t.1.is_none_or(|p| p.worth_it(100))) || g.player(me).matter() >= 3000);
        if !(go || full) {
            return false;
        }
        self.hold_back = false;
        self.towers_wanted = false;
        self.committed = full && !go;
        self.target = tried.map(|t| t.0);
        self.retry = None;
        self.went_at = tick;
        self.mode = Mode::Attack;
        self.army = fighters.iter().copied().filter(|id| !self.stuck.contains(id)).collect();
        self.next_think = tick + 3 * sec;
        true
    }

    /// Out attacking, the army at `at`: carry on with the fight it's in, or with the way there?
    /// Asked about every two seconds in touch with the enemy and every five on the way; the
    /// answer to the last asking is acted on here.
    fn attack5(&mut self, g: &Game, intel: &Intel, army: &[u32], at: Pos, looked: bool) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        // (What there'll have to be more of, for the next try: all this side has.)
        let whole = self.field.whole;
        if self.ready(&[Q::CarryOn, Q::CarryOnRun], tick)
            && let Some(ran) = self.carry_asked.take()
        {
            // In touch with the enemy: is this fight worth carrying on?
            let p = self.answer(Q::CarryOn).unwrap_or_default();
            let run = self.answer(Q::CarryOnRun).filter(|_| ran);
            self.last_tried = Some(p);
            // (An army sent at full supply takes more turning back.)
            if !p.worth_it(if self.committed { 50 } else { 80 }) && !Tactics::stay(&p, run) {
                self.mode = Mode::Retreat(tick + 25 * sec);
                self.next_think = tick + 8 * sec;
                self.call_off(g, intel, whole);
                return;
            }
        }
        if self.ready(&[Q::OnTheWay], tick)
            && let Some(to) = self.way_asked.take()
            && let Some(p) = self.answer(Q::OnTheWay)
        {
            // On the way: is it still worth going?
            self.last_tried = Some(p);
            if p.wins() || p.worth_it(100) || self.committed {
                self.target = Some(to);
            } else {
                self.mode = Mode::Gather;
                self.call_off(g, intel, whole);
                return;
            }
        }
        if tick < self.next_think {
            return;
        }
        let theirs = self.enemy_near(g, intel, at, 14 * T);
        if !theirs.is_empty() {
            self.next_think = tick + 2 * sec;
            let mine = self.side_of(g, intel, army, at, 14 * T);
            let ran = !theirs.units.is_empty();
            let sides = (mine, theirs);
            self.ask(Q::CarryOn, g, &sides, 20, false);
            if ran {
                self.ask(Q::CarryOnRun, g, &sides, 12, true);
            }
            self.carry_asked = Some(ran);
        } else {
            self.next_think = tick + 5 * sec;
            match self.attack_plan(g, intel, army, at, looked, true) {
                Some(AttackPlan { centre, first: Some(sides), .. }) => {
                    self.ask(Q::OnTheWay, g, &sides, 30, false);
                    self.way_asked = Some(centre);
                }
                Some(plan) => self.target = Some(plan.centre),
                None => self.target = None,
            }
        }
    }
}
