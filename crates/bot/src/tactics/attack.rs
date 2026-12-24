//! Bot v5's attacks (from level 5): when the army sets out (`set_out`), whether it carries on
//! (`attack5`), and how it's sent (`press_on`).
//!
//! An attack isn't turned round for nothing: one bad answer on the way is a doubt and no more
//! (`DOUBTS`), a fight that's near even is left at the second bad answer, and one that's won
//! or costs next to nothing isn't left at all (`cheap`).
//!
//! It goes for the enemy's nearest base, against its whole army. Striking at one that only a
//! part of that army could get to in time was tried as well, and taken out again: bot v5 did as
//! well without (50% of 112 matches against itself, a point either way: 2026-12-23).

use super::*;

/// How many it takes to attack an enemy that makes more, or the worth of so many if they're
/// dear. (Of nineteen attacks by one to five fighters seventeen were turned back, broken off or
/// called home, 2026-12-22.)
const FEWEST: usize = 6;
const FEWEST_WORTH: u64 = 900;
/// An army that's strung out closes up for so long at most, and then not again for so long, in
/// seconds. Whoever's farther behind than so many tiles isn't waited for.
const CLOSES_UP: u64 = 10;
const NO_CLOSING: u64 = 20;
const FAR_BEHIND: i64 = 25;
/// How many doubts about an attack on its way turn it back: a bad answer is one, a very bad
/// one two, and a good one takes them all away.
const DOUBTS: u8 = 4;
/// Of the army that's on its way, those this near its middle are together, in tiles: they'd all
/// be there for a fight. (With only those fourteen tiles off counted, as bot v4 has it, sixteen
/// of 36 fights broken off had been tried with less than a third of what this side had:
/// twenty-four of them left one that a single one of theirs was losing. 2026-12-22.)
const TOGETHER: i64 = 28;
/// How long an army in doubt waits for the rest of this side's to come up, in seconds.
const RESTS: u64 = 25;

impl Tactics {
    /// Whether to go and attack, on how the attack tried came out (`tried`: the base, and the
    /// fight there if there was one to try); and if so, it's off.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_out(&mut self, g: &Game, intel: &Intel, fighters: &[u32], looked: bool, maxed: bool, all_power: i64, tried: Option<(Pos, Option<Prediction>)>) -> bool {
        let tick = g.world.tick;
        let me = self.me;
        let sec = TICKS_PER_SECOND as u64;
        // With nothing known of the enemy's army: wait for a big army, or a look that finds the
        // enemy's small.
        let enough = (self.bar / 2).max(intel.enemy_power * 14 / 10);
        let big = if looked { all_power >= enough } else { all_power >= self.bar };
        let (_, estimate) = self.enemy_worth(g, intel, looked);
        // (Called off once, it waits till there's more of an army than there was, or there's a
        // good deal less of the enemy's: known to be, or killed since. Or a minute and a half
        // has gone by: a side that can't grow any more would otherwise wait for ever.)
        let again = self.retry.is_none_or(|(power, then)| self.field.whole >= power || (estimate as u64) * 10 <= then as u64 * 7)
            || intel.killed_worth.saturating_sub(self.field.killed_then) * 5 > estimate as u64
            || tick > self.retry_at + 90 * sec;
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
                let stagnant = self.stagnant(tick);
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
        // (With the enemy's army on its way here, it's met here.)
        let go = go && !self.coming_near(g, intel);
        // At full supply there's nothing to wait for, as long as the fight isn't a plain waste,
        // counting what would be made again at once as not lost; or there's money enough to
        // make the army again.
        let army = self.who_goes(g, fighters);
        let again = self.made_again(g);
        let full = maxed && (tried.is_none_or(|t| t.1.is_none_or(|p| Tactics::less(g, &army, p, again).worth_it(100))) || g.player(me).matter() >= 3000);
        if !(go || full) || army.is_empty() || (self.enemy_trains && !self.enough(g, &army)) {
            return false;
        }
        self.committed = full && !go;
        self.goes(g, intel, army, tried.map(|t| t.0), looked);
        true
    }

    /// Whether no fighter's been made this last minute: there's no bigger army to wait for.
    fn stagnant(&self, tick: u64) -> bool {
        tick > self.last_made + 60 * TICKS_PER_SECOND as u64
    }

    /// Whether there are enough of them to attack with. With no more coming, whoever's left is
    /// enough. (Five marines with nothing to make a sixth stood across the map from an enemy
    /// that had nothing left but its first building until the match ran out, 2026-12-23.)
    pub(super) fn enough(&self, g: &Game, army: &[u32]) -> bool {
        self.stagnant(g.world.tick) || army.len() >= FEWEST || army.iter().filter_map(|&id| g.world.unit(id)).map(|u| worth(g, u.kind) as u64).sum::<u64>() >= FEWEST_WORTH
    }

    /// The army sets out.
    pub(super) fn goes(&mut self, g: &Game, intel: &Intel, army: Vec<u32>, target: Option<Pos>, looked: bool) {
        self.ends.out += 1;
        self.hold_back = false;
        self.towers_wanted = false;
        self.target = target;
        self.retry = None;
        self.went_at = g.world.tick;
        self.mode = Mode::Attack;
        self.next_think = g.world.tick + 3 * TICKS_PER_SECOND as u64;
        self.field.doubts = 0;
        self.field.wavers = false;
        self.field.reckoned_then = self.enemy_worth(g, intel, looked).1;
        self.field.post.out.extend(army.iter().copied());
        self.army = army.into_iter().collect();
    }

    /// The worth of the army that would be made again within three quarters of a minute if this
    /// one were lost. The build layer says what that would be; a side with none goes by the
    /// money it has and the places it has to spend it in.
    fn made_again(&self, g: &Game) -> u64 {
        if self.advises {
            return self.remake.iter().map(|&k| worth(g, k) as u64).sum();
        }
        let me = self.me;
        let have = |b: usize| g.buildings.iter().any(|x| x.owner == me && x.complete && g.building_kinds[x.kind].counts_as.contains(&b));
        let most = |b: usize| {
            let kinds = g.building_kinds[b].trains.iter().filter(|&&k| self.kinds[k].fighter && g.units[k].requires.iter().all(|&r| have(r)));
            kinds.map(|&k| worth(g, k) as u64 * (45 * TICKS_PER_SECOND as u64 / (g.units[k].build_ticks as u64).max(1)).max(1)).max().unwrap_or(0)
        };
        let places: u64 = g.buildings.iter().filter(|b| b.owner == me && b.complete).map(|b| most(b.kind) * g.building_kinds[b.kind].slots as u64).sum();
        places.min(g.player(me).matter() + g.player(me).energy())
    }

    /// The base the army's on its way to attack, or at: raids go somewhere else.
    pub(crate) fn headed_for(&self) -> Option<Pos> {
        self.target.filter(|_| self.mode == Mode::Attack)
    }

    /// What an attack would be tried with, as `attack_plan` has it for bot v4. It differs in
    /// what it takes for granted once the army's on its way: what the enemy may have besides what's
    /// known isn't taken to have grown since it set out. (The reckoning goes by what this side
    /// has made: an army was called back because its own side had trained more behind it.)
    pub(super) fn plan5(&self, g: &Game, intel: &Intel, ids: &[u32], from: Pos, looked: bool, on_the_way: bool) -> Option<AttackPlan> {
        let keep = self.target.filter(|_| on_the_way);
        let mut bases = self.enemy_bases(g, intel);
        // (A campaign's nest is where the map starts it, seen yet or not.)
        let (hx, hy) = intel.tile_of(intel.enemy_home);
        if bases.is_empty() && !self.enemy_trains && !g.explored(self.me, hx, hy) {
            bases.push((intel.enemy_home, Vec::new()));
        }
        let (centre, towers) = match keep.and_then(|k| bases.iter().find(|(c, _)| c.dist(k) < 6 * T)) {
            Some(b) => b.clone(),
            None => bases.into_iter().min_by_key(|(c, _)| (c.dist(from), intel.frame.key(*c)))?,
        };
        let able: Vec<u32> = ids.iter().copied().filter(|id| !self.stuck.contains(id)).collect();
        let mine: Vec<(usize, i64)> = self.side_of(g, intel, &able, from, i64::MAX).units.iter().map(|u| (u.kind, u.hp)).collect();
        // Gathered up, fourteen tiles short of the base.
        let d = centre.dist(from).max(1);
        let stand = if d > 14 * T { Pos::new(centre.x + ((from.x - centre.x) as i64 * 14 * T / d) as i32, centre.y + ((from.y - centre.y) as i64 * 14 * T / d) as i32) } else { from };
        let here = Side { units: Tactics::placed(&mine, stand, self.facing(centre), Tactics::ties(intel)), buildings: Vec::new() };
        let nothing = AttackPlan { centre, first: None, with_workers: None };
        if here.units.is_empty() {
            return Some(nothing);
        }
        let (known, mut estimate) = self.enemy_worth(g, intel, looked);
        if on_the_way {
            estimate = estimate.min(self.field.reckoned_then).max(known);
        }
        // The enemy's workers count too, when its army alone wouldn't hold: they'd be called
        // out to fight. And with no army known at all, after a look, it's the workers there
        // are to beat.
        let workers: Vec<(usize, i64)> = intel.enemy_workers().filter(|&k| !g.combat_kinds[k].attacks.is_empty()).take(24).map(|k| (k, g.max_hp(k))).collect();
        let mut units = match self.enemy_force_worth(g, intel, known, estimate) {
            Some(units) => units,
            None if looked && (!workers.is_empty() || !towers.is_empty()) => Vec::new(),
            None => return Some(nothing),
        };
        let against = |units: &[(usize, i64)]| Side { units: Tactics::placed(units, centre, self.facing(from), Tactics::ties(intel)), buildings: towers.clone() };
        let mut plan = nothing;
        if !units.is_empty() || !towers.is_empty() {
            plan.first = Some(Tactics::scaled(here.clone(), against(&units)));
        }
        // (Only while it has next to no army: later they'd sooner run.)
        if !workers.is_empty() && !on_the_way && estimate < 300 {
            units.extend(workers);
            plan.with_workers = Some(Tactics::scaled(here, against(&units)));
        }
        Some(plan)
    }

    /// A fight's outcome with so much of what this side loses counted as not lost. (What was
    /// tried may have been a smaller fight than the real one, the same on both sides: `scaled`.)
    fn less(g: &Game, army: &[u32], p: Prediction, not_lost: u64) -> Prediction {
        let all: u64 = army.iter().filter_map(|&id| g.world.unit(id)).map(|u| worth(g, u.kind) as u64).sum();
        let not_lost = not_lost.min(all) * p.mine as u64 / all.max(1);
        Prediction { mine_lost: p.mine_lost.saturating_sub(not_lost as u32), ..p }
    }

    /// Whether a fight costs next to nothing, or is as good as won: that one isn't left for the
    /// odds in it. (Bot v4 broke off from one last worker's worth of enemy with an army of 5,800
    /// behind it: it was to lose 30 and kill 1.)
    pub(super) fn cheap(p: &Prediction) -> bool {
        p.mine_lost as u64 * 10 <= p.mine as u64 || (p.theirs_lost as u64 * 10 >= p.theirs as u64 * 8 && p.mine_lost as u64 * 3 <= p.mine as u64)
    }

    /// Out attacking, the army at `at`: carry on with the fight it's in, or with the way there?
    /// Asked about every two seconds in touch with the enemy and every five on the way (two,
    /// once there's a doubt); the answer to the last asking is acted on here.
    pub(super) fn attack5(&mut self, g: &Game, intel: &Intel, army: &[u32], at: Pos, looked: bool) {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        let not_lost = if self.committed { self.made_again(g) } else { 0 };
        // (Waiting for the rest, it's where those in front are: the middle of them all is on the
        // way there.)
        let at = self.field.rest.map_or(at, |r| r.0);
        if let Some(ran) = self.carry_asked.take() {
            // In touch with the enemy: is this fight worth carrying on?
            let p = self.answer(Q::CarryOn).unwrap_or_default();
            let run = self.answer(Q::CarryOnRun).filter(|_| ran);
            self.last_tried = Some(p);
            // (An army sent at full supply takes more turning back. And a fight that's near even
            // is left at the second bad answer, two seconds on.)
            let (q, least) = (Tactics::less(g, army, p, not_lost), if self.committed { 50 } else { 80 });
            let bad = !q.worth_it(least) && !Tactics::cheap(&p) && !Tactics::stay(&p, run);
            self.field.wavers = bad && !self.field.wavers && q.worth_it(least * 6 / 10);
            if bad && !self.field.wavers {
                self.ends.broken += 1;
                self.mode = Mode::Retreat(tick + 25 * sec);
                self.next_think = tick + 8 * sec;
                self.turns_back(g, intel, at, 20);
                return;
            }
        }
        if let Some(to) = self.way_asked.take()
            && let Some(p) = self.answer(Q::OnTheWay)
        {
            // On the way: is it still worth going? One bad answer near even odds is a throw of
            // the dice, so it takes a few together.
            self.last_tried = Some(p);
            let q = Tactics::less(g, army, p, not_lost);
            let good = p.wins() || q.worth_it(100) || self.committed;
            if std::mem::take(&mut self.field.with_all) && good {
                // (It was tried with everybody there is: they're sent after it, and it waits
                // for them where it is.)
                self.army.extend(self.fighters(g).into_iter().filter(|id| !self.stuck.contains(id)));
                self.field.lots.clear();
                self.field.post.out.extend(self.army.iter().copied());
                self.field.rest = Some((at, tick + RESTS * sec));
            }
            self.field.doubts = if good { 0 } else { self.field.doubts + if q.worth_it(60) { 1 } else { 2 } };
            if self.field.doubts < DOUBTS {
                self.target = Some(to);
            } else {
                self.ends.turned += 1;
                self.mode = Mode::Gather;
                self.turns_back(g, intel, at, 8);
                return;
            }
        }
        if tick < self.next_think {
            return;
        }
        let theirs = self.enemy_near(g, intel, at, 14 * T);
        if !theirs.is_empty() {
            self.next_think = tick + 2 * sec;
            // (With those who are all but there: they're in it before it's over.)
            let all: Vec<u32> = army.iter().copied().chain(self.field.lots.iter().flat_map(|l| l.ids.iter().copied())).collect();
            let mine = self.side_of(g, intel, &all, at, TOGETHER * T);
            let ran = !theirs.units.is_empty();
            let sides = (mine, theirs);
            self.ask(Q::CarryOn, g, &sides, 20, false);
            if ran {
                self.ask(Q::CarryOnRun, g, &sides, 12, true);
            }
            self.carry_asked = Some(ran);
            return;
        }
        if self.field.rest.is_some() {
            return;
        }
        self.next_think = tick + if self.field.doubts > 0 { 2 } else { 5 } * sec;
        // In doubt, and with a good part of this side's fighters still behind: what if it waited
        // for them? (Half of the attacks turned back had been tried with less than half of what
        // this side had.)
        let near = |ids: &[u32]| -> Vec<u32> { ids.iter().copied().filter(|&id| g.world.unit(id).is_some_and(|u| u.pos.dist(at) < TOGETHER * T)).collect() };
        let (all, here) = (self.fighters(g), near(army));
        self.field.with_all = self.field.doubts > 0 && power(g, intel, &all) * 3 > power(g, intel, &here) * 4;
        match self.plan5(g, intel, if self.field.with_all { &all } else { &here }, at, looked, true) {
            Some(AttackPlan { centre, first: Some(sides), .. }) => {
                self.ask(Q::OnTheWay, g, &sides, 30, false);
                self.way_asked = Some(centre);
            }
            Some(plan) => self.target = Some(plan.centre),
            None => self.target = None,
        }
    }

    /// An attack that's called off, with the army at `at`: its post is a little behind there.
    fn turns_back(&mut self, g: &Game, intel: &Intel, at: Pos, tiles: usize) {
        let tick = g.world.tick;
        self.step_back(tick, at, tiles);
        self.field.killed_then = intel.killed_worth;
        // (What there'll have to be more of is all this side has.)
        self.call_off(g, intel, self.field.whole);
    }

    /// Orders for an army that's attacking, from where it is (`at`), and for the reserve: those
    /// who are out at the post, and those waiting at the front door. Says where the army is,
    /// for those with no attack to follow it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn press_on(&mut self, g: &mut Game, intel: &mut Intel, army: &[u32], reserve: &[u32], waiting: &[u32], at: Pos, threat_at: Option<Pos>, rally: Pos) -> Pos {
        // Finishing the enemy off, every party goes its own way.
        if let Some(to) = self.finish_off(g) {
            self.objective = to;
            let mut parts = std::mem::take(&mut self.field.finish.parts);
            let bodies: Vec<(Pos, Pos)> = parts.iter().map(|p| (self.anchor(g, &p.ids.iter().copied().collect::<Vec<_>>()).unwrap_or(p.to), p.to)).collect();
            for (id, i) in self.lead_lots(g, intel, &bodies) {
                parts[i].ids.insert(id);
                self.army.insert(id);
            }
            let biggest = parts.iter().zip(&bodies).max_by_key(|(p, _)| p.ids.len()).map(|(_, b)| b.0);
            self.field.finish.parts = parts;
            self.keep_back(g, intel, army, reserve, waiting, threat_at, rally);
            return biggest.unwrap_or(at);
        }
        let target = match self.target {
            Some(t) => t,
            None => intel.attack_target(g, at),
        };
        // (An army that's waiting for the rest has sent for them itself.)
        if self.field.rest.is_none() {
            self.leave_behind(g, at, target, TOGETHER);
        }
        let army = &self.army.iter().copied().collect::<Vec<_>>()[..];
        let closing = self.closes_up(g, intel, army, at, target);
        let middle = at;
        let at = self.field.rest.map_or(at, |r| r.0);
        self.objective = if closing { at } else { target };
        crate::trace::say(|| {
            let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
            format!("player {} attacks: target {:?}, from {:?}, closing up {closing}", self.me, intel.frame.as_read(target, w, h), intel.frame.as_read(at, w, h))
        });
        self.attack_notes = format!(
            "army {} reserve {}+{} target {:?} anchor {:?} closing {closing} doubts {} threat {:?} committed {}",
            army.len(),
            reserve.len(),
            waiting.len(),
            target.tile(),
            at.tile(),
            self.field.doubts,
            threat_at.map(|t| t.tile()),
            self.committed
        );
        if closing {
            // Those in front hold still where they are, and those behind come up.
            let (ahead, behind): (Vec<u32>, Vec<u32>) = army.iter().copied().partition(|&id| g.world.unit(id).is_some_and(|u| u.pos.dist(target) <= at.dist(target)));
            let halt: Vec<u32> = ahead.iter().copied().filter(|&id| g.fighter(id).is_some_and(|f| f.target.is_none() && matches!(f.order, Order::AttackMove(_) | Order::Move(_)))).collect();
            if !halt.is_empty() {
                g.order_stop_units(&halt);
            }
            self.field.apart.extend(ahead.iter().filter_map(|&id| Some((id, g.world.unit(id)?.pos))));
            self.send(g, &behind, at, 2 * T);
        } else {
            self.send(g, army, target, 2 * T);
        }
        let come = self.lead_lots(g, intel, &[(at, self.objective)]);
        self.army.extend(come.into_iter().map(|c| c.0));
        self.keep_back(g, intel, army, reserve, waiting, threat_at, rally);
        middle
    }

    /// Orders for those an attacking army has left behind: they defend, or they wait, at the
    /// post and at the front door, until there are enough of them to go after it.
    #[allow(clippy::too_many_arguments)]
    fn keep_back(&mut self, g: &mut Game, intel: &Intel, army: &[u32], reserve: &[u32], waiting: &[u32], threat_at: Option<Pos>, rally: Pos) {
        if let Some(t) = threat_at {
            let all: Vec<u32> = reserve.iter().chain(waiting).copied().collect();
            self.send(g, &all, t, 2 * T);
            self.field.apart.extend(all.into_iter().map(|id| (id, t)));
        } else {
            self.wait_apart(g, intel, reserve, rally);
            self.wait_apart(g, intel, waiting, self.on_path(self.front_door(g)));
            if let Some(at) = self.anchor(g, reserve) {
                let lot = self.a_lot(g, intel, reserve, at, power(g, intel, army));
                if !lot.is_empty() {
                    self.field.lots.push(super::lots::Lot::of(lot.into_iter()));
                }
            }
        }
    }

    /// Whether the attacking army is closing up this second. It starts when it's strung out with
    /// nobody in sight, and stops once it's a good deal closer than that, or somebody shows up,
    /// or its ten seconds are over; then it goes on for twenty at least. (It used to be asked
    /// afresh every second: an army strung out about as far as it may be stopped, went and
    /// stopped again all the way over.)
    fn closes_up(&mut self, g: &Game, intel: &Intel, army: &[u32], at: Pos, target: Pos) -> bool {
        let tick = g.world.tick;
        let sec = TICKS_PER_SECOND as u64;
        let behind = |p: Pos| p.dist(at) > FAR_BEHIND * T && p.dist(target) > at.dist(target);
        let mut spread: Vec<i64> = army
            .iter()
            .filter(|id| !self.stuck.contains(id))
            .filter_map(|&id| g.world.unit(id))
            .filter(|u| self.kinds[u.kind].mobile && !behind(u.pos))
            .map(|u| u.pos.dist(at))
            .collect();
        spread.sort();
        let wide = spread.get(spread.len() * 4 / 5).copied().unwrap_or(0);
        let limit = 6 * T + (army.len() as i64).min(80) * T / 8;
        let calm = |at: Pos| !intel.seen.iter().any(|s| s.pos.dist(at) < 12 * T) && at.dist(target) >= 10 * T;
        // Waiting for the rest of this side's: till three quarters of them are here.
        if let Some((at, until)) = self.field.rest {
            let here: Vec<u32> = army.iter().copied().filter(|&id| g.world.unit(id).is_some_and(|u| u.pos.dist(at) < limit.max(12 * T))).collect();
            if calm(at) && tick < until && power(g, intel, &here) * 4 < power(g, intel, army) * 3 {
                return true;
            }
            self.field.rest = None;
            self.no_closing_until = tick + NO_CLOSING * sec;
        }
        let calm = calm(at);
        match self.field.closing {
            Some(since) if !calm || wide * 3 <= limit * 2 || tick >= since + CLOSES_UP * sec => {
                self.field.closing = None;
                self.no_closing_until = tick + NO_CLOSING * sec;
            }
            None if calm && wide > limit && tick >= self.no_closing_until => self.field.closing = Some(tick),
            _ => {}
        }
        self.field.closing.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::super::trial::*;
    use super::*;

    const SEC: u64 = TICKS_PER_SECOND as u64;

    fn said(p: Prediction) -> Answer {
        crate::fight::ask_for("", 0, move || p)
    }

    const WON: Prediction = Prediction { mine: 1000, mine_lost: 100, theirs: 500, theirs_lost: 500 };
    const BAD: Prediction = Prediction { mine: 1000, mine_lost: 900, theirs: 1000, theirs_lost: 700 };
    const AWFUL: Prediction = Prediction { mine: 1000, mine_lost: 1000, theirs: 1000, theirs_lost: 100 };

    /// An army of so many on the way to attack, half way over, with nobody in sight.
    fn attacking(g: &mut Game, bot: &mut crate::Bot, n: i32) -> (Vec<u32>, Pos) {
        let marine = kind(g, "marine");
        let at = off(bot.intel.home, bot.intel.enemy_home, 45, 0);
        let ids: Vec<u32> = (0..n).map(|i| g.spawn_unit(bot.player, marine, Pos::new(at.x + (i % 5) * TILE, at.y + (i / 5) * TILE))).collect();
        let t = bot.tactics.as_mut().unwrap();
        t.mode = Mode::Attack;
        t.army = ids.iter().copied().collect();
        t.target = Some(bot.intel.enemy_home);
        t.next_think = u64::MAX;
        (ids, at)
    }

    /// One bad answer on the way to an attack doesn't call it off; a few together do, and a
    /// good one between them makes up for those before it. It steps back a little, not home.
    #[test]
    fn an_attack_isnt_turned_round_by_one_bad_answer() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (ids, at) = attacking(&mut g, &mut bots[0], 10);
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        let to = intel.enemy_home;
        let hear = |t: &mut Tactics, p: Prediction| {
            t.way_asked = Some(to);
            t.asked.insert(Q::OnTheWay, said(p));
            t.attack5(&g, intel, &ids, at, false);
            t.mode == Mode::Attack
        };
        for p in [AWFUL, WON, BAD, BAD, BAD, WON, AWFUL] {
            assert!(hear(t, p), "still on its way");
        }
        assert!(!hear(t, AWFUL), "two very bad ones in a row turn it back");
        assert_eq!((t.ends.turned, t.mode), (1, Mode::Gather));
        let (here, post) = (t.along(at), t.field.post.at);
        assert!(post + 8 == here && post > t.front_door(&g), "to {post}, from {here}");
    }

    /// A fight that costs next to nothing isn't left, though the enemy's to lose even less; one
    /// that's being lost is.
    #[test]
    fn a_fight_thats_won_isnt_left() {
        let last_one = Prediction { mine: 5800, mine_lost: 30, theirs: 50, theirs_lost: 1 };
        for (p, stays) in [(last_one, true), (WON, true), (AWFUL, false)] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let (ids, at) = attacking(&mut g, &mut bots[0], 10);
            each_looks(&mut g, &mut bots);
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
            t.carry_asked = Some(false);
            t.asked.insert(Q::CarryOn, said(p));
            t.attack5(&g, intel, &ids, at, false);
            assert_eq!(t.mode == Mode::Attack, stays, "{p:?}");
        }
    }

    /// An army that's strung out closes up for ten seconds at most and then goes on for twenty,
    /// whether it has closed up or not; and nobody boxed in or far behind is waited for.
    #[test]
    fn closing_up_comes_to_an_end() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let marine = kind(&g, "marine");
        let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
        let at = off(home, enemy, 45, 0);
        // Half of them where the army is, and half fourteen tiles behind.
        let ids: Vec<u32> = (0..20).map(|i| off(at, home, if i % 2 == 0 { 0 } else { 14 }, i / 2 - 5)).map(|p| g.spawn_unit(1, marine, p)).collect();
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        t.mode = Mode::Attack;
        let mut closing = Vec::new();
        for s in 0..60 {
            g.world.tick = 1000 * SEC + s * SEC;
            closing.push(t.closes_up(&g, intel, &ids, at, enemy));
        }
        assert!(closing[..10].iter().all(|c| *c) && !closing[10..30].iter().any(|c| *c) && closing[30], "{closing:?}");
        // The ones behind are boxed in: there's nobody to wait for.
        (t.field.closing, t.no_closing_until) = (None, 0);
        t.stuck = ids.iter().copied().skip(1).step_by(2).collect();
        assert!(!t.closes_up(&g, intel, &ids, at, enemy));
        // Nor if they're thirty tiles behind.
        t.stuck.clear();
        for &id in ids.iter().skip(1).step_by(2) {
            g.world.unit_mut(id).unwrap().pos = off(at, home, 30, 0);
        }
        assert!(!t.closes_up(&g, intel, &ids, at, enemy));
    }

    /// At the supply limit with a bank an army goes for a trade that it wouldn't take before:
    /// what it would have again at once isn't lost. A person's side goes by its own money and
    /// places, with no build layer to say so.
    #[test]
    fn at_the_supply_limit_with_a_bank_it_attacks() {
        for advises in [true, false] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let (ids, _) = attacking(&mut g, &mut bots[0], 40);
            let marine = kind(&g, "marine");
            let rax = g.world.map.width() as i32 / 4;
            let makes = (0..g.building_kinds.len()).find(|&b| g.building_kinds[b].trains.contains(&marine)).unwrap();
            for i in 0..8 {
                g.add_building(makes, 1, rax + 4 * i, 30, true);
            }
            each_looks(&mut g, &mut bots);
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
            t.advises = advises;
            if advises {
                t.remake = vec![marine; 40];
            }
            t.field.post.out = ids.iter().copied().collect();
            let all = power(&g, intel, &ids);
            let to = intel.enemy_home;
            let mut goes = |t: &mut Tactics, bank: u64, maxed: bool| {
                (t.mode, t.committed) = (Mode::Gather, false);
                g.players[0].matter_milli = bank * 1000;
                g.players[0].energy_milli = bank * 1000;
                t.set_out(&g, intel, &ids, false, maxed, all, Some((to, Some(BAD))))
            };
            assert!(!goes(t, 2500, false), "short of the limit it waits");
            assert!(goes(t, 2500, true) && t.committed, "at the limit it goes (told by the build layer: {advises})");
            t.remake.clear();
            assert!(!goes(t, 100, true), "with nothing to make it again from, it doesn't");
        }
    }

    /// A person's side reckons what it would have again by all the places in a building, and
    /// with what an upgraded one still stands for.
    #[test]
    fn a_building_with_three_places_makes_three_at_once() {
        let (mut g, mut bots, _) = begun("two-fronts", [1, 1]);
        g.players[0].matter_milli = 100_000_000;
        let pool = g.building_kind_index(1, "spawning_pool").unwrap();
        let (x, y) = off(bots[0].intel.home, bots[0].intel.enemy_home, 8, 0).tile();
        g.add_building(pool, 1, x, y, true);
        let t = bots[0].tactics.as_mut().unwrap();
        t.advises = false;
        let one = t.made_again(&g);
        let hall = g.buildings.iter().find(|b| b.owner == 1 && g.building_kinds[b.kind].slots == 3).unwrap().kind;
        let zergling = kind(&g, "zergling");
        let each = worth(&g, zergling) as u64 * (45 * TICKS_PER_SECOND as u64 / g.units[zergling].build_ticks as u64);
        assert!(one >= 3 * each, "{one} of {each} each, from a {}", g.building_kinds[hall].id);
    }

    /// An army that knows of a few of the enemy's, and hasn't seen its base lately, isn't kept at
    /// home by all the others there might be: it reckons with a quarter of what it's made itself
    /// and not half, as bot v4 does. A person's side too.
    #[test]
    fn a_strong_army_isnt_kept_home_by_what_might_be() {
        for advises in [true, false] {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            let marine = kind(&g, "marine");
            let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
            let (ids, at) = attacking(&mut g, &mut bots[0], 28);
            for i in 0..6 {
                g.spawn_unit(2, marine, off(enemy, home, 6, i - 3));
            }
            let scv = kind(&g, "scv");
            g.spawn_unit(1, scv, off(enemy, home, 9, 0));
            each_looks(&mut g, &mut bots);
            let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap().kind;
            let (x, y) = enemy.tile();
            bots[0].intel.known.insert(9000, crate::intel::Known { kind: hall, x, y, ready_at: 0 });
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
            (t.mode, t.advises) = (Mode::Gather, advises);
            t.field.post.out = ids.iter().copied().collect();
            // (Six known of, and forty-two made: with half of the other thirty-six there'd be 24.)
            let w = worth(&g, marine);
            t.made_worth = 42 * w as u64;
            assert_eq!(t.enemy_worth(&g, intel, false), (6 * w, 15 * w));
            let AttackPlan { centre, first: Some(sides), .. } = t.plan5(&g, intel, &ids, at, false, false).unwrap() else { panic!("there's a fight to try") };
            let p = crate::fight::predict(&g, 1, &sides.0, &sides.1, 30, true);
            let all = power(&g, intel, &ids);
            assert!(t.set_out(&g, intel, &ids, false, false, all, Some((centre, Some(p)))), "it goes: {p:?}");
            t.level = 4;
            assert_eq!(t.enemy_worth(&g, intel, false), (6 * w, 24 * w), "bot v4");
        }
    }

    /// A fight near even odds is left at the second bad answer in a row, and one that's plainly
    /// lost at the first.
    #[test]
    fn a_fight_near_even_is_left_at_the_second_bad_answer() {
        let near = Prediction { mine: 1000, mine_lost: 1000, theirs: 1000, theirs_lost: 700 };
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let (ids, at) = attacking(&mut g, &mut bots[0], 10);
        each_looks(&mut g, &mut bots);
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        let mut hear = |p: Prediction| {
            t.mode = Mode::Attack;
            t.carry_asked = Some(false);
            t.asked.insert(Q::CarryOn, said(p));
            t.attack5(&g, intel, &ids, at, false);
            t.mode == Mode::Attack
        };
        assert!([near, WON, near].into_iter().all(&mut hear), "one at a time they don't count");
        assert!(!hear(near), "two in a row do");
        assert!(!hear(AWFUL));
    }

    /// An attack in doubt with much of this side's army still behind waits for them, if with
    /// them it'd go well: till most of them are there, and no longer than it takes.
    #[test]
    fn an_attack_in_doubt_waits_for_the_rest() {
        let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
        let marine = kind(&g, "marine");
        let (home, enemy) = (bots[0].intel.home, bots[0].intel.enemy_home);
        let (ids, at) = attacking(&mut g, &mut bots[0], 10);
        let rest: Vec<u32> = (0..10).map(|i| g.spawn_unit(1, marine, off(home, enemy, 8, i - 5))).collect();
        // (Some of the enemy's are in sight at its home, for there to be a fight to try.)
        let hall = g.buildings.iter().find(|b| b.owner == 2).unwrap().kind;
        let (x, y) = enemy.tile();
        for i in 0..6 {
            g.spawn_unit(2, marine, off(enemy, home, 6, i - 3));
        }
        let scv = kind(&g, "scv");
        g.spawn_unit(1, scv, off(enemy, home, 9, 0));
        each_looks(&mut g, &mut bots);
        bots[0].intel.known.insert(9000, crate::intel::Known { kind: hall, x, y, ready_at: 0 });
        let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
        t.next_think = 0;
        t.attack5(&g, intel, &ids, at, false);
        assert!(!t.field.with_all, "with no doubt about it, it's tried with those who are there");
        t.asked.insert(Q::OnTheWay, said(BAD));
        t.next_think = 0;
        t.attack5(&g, intel, &ids, at, false);
        assert!(t.field.doubts == 1 && t.field.with_all && t.way_asked.is_some(), "in doubt, with everybody");
        t.asked.insert(Q::OnTheWay, said(WON));
        t.attack5(&g, intel, &ids, at, false);
        assert!(t.field.doubts == 0 && rest.iter().all(|id| t.army.contains(id)), "they're sent after it");
        let army: Vec<u32> = t.army.iter().copied().collect();
        let since = g.world.tick;
        let mut waited = 0;
        // (The middle of them all is among those behind.)
        let middle = g.world.unit(rest[0]).unwrap().pos;
        while t.closes_up(&g, intel, &army, middle, enemy) && waited < 60 {
            waited += 1;
            g.world.tick = since + waited * SEC;
        }
        assert_eq!(waited, RESTS, "and no longer than that");
        (t.field.rest, t.no_closing_until) = (Some((at, u64::MAX)), u64::MAX);
        assert!(t.closes_up(&g, intel, &army, at, enemy));
        for &id in &rest[..6] {
            g.world.unit_mut(id).unwrap().pos = at;
        }
        assert!(!t.closes_up(&g, intel, &army, at, enemy), "most of them are there");
    }

    /// A handful don't set out to attack an enemy that makes more, however well it looks; a few
    /// that are worth an army do, and so do any against one that has no more coming, or with no
    /// more coming themselves.
    #[test]
    fn a_handful_dont_attack_by_themselves() {
        let goes = |n: usize, what: Option<usize>, trains: bool, since: u64| {
            let (mut g, mut bots, _) = begun("two-fronts", [0, 0]);
            g.world.tick = 1000 * SEC;
            let at = off(bots[0].intel.home, bots[0].intel.enemy_home, 20, 0);
            let k = what.unwrap_or_else(|| kind(&g, "marine"));
            let ids: Vec<u32> = (0..n as i32).map(|i| g.spawn_unit(1, k, Pos::new(at.x + 2 * i * TILE, at.y))).collect();
            each_looks(&mut g, &mut bots);
            let (t, intel) = (bots[0].tactics.as_mut().unwrap(), &bots[0].intel);
            t.enemy_trains = trains;
            t.last_made = g.world.tick.saturating_sub(since * SEC);
            t.field.post.out = ids.iter().copied().collect();
            t.set_out(&g, intel, &ids, false, false, power(&g, intel, &ids), Some((intel.enemy_home, Some(WON))))
        };
        assert!(!goes(FEWEST - 1, None, true, 20) && goes(FEWEST, None, true, 20));
        assert!(goes(2, None, false, 20));
        assert!(goes(2, None, true, 70), "nobody's been made for a minute: there's no more to wait for");
        let (g, ..) = begun("two-fronts", [0, 0]);
        let dear = (0..g.units.len()).filter(|&k| !g.combat_kinds[k].attacks.is_empty() && g.units[k].gather.is_empty()).max_by_key(|&k| worth(&g, k)).unwrap();
        let n = (FEWEST_WORTH as usize).div_ceil(worth(&g, dear) as usize);
        assert!(n < FEWEST && goes(n, Some(dear), true, 20), "{n} of the dearest");
    }

    /// Nobody's sent into a pocket with no way in, on either side of the map, but whoever's in
    /// one already can be sent about in it.
    #[test]
    fn nobody_is_sent_where_there_is_no_way_in() {
        for map in EVEN {
            let (mut g, bots, twin) = begun(map, [0, 0]);
            let (marine, small) = (kind(&g, "marine"), g.building_kinds.iter().position(|b| (b.w, b.h) == (2, 2)).unwrap());
            let homes = [bots[0].intel.home, bots[1].intel.home];
            let layer = g.world.kinds[marine].layer;
            // (Eight buildings round a hole of two tiles by two, on open ground out from home.)
            let t = bots[0].tactics.as_ref().unwrap();
            let open = |x: i32, y: i32| (y - 4..y + 6).all(|y| (x - 4..x + 6).all(|x| g.world.layers[layer].open(x, y)));
            let (x, y) = (20..t.paths4.0.len()).map(|i| t.on_path(i).tile()).find(|&(x, y)| open(x, y)).unwrap();
            for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (2 * dx, 2 * dy))).filter(|&d| d != (0, 0)) {
                g.add_building(small, 1, x + dx, y + dy, true);
                let far = twin(Pos::new((x + dx + 1) * TILE, (y + dy + 1) * TILE)).tile();
                g.add_building(small, 1, far.0 - 1, far.1 - 1, true);
            }
            let hole = Pos::new(x * TILE + TILE / 2, y * TILE + TILE / 2);
            let ids = [homes[0], hole].map(|p| [g.spawn_unit(1, marine, p), g.spawn_unit(2, marine, twin(p))]);
            let sent = |level: u8, i: usize, id: u32| Feet::default().of(&g, (level, homes[i]), id, if i == 0 { hole } else { twin(hole) });
            let outside = sent(5, 0, ids[0][0]);
            assert!(outside.dist(hole) > 2 * T && outside.dist(hole) < 5 * T, "{map}: just outside");
            assert_eq!(sent(5, 1, ids[0][1]), twin(outside), "{map}: and the same from the other end");
            // (The hole's corner is in one of its tiles and in three that are shut, and which of
            // the four it's written down as goes by the compass.)
            let corner = Pos::new(x * TILE, y * TILE);
            let [one, other] = [(0, corner), (1, twin(corner))].map(|(i, p)| Feet::default().of(&g, (5, homes[i]), ids[0][i], p));
            assert!(one != corner && twin(one) == other, "{map}: {one:?} and {other:?}");
            assert_eq!(sent(5, 0, ids[1][0]), hole, "{map}: it's in there");
            assert_eq!(sent(4, 0, ids[0][0]), hole, "{map}: bot v4 is as it was");
            order_to(&mut g, (5, homes[0]), &[ids[0][0]], hole, true);
            g.step();
            assert!(g.world.unit(ids[0][0]).unwrap().is_moving(), "{map}: and it goes");
        }
    }
}
