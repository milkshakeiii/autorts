//! `tools drafts`: two bots played against each other with drafted decks (design/cards.md),
//! and how each of them plays: not only who wins.
//!
//! Each pair is two decks drafted by chance, on two of the socket setups, on one of the maps.
//! It's played twice, the bots exchanging decks and starts, so neither a stronger deck nor a
//! better start tells for either. A bot's score is the share of matches it won; the error
//! beside it is worked out over the pairs.
//!
//! What a side's fighters are doing is looked at once a second, by what they're worth, from
//! when it has six of them:
//!
//! - **fighting**: with a target, striking, casting, or hurt in the last three seconds;
//! - **out**: not fighting, and more than sixteen tiles from every building of its own;
//! - **moving** and **standing**: not fighting, and at home.
//!
//! A fighter **sits** when it's within three tiles of where it was twenty seconds ago and has
//! fought nothing since, at home or out: what an army left standing looks like.
//!
//! The army is **kept home** while it's at least six fighters and three quarters of it is at
//! home with nothing to fight.
//!
//! The place the army's told to wait at **moves** when it's more than eight tiles from where it
//! last was or last moved to. A match is **settled** from when the winner's army is worth four
//! times the loser's and stays so.
//!
//! What a side sees (`Eyes`): when it first sees each base the enemy takes after its first, and
//! how long before an attack on its home it had a third of those attackers in sight, out of
//! their own bases. Those are worked out over all the matches together, since a match may have
//! had none.
//!
//! Runs on one machine at a time take turns for its threads, match by match (`Turn`), so
//! several can be started at once without overloading it.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::fs::File;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use autorts_bot::intel::Intel;
use autorts_bot::matches::{MapChoice, Setup, step};
use autorts_bot::planner::worth;
use autorts_bot::tactics::{Ends, Mode, Tactics};
use autorts_sim::cards::{self, Deck, Pick, Rarity};
use autorts_sim::combat::{AbilityRules, CastTarget, Order, Target};
use autorts_sim::combat_events::CombatEvent;
use autorts_sim::data::{Ability, Cost, Faction};
use autorts_sim::game::{Game, MAPS};
use autorts_sim::terrain::{Pos, TILE};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::armylab::{BOOSTS, boost};

const SEC: u64 = TICKS_PER_SECOND as u64;
/// How far from its own buildings a side is at home, in tiles.
const HOME: i64 = 16;
/// Workers killed in a match's last minute are the winner tidying up, and aren't counted.
const TIDYING: u64 = 60;
/// From when what stands is counted, card by card, in seconds: by then a side could have any of them.
const STANDS_FROM: u64 = 480;

/// One of the machine's places to play a match in, held till it's dropped. (Locks on files:
/// one that's stopped half way gives its places back.)
pub(crate) struct Turn(#[allow(dead_code)] File);

impl Turn {
    pub(crate) fn take(places: usize) -> Turn {
        let dir = std::env::temp_dir().join("autorts-turns");
        std::fs::create_dir_all(&dir).expect("a folder for the locks");
        loop {
            for i in 0..places {
                if let Ok(f) = File::create(dir.join(format!("{i}.lock")))
                    && f.try_lock().is_ok()
                {
                    return Turn(f);
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// How one side used one kind of ability.
#[derive(Clone, Copy, Debug, Default)]
struct Used {
    casts: u32,
    /// Of them, those at a worker or with no enemy fighter within eight tiles.
    wasted: u32,
    /// Enemy fighters caught, for one that takes in all round its target.
    caught: u32,
    /// Seconds a unit could have cast it, with an enemy fighter it's good against no more
    /// than two tiles out of its range (within eight tiles, for one that goes on a friend).
    ready: u32,
}

/// An ability's kind, by its rules' name.
fn kind_of(rules: &AbilityRules) -> String {
    let what = format!("{rules:?}");
    what.split([' ', '(', '{']).next().unwrap_or("").to_string()
}

/// How one side played. Sums while it's being played, and what they come to after.
#[derive(Clone, Debug, Default)]
struct Side {
    /// Worth of its fighters times seconds: fighting, out, moving at home, standing at home.
    doing: [f64; 4],
    /// Of the worth of its fighters at least twenty seconds old, times seconds: all, sitting at
    /// home, and sitting out on the map.
    sits: [f64; 3],
    /// The longest it had six fighters and none of them fighting, and how long it's been now.
    quiet: u64,
    quiet_now: u64,
    first_fight: Option<u64>,
    /// Seconds it had six fighters, and of those how many the army was kept home; the longest
    /// that lasted, and how long it has now.
    armed: u64,
    kept: u64,
    kept_longest: u64,
    kept_now: u64,
    /// The worth of its fighters that lived for a minute, and of those never away from home.
    lived: f64,
    stayed: f64,
    attacks: u32,
    attacking: u64,
    /// Where its army was last told to wait, how many times that place moved, and the seconds
    /// it had one.
    told: Option<Pos>,
    told_moves: u32,
    told_s: u64,
    /// How its attacks went, the seconds its army was split up to finish the match, and the
    /// last second its army wasn't worth four times the other's.
    ends: Ends,
    split: u64,
    unsettled: u64,
    /// Seconds with a small threat at home and nothing more (its strength a quarter of the
    /// army's or less, a worker or two counting for nothing) while the army wasn't out
    /// attacking; how many times that came about; and the share of the army on its way to it or
    /// fighting it, summed over those seconds.
    small: u64,
    small_times: u32,
    small_now: bool,
    small_sent: f64,
    raids: Vec<Raided>,
    raiding: u64,
    /// When each worker it lost died.
    workers_lost: Vec<u64>,
    lost_worth: u64,
    /// The share of the map in sight; of the enemy's army that's known, and of its buildings;
    /// and of the time the enemy's first base was in sight in the last half minute.
    sees: f64,
    knows_army: f64,
    knows_buildings: f64,
    watches: f64,
    looks: u32,
    army_looks: u32,
    casts: BTreeMap<String, Used>,
    /// Of the seconds its casters lived, the share their mana was full.
    caster_s: f64,
    full_s: f64,
    /// Of the places it has for making things, the share standing idle; and what's unspent.
    slots: [f64; 2],
    idle_slots: [f64; 2],
    bank: f64,
    /// The same, matter and energy apart, and why each idle place for fighters stood idle:
    /// supply, matter, energy alone, or nothing but the bot's choice (with something of the
    /// army's for it to make, and without).
    banks: [f64; 2],
    why: [f64; 5],
    full_supply: u64,
    gathered: f64,
    blocked: f64,
    halls: [usize; 2],
    workers: [usize; 2],
    army: [u64; 2],
    /// The worth made of each card, by the pick it was.
    made: BTreeMap<usize, u64>,
    first_made: BTreeMap<usize, u64>,
    /// The worth of each that stood, times seconds, from eight minutes in. (What's kept at the back
    /// lives on, so a healer's a good deal more of the army there is than of what's made.)
    stood: BTreeMap<usize, f64>,
    eyes: Eyes,
}

/// What one side saw, and what it lost looking.
#[derive(Clone, Debug, Default)]
struct Eyes {
    /// Who's been out these last fifteen seconds, and when they last were.
    out: BTreeMap<u32, u64>,
    /// Seconds its units were out scouting, and standing watch; how many it lost at it, or on the
    /// way home from it, and what they'd cost. (A hurt one's let go before it's dead: counted
    /// only while they were still at it, seven in eight of those lost weren't.)
    scouting: u64,
    watching: u64,
    lost: u32,
    lost_worth: u64,
    /// When the enemy's first base was first in sight.
    found: Option<u64>,
    /// When each of the enemy's later main buildings was begun, and first known of.
    halls: BTreeMap<u32, (u64, Option<u64>)>,
    /// The enemy's fighters in sight out of their own bases, by worth, these last seconds.
    abroad: VecDeque<u64>,
    /// When its home was last under attack; how often that began, how long it had seen it
    /// coming each time, added up, and how often for less than five seconds. And how often its
    /// tactical layer had said so before (`Tactics::coming`).
    last_hit: u64,
    hits: u32,
    warned: u64,
    unwarned: u32,
    told: u32,
    told_at: VecDeque<bool>,
    /// The enemy's invisible units within twelve tiles of the heart of this side's army: seconds,
    /// and of those how many it could see them.
    hidden: u64,
    detected: u64,
    /// Seconds it had an army, something that detects and an enemy that hides, and of those how
    /// many one that detects was within eight tiles of the army's heart.
    needs: u64,
    with_army: u64,
    /// Seconds an enemy's scout was within sixteen tiles of this side's buildings.
    looked_over: u64,
}

/// How one raid went.
#[derive(Clone, Debug, Default)]
struct Raided {
    /// When it set out and was over, in seconds, and whether the army was out attacking then.
    from: u64,
    to: u64,
    attacking: bool,
    /// Who went (the most there were at once), by kind, and what they'd cost.
    sent: Vec<usize>,
    /// When one of them first came within ten tiles of a main building of the enemy's.
    there: Option<u64>,
    /// Workers killed; and what the fighters it killed, and those it lost, had cost.
    workers: u32,
    killed: u64,
    lost: u64,
    /// All that in words, once the match is over.
    said: String,
}

impl Raided {
    fn says(&self, g: &Game) -> String {
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for &k in &self.sent {
            *kinds.entry(&g.world.kinds[k].id).or_default() += 1;
        }
        format!(
            "{}:{:02} for {} s, {} {:?} worth {}, {}, killed {} workers and {} of army, lost {}",
            self.from / 60,
            self.from % 60,
            self.to - self.from,
            if self.attacking { "army out" } else { "from home" },
            kinds,
            self.sent.iter().map(|&k| worth(g, k) as u64).sum::<u64>(),
            self.there.map_or("never there".into(), |t| format!("there after {} s", t - self.from)),
            self.workers,
            self.killed,
            self.lost
        )
    }
}

struct Played {
    pair: usize,
    /// Which bot had each player's side.
    bots: [usize; 2],
    decks: [Deck; 2],
    /// Which of the first bot's cards were made too strong for their price (`Strong`).
    strong: Vec<usize>,
    map: &'static str,
    winner: Option<usize>,
    seconds: u64,
    sides: [Side; 2],
}

/// What a side has, and what it's about, in a line.
fn says(g: &Game, bot: &autorts_bot::Bot, side: &Side, doing: &[f64; 4]) -> String {
    let p = g.player(bot.player);
    let workers = g.world.units.iter().filter(|u| u.owner == p.id && !g.units[u.kind].gather.is_empty()).count();
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for u in g.world.units.iter().filter(|u| u.owner == p.id && g.units[u.kind].gather.is_empty()) {
        *kinds.entry(&g.world.kinds[u.kind].id).or_default() += 1;
    }
    let mut up: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for b in g.buildings.iter().filter(|b| b.owner == p.id) {
        let e = up.entry(&g.building_kinds[b.kind].id).or_default();
        if b.complete { e.0 += 1 } else { e.1 += 1 }
    }
    let mut o = format!("  P{} {}: {}m {}e, supply {}/{}, {workers} workers, killed {} lost {}", p.id, bot.name, p.matter(), p.energy(), p.supply_used2 / 2, p.supply_cap2 / 2, side.workers_lost.len(), p.lost);
    if let Some(t) = &bot.tactics {
        let now: f64 = (doing.iter().sum::<f64>()).max(1.0);
        let _ = write!(o, "\n     {:?}: last 15 s fighting {:.0}% out {:.0}% moving {:.0}% standing {:.0}%, holds back {}, exposed {}, incoming {}, enemy reckoned {}, last tried {:?}, scouts {} [{}], coming {:?}, raiding {}, at home [{}]", t.mode, 100.0 * doing[0] / now, 100.0 * doing[1] / now, 100.0 * doing[2] / now, 100.0 * doing[3] / now, t.hold_back, t.exposed, t.incoming, t.reckoned, t.last_tried.map(|p| (p.mine, p.mine_lost, p.theirs, p.theirs_lost)), t.scout_count(), t.describe_scouts(g), t.coming().map(|c| (c.0.tile(), c.1)), g.world.units.iter().filter(|u| u.owner == p.id && t.raiding(u.id) && !t.goes_home_hurt(u.id)).count(), t.describe_parties());
        let _ = write!(o, "\n     {}", t.describe_army(g));
    }
    let _ = write!(o, "\n     army {kinds:?}\n     buildings {}", up.iter().map(|(k, (a, b))| if *b > 0 { format!("{k} {a}+{b}") } else { format!("{k} {a}") }).collect::<Vec<_>>().join(", "));
    let plan = bot.plan_says(g);
    if !plan.is_empty() {
        let _ = write!(o, "\n     {plan}");
    }
    o
}

fn play(setup: &Setup, decks: &[Deck; 2], timeline: bool) -> Result<(Option<usize>, u64, [Side; 2]), String> {
    let (mut g, mut bots) = setup.start()?;
    g.combat_events.watch();
    let mut sides: [Side; 2] = Default::default();
    let fights: Vec<bool> = (0..g.units.len()).map(|k| g.units[k].gather.is_empty() && autorts_bot::intel::fights(&g, k)).collect();
    // The pick each kind of unit is.
    let picks: [BTreeMap<usize, usize>; 2] =
        std::array::from_fn(|i| decks[i].cards.iter().enumerate().filter_map(|(n, c)| Some((g.unit_kind_index(g.players[i].faction, &c.id())?, n))).collect());
    // And the ones that are researches.
    let studies: [Vec<(String, usize)>; 2] = std::array::from_fn(|i| decks[i].cards.iter().enumerate().filter(|(_, c)| g.unit_kind_index(g.players[i].faction, &c.id()).is_none()).map(|(n, c)| (c.id(), n)).collect());
    let mut hurt: BTreeMap<u32, (i64, u64)> = BTreeMap::new();
    let mut was: BTreeMap<u32, (u8, usize, Pos)> = BTreeMap::new();
    // Where each has been these twenty seconds, since it last fought.
    let mut spots: BTreeMap<u32, VecDeque<Pos>> = BTreeMap::new();
    // When each unit was first seen, and whether it's ever been away from home.
    let mut born: BTreeMap<u32, (u64, bool)> = BTreeMap::new();
    let mut watched = [VecDeque::from([0u64]), VecDeque::from([0u64])];
    let mut modes = [false; 2];
    let mut out = [false; 2];
    // When each unit was last on a raid; and who last struck each unit, or cast at it, and when.
    let mut raiders: BTreeMap<u32, u64> = BTreeMap::new();
    let mut struck: BTreeMap<u32, (u32, u64)> = BTreeMap::new();
    let limit = setup.max_minutes as u64 * 60 * SEC;
    let mut winner = None;
    let mut before = [[0.0; 4]; 2];
    if timeline {
        for d in decks {
            println!("{} on {}: {}", d.worker, setup_name(d), d.cards.iter().map(|c| c.name()).collect::<Vec<_>>().join(", "));
        }
    }
    while g.world.tick < limit && winner.is_none() {
        step(&mut g, &mut bots);
        let now = g.world.tick;
        crate::league::note15(&g, &bots, setup.seed, &setup.bots[0], [setup_name(&decks[0]), setup_name(&decks[1])]);
        for (_, e) in g.combat_events.recent().filter(|(tick, _)| *tick + 1 == now) {
            match e {
                CombatEvent::Strike { source: Target::Unit(by), hits, .. } => {
                    for (t, _) in hits {
                        if let Target::Unit(id) = t {
                            struck.insert(*id, (*by, now));
                        }
                    }
                }
                CombatEvent::Cast { caster, target: CastTarget::Unit(id), .. } => {
                    struck.insert(*id, (*caster, now));
                }
                _ => {}
            }
        }
        for (tick, e) in g.combat_events.recent() {
            if let CombatEvent::Cast { caster, kind, ability, target, at } = e
                && *tick + 1 == now
                && let Some(u) = g.world.unit(*caster)
            {
                let rules = &g.combat_kinds[*kind].abilities[*ability].rules;
                let used = sides[u.owner as usize - 1].casts.entry(kind_of(rules)).or_default();
                let near = |r: i64| g.world.units.iter().filter(|o| o.owner != u.owner && fights[o.kind] && o.pos.dist(*at) <= r + g.world.kinds[o.kind].radius as i64).count() as u32;
                // (One that's just died of it isn't there to be asked what it was.)
                let on_worker = matches!(target, CastTarget::Unit(id) if g.world.unit(*id).is_some_and(|o| !g.units[o.kind].gather.is_empty()));
                used.casts += 1;
                used.wasted += (on_worker || near(8 * TILE as i64) == 0) as u32;
                if let AbilityRules::Emp { radius, .. } | AbilityRules::PoisonCloud { radius, .. } | AbilityRules::SlowCloud { radius, .. } = rules {
                    used.caught += near(*radius);
                }
            }
        }
        if !now.is_multiple_of(SEC) {
            continue;
        }
        let s = now / SEC;
        winner = g.winner().map(|w| w as usize - 1);
        // Who's died since a second ago.
        for (id, (owner, kind, at)) in &was {
            if g.world.unit(*id).is_none() {
                // To a raid: struck by one of it these three seconds, or by nobody and with one
                // of it near (a cloud's doing).
                let theirs = 2 - *owner as usize;
                let lately = |r: &u32| raiders.get(r).is_some_and(|t| t + 5 > s);
                let by_raid = match struck.get(id).filter(|x| x.1 + 3 * SEC > now) {
                    Some((by, _)) => lately(by),
                    None => was.iter().any(|(r, (o, _, p))| o != owner && lately(r) && p.dist(*at) < 8 * TILE as i64),
                };
                if by_raid && let Some(r) = sides[theirs].raids.last_mut() {
                    if fights[*kind] {
                        r.killed += worth(&g, *kind) as u64;
                    } else if !g.units[*kind].gather.is_empty() {
                        r.workers += 1;
                    }
                }
                // (One that's hurt goes home by itself, and may not get there.)
                if raiders.get(id).is_some_and(|t| t + 20 > s) && let Some(r) = sides[*owner as usize - 1].raids.last_mut() {
                    r.lost += worth(&g, *kind) as u64;
                }
                let side = &mut sides[*owner as usize - 1];
                if fights[*kind] {
                    if let Some(&(t, left)) = born.get(id)
                        && t + 60 <= s
                    {
                        side.lived += worth(&g, *kind) as f64;
                        side.stayed += if left { 0.0 } else { worth(&g, *kind) as f64 };
                    }
                    side.lost_worth += worth(&g, *kind) as u64;
                } else if !g.units[*kind].gather.is_empty() {
                    side.workers_lost.push(s);
                }
            }
        }
        for i in 0..2 {
            look(&g, i, s, &fights, &picks[i], &mut hurt, &was, &mut born, &mut spots, &mut sides[i], &bots[i].army_plan().iter().map(|a| a.0).collect::<Vec<_>>());
            let side = &mut sides[i];
            let me = i as u8 + 1;
            for (id, n) in &studies[i] {
                if g.player(me).research.get(id).is_some_and(|&l| l > 0) {
                    side.made.entry(*n).or_default();
                }
            }
            let t = bots[i].tactics.as_ref();
            let attacking = t.is_some_and(|t| t.mode == Mode::Attack);
            side.attacks += (attacking && !modes[i]) as u32;
            side.attacking += attacking as u64;
            modes[i] = attacking;
            if let Some(t) = t {
                side.ends = t.ends;
                side.split += (attacking && t.split() > 0) as u64;
                if let Some(p) = t.waits() {
                    side.told_s += 1;
                    if side.told.is_none_or(|was| was.dist(p) > 8 * TILE as i64) {
                        side.told_moves += side.told.is_some() as u32;
                        side.told = Some(p);
                    }
                }
            }
            let sent = small_threat(&g, me, &bots[i].intel, &fights).filter(|_| !attacking);
            side.small += sent.is_some() as u64;
            side.small_times += (sent.is_some() && !side.small_now) as u32;
            side.small_now = sent.is_some();
            side.small_sent += sent.unwrap_or(0.0);
            // (A hurt scout on its way home has a raider's job, and was counted as a raid of one:
            // four raids a match in place of one and a bit, 2026-12-23.)
            let on_it: Vec<&autorts_sim::world::Unit> = g.world.units.iter().filter(|u| u.owner == me && t.is_some_and(|t| t.raiding(u.id) && !t.goes_home_hurt(u.id))).collect();
            let raiding = !on_it.is_empty();
            if raiding && !out[i] {
                side.raids.push(Raided { from: s, attacking, ..Default::default() });
            }
            if raiding && let Some(r) = side.raids.last_mut() {
                r.to = s;
                if on_it.len() > r.sent.len() {
                    r.sent = on_it.iter().map(|u| u.kind).collect();
                }
                let there = |u: &autorts_sim::world::Unit| g.buildings.iter().any(|b| b.owner != me && !g.building_kinds[b.kind].dropoff.is_empty() && g.building_center(b).dist(u.pos) < 10 * TILE as i64);
                if r.there.is_none() && on_it.iter().any(|u| there(u)) {
                    r.there = Some(s);
                }
                for u in &on_it {
                    raiders.insert(u.id, s);
                }
            }
            side.raiding += raiding as u64;
            out[i] = raiding;
            let intel = &bots[i].intel;
            let (ex, ey) = intel.enemy_home.tile();
            if g.visible(me, ex, ey) {
                watched[i].push_back(s);
                side.eyes.found.get_or_insert(s);
            }
            if let Some(t) = t {
                eyes(&g, me, s, &fights, intel, t, &was, &mut side.eyes);
                let theirs = bots[1 - i].tactics.as_ref();
                side.eyes.looked_over += g.world.units.iter().any(|u| u.owner != me && theirs.is_some_and(|t| t.is_scout(u.id)) && g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(u.pos) < 16 * TILE as i64)) as u64;
            }
            side.watches += watched[i].back().is_some_and(|&t| t + 30 > s && t > 0) as u32 as f64;
            if s.is_multiple_of(5) {
                side.looks += 1;
                let (w, h) = (g.world.map.width() as i32, g.world.map.height() as i32);
                let seen = (0..h).step_by(2).flat_map(|y| (0..w).step_by(2).map(move |x| (x, y))).filter(|&(x, y)| g.visible(me, x, y)).count();
                side.sees += seen as f64 / ((w as usize).div_ceil(2) * (h as usize).div_ceil(2)) as f64;
                let theirs: u64 = g.world.units.iter().filter(|u| u.owner != me && fights[u.kind]).map(|u| worth(&g, u.kind) as u64).sum();
                if theirs > 0 {
                    let known: u64 = intel.roster().filter(|r| fights[r.kind] && g.world.unit(r.id).is_some()).map(|r| worth(&g, r.kind) as u64).sum();
                    side.army_looks += 1;
                    side.knows_army += known as f64 / theirs as f64;
                }
                let up = g.buildings.iter().filter(|b| b.owner != me).count();
                side.knows_buildings += g.buildings.iter().filter(|b| b.owner != me && intel.known.contains_key(&b.id)).count() as f64 / up.max(1) as f64;
            }
        }
        let armies = [1, 2].map(|p| g.world.units.iter().filter(|u| u.owner == p && fights[u.kind]).map(|u| worth(&g, u.kind) as u64).sum::<u64>());
        for i in 0..2 {
            if armies[i] < armies[1 - i] * 4 {
                sides[i].unsettled = s;
            }
        }
        if std::env::var("PLAN5").is_ok() && timeline && s.is_multiple_of(15) {
            for b in &bots {
                println!("     {} {}", b.name, b.plan_says(&g));
            }
        }
        if timeline && s.is_multiple_of(15) {
            println!("{}:{:02}", s / 60, s % 60);
            for i in 0..2 {
                let doing = std::array::from_fn(|k| sides[i].doing[k] - before[i][k]);
                before[i] = sides[i].doing;
                println!("{}", says(&g, &bots[i], &sides[i], &doing));
            }
        }
        was = g.world.units.iter().map(|u| (u.id, (u.owner, u.kind, u.pos))).collect();
    }
    let seconds = g.world.tick / SEC;
    for u in g.world.units.iter().filter(|u| fights[u.kind]) {
        if let Some(&(t, left)) = born.get(&u.id)
            && t + 60 <= seconds
        {
            let side = &mut sides[u.owner as usize - 1];
            side.lived += worth(&g, u.kind) as f64;
            side.stayed += if left { 0.0 } else { worth(&g, u.kind) as f64 };
        }
    }
    for (i, side) in sides.iter_mut().enumerate() {
        let p = &g.players[i];
        side.gathered = (p.gathered_matter_milli + p.gathered_energy_milli) as f64 / 1000.0 / (seconds.max(1) as f64 / 60.0);
        side.blocked = p.supply_blocked_ticks as f64 / SEC as f64;
        side.workers_lost.retain(|t| t + TIDYING < seconds);
        for r in &mut side.raids {
            r.said = r.says(&g);
            if timeline {
                println!("P{} raided at {}", i + 1, r.said);
            }
        }
    }
    Ok((winner, seconds, sides))
}

/// With a small threat at a side's home, and nothing more: the share of its army that's on its
/// way there or fighting it.
fn small_threat(g: &Game, me: u8, intel: &Intel, fights: &[bool]) -> Option<f64> {
    let t = TILE as i64;
    let there: Vec<&autorts_bot::intel::Seen> = intel.seen.iter().filter(|s| intel.power[s.kind] > 0 && g.buildings.iter().any(|b| b.owner == me && g.building_center(b).dist(s.pos) < 10 * t)).collect();
    let workers = there.iter().filter(|s| !fights[s.kind]).count();
    let threat: i64 = there.iter().map(|s| if !fights[s.kind] && workers <= 2 { 1 } else { s.power }).sum();
    let army: Vec<u32> = g.world.units.iter().filter(|u| u.owner == me && fights[u.kind]).map(|u| u.id).collect();
    let strength = |ids: &mut dyn Iterator<Item = u32>| ids.map(|id| intel.unit_power(g, id)).sum::<i64>();
    let all = strength(&mut army.iter().copied());
    if threat == 0 || threat * 4 > all {
        return None;
    }
    let on_it = |id: u32| {
        g.fighter(id).is_some_and(|f| {
            let to = |p: Pos| there.iter().any(|s| s.pos.dist(p) < 5 * t);
            let at = |x: &Target| matches!(x, Target::Unit(u) if there.iter().any(|s| s.id == *u));
            f.target.as_ref().is_some_and(at) || matches!(&f.order, Order::AttackMove(p) if to(*p)) || matches!(&f.order, Order::Attack(x) if at(x))
        })
    };
    Some(strength(&mut army.iter().copied().filter(|&id| on_it(id))) as f64 / all.max(1) as f64)
}

/// What a side sees at one second, and what's become of its scouts.
#[allow(clippy::too_many_arguments)]
fn eyes(g: &Game, me: u8, s: u64, fights: &[bool], intel: &Intel, t: &Tactics, was: &BTreeMap<u32, (u8, usize, Pos)>, e: &mut Eyes) {
    let tile = TILE as i64;
    let mine = |u: &&autorts_sim::world::Unit| u.owner == me;
    for u in g.world.units.iter().filter(mine) {
        e.watching += t.stands_watch(u.id) as u64;
        e.scouting += (t.is_scout(u.id) && !t.stands_watch(u.id)) as u64;
    }
    e.out.retain(|_, last| s <= *last + 15);
    let (alive, gone): (BTreeMap<u32, u64>, BTreeMap<u32, u64>) = std::mem::take(&mut e.out).into_iter().partition(|(id, _)| g.world.unit(*id).is_some());
    for id in gone.keys() {
        if let Some((_, kind, _)) = was.get(id) {
            e.lost += 1;
            e.lost_worth += worth(g, *kind) as u64;
        }
    }
    e.out = alive;
    e.out.extend(g.world.units.iter().filter(mine).map(|u| u.id).filter(|&id| t.is_scout(id)).map(|id| (id, s)));
    for b in g.buildings.iter().filter(|b| b.owner != me && !g.building_kinds[b.kind].dropoff.is_empty()) {
        let hall = e.halls.entry(b.id).or_insert((s, None));
        if hall.1.is_none() && intel.known.contains_key(&b.id) {
            hall.1 = Some(s);
        }
    }
    let of = |who: bool| -> Vec<Pos> { g.buildings.iter().filter(|b| (b.owner == me) == who).map(|b| g.building_center(b)).collect() };
    let (home, theirs) = (of(true), of(false));
    let abroad: u64 = intel.seen.iter().filter(|x| fights[x.kind] && !theirs.iter().any(|b| b.dist(x.pos) < 14 * tile)).map(|x| worth(g, x.kind) as u64).sum();
    e.abroad.push_back(abroad);
    e.told_at.push_back(t.coming().is_some());
    if e.abroad.len() > 90 {
        e.abroad.pop_front();
        e.told_at.pop_front();
    }
    // An attack: a quarter of the enemy's army, and no less than 300 of it, at this side's home.
    let foes = || g.world.units.iter().filter(|u| u.owner != me && fights[u.kind]);
    let all: u64 = foes().map(|u| worth(g, u.kind) as u64).sum();
    let here: u64 = foes().filter(|u| home.iter().any(|h| h.dist(u.pos) < 11 * tile)).map(|u| worth(g, u.kind) as u64).sum();
    if here >= 300 && here * 4 >= all {
        if s > e.last_hit + 45 {
            // How long a third of it has been in sight, but for gaps of up to eight seconds.
            let (mut since, mut gap) = (0, 0);
            for (n, &w) in e.abroad.iter().rev().enumerate() {
                if w * 3 >= here {
                    since = n as u64;
                    gap = 0;
                } else {
                    gap += 1;
                    if gap > 8 {
                        break;
                    }
                }
            }
            e.hits += 1;
            e.warned += since;
            e.unwarned += (since < 5) as u32;
            e.told += e.told_at.iter().rev().skip(5).take(30).any(|&t| t) as u32;
        }
        e.last_hit = s;
    }
    // The heart of the army: whoever has most of it about them.
    let army: Vec<Pos> = g.world.units.iter().filter(mine).filter(|u| fights[u.kind] && !t.is_scout(u.id) && !t.raiding(u.id)).map(|u| u.pos).collect();
    let heart = army.iter().copied().max_by_key(|p| army.iter().filter(|q| q.dist2(*p) < (8 * tile).pow(2)).count());
    if let Some(heart) = heart.filter(|_| army.len() >= 6) {
        for u in g.world.units.iter().filter(|u| u.owner != me && g.invisible(u.id) && u.pos.dist(heart) < 12 * tile) {
            e.hidden += 1;
            e.detected += g.can_see(me, Target::Unit(u.id)) as u64;
        }
    }
    if intel.seen_invisible || intel.hiders_possible {
        let eyes: Vec<Pos> = g.world.units.iter().filter(mine).filter(|u| g.units[u.kind].gather.is_empty() && g.combat_kinds[u.kind].detects()).map(|u| u.pos).collect();
        if let Some(heart) = heart.filter(|_| army.len() >= 6 && !eyes.is_empty()) {
            e.needs += 1;
            e.with_army += eyes.iter().any(|p| p.dist(heart) < 8 * tile) as u64;
        }
    }
}

/// A side at one second.
#[allow(clippy::too_many_arguments)]
fn look(g: &Game, i: usize, s: u64, fights: &[bool], picks: &BTreeMap<usize, usize>, hurt: &mut BTreeMap<u32, (i64, u64)>, was: &BTreeMap<u32, (u8, usize, Pos)>, born: &mut BTreeMap<u32, (u64, bool)>, spots: &mut BTreeMap<u32, VecDeque<Pos>>, side: &mut Side, wants: &[usize]) {
    let me = i as u8 + 1;
    let t = TILE as i64;
    let homes: Vec<Pos> = g.buildings.iter().filter(|b| b.owner == me).map(|b| g.building_center(b)).collect();
    let mut doing = [0u64; 4];
    let (mut fighters, mut contact, mut workers, mut army) = (0, false, 0, 0u64);
    for u in g.world.units.iter().filter(|u| u.owner == me) {
        let w = worth(g, u.kind) as u64;
        if s >= STANDS_FROM && let Some(&n) = picks.get(&u.kind) {
            *side.stood.entry(n).or_default() += w as f64;
        }
        let new = !born.contains_key(&u.id);
        born.entry(u.id).or_insert((s, false));
        if new && let Some(&n) = picks.get(&u.kind) {
            *side.made.entry(n).or_default() += w;
            side.first_made.entry(n).or_insert(s);
        }
        // (One that's turned into another card since is that one, and no longer the first.)
        if !new && let Some(old) = was.get(&u.id)
            && old.1 != u.kind
            && let Some(&n) = picks.get(&u.kind)
        {
            if let Some(&from) = picks.get(&old.1) {
                let e = side.made.entry(from).or_default();
                *e = e.saturating_sub(worth(g, old.1) as u64);
            }
            *side.made.entry(n).or_default() += w;
            side.first_made.entry(n).or_insert(s);
        }
        let Some(f) = g.fighter(u.id) else { continue };
        let max = g.max_mana(me, u.kind);
        if max > 0 && !g.combat_kinds[u.kind].abilities.is_empty() {
            side.caster_s += 1.0;
            side.full_s += (f.mana * 100 >= max * 95) as u32 as f64;
        }
        for (ai, a) in g.combat_kinds[u.kind].abilities.iter().enumerate().filter(|(ai, a)| a.rules.mana() > 0 && g.can_use(u.id, *ai)) {
            let good = |o: &autorts_sim::world::Unit| match a.rules {
                AbilityRules::Lockdown { condition, .. } => g.lockdown_fits(o.id, condition) && g.fighter(o.id).is_some_and(|f| f.locked == 0),
                AbilityRules::Deathtouch { targets, .. } => targets == autorts_sim::data::Targets::Both || (targets == autorts_sim::data::Targets::Air) == g.combat_kinds[o.kind].flies,
                AbilityRules::ManaBurn { .. } | AbilityRules::Emp { .. } => g.fighter(o.id).is_some_and(|f| f.mana >= 30_000),
                _ => true,
            };
            let on_foe = !matches!(a.rules, AbilityRules::Matrix { .. } | AbilityRules::Buff { .. } | AbilityRules::Stim { .. } | AbilityRules::Blink { .. } | AbilityRules::Invisibility { .. });
            let r = if on_foe { a.rules.range().unwrap_or(0) + 2 * t } else { 8 * t } + g.world.kinds[u.kind].radius as i64;
            if g.world.units.iter().any(|o| o.owner != me && fights[o.kind] && o.pos.dist(u.pos) - g.world.kinds[o.kind].radius as i64 <= r && good(o) && g.can_see(me, Target::Unit(o.id))) {
                side.casts.entry(kind_of(&g.combat_kinds[u.kind].abilities[ai].rules)).or_default().ready += 1;
            }
        }
        if !fights[u.kind] {
            workers += !g.units[u.kind].gather.is_empty() as usize;
            continue;
        }
        fighters += 1;
        army += w;
        let h = hurt.entry(u.id).or_insert((f.hp, 0));
        if f.hp < h.0 {
            h.1 = s;
        }
        h.0 = f.hp;
        let home = homes.iter().any(|h| h.dist(u.pos) < HOME * t);
        if !home && let Some(b) = born.get_mut(&u.id) {
            b.1 = true;
        }
        let busy = !f.swings.is_empty() || f.casting.is_some() || matches!(f.target, Some(Target::Unit(_) | Target::Building(_))) || (h.1 > 0 && h.1 + 3 > s);
        let what = if busy {
            contact = true;
            0
        } else if !home {
            1
        } else if was.get(&u.id).is_none_or(|w| w.2.dist(u.pos) > t / 3) {
            2
        } else {
            3
        };
        doing[what] += w;
        let spot = spots.entry(u.id).or_default();
        if busy {
            spot.clear();
        }
        spot.push_back(u.pos);
        if spot.len() > 20 {
            spot.pop_front();
        }
        if born.get(&u.id).is_some_and(|b| b.0 + 20 <= s) {
            side.sits[0] += w as f64;
            if spot.len() == 20 && spot[0].dist(u.pos) < 3 * t {
                side.sits[if home { 1 } else { 2 }] += w as f64;
            }
        }
    }
    if contact {
        side.first_fight.get_or_insert(s);
    }
    if fighters >= 6 {
        for (sum, d) in side.doing.iter_mut().zip(doing) {
            *sum += d as f64;
        }
        side.armed += 1;
    }
    let kept = fighters >= 6 && (doing[2] + doing[3]) * 4 >= doing.iter().sum::<u64>() * 3;
    side.kept += kept as u64;
    side.kept_now = if kept { side.kept_now + 1 } else { 0 };
    side.kept_longest = side.kept_longest.max(side.kept_now);
    side.quiet_now = if fighters >= 6 && !contact { side.quiet_now + 1 } else { 0 };
    side.quiet = side.quiet.max(side.quiet_now);
    let p = &g.players[i];
    side.bank += (p.matter() + p.energy()) as f64;
    side.banks[0] += p.matter() as f64;
    side.banks[1] += p.energy() as f64;
    side.full_supply += (p.supply_used2 >= 380) as u64;
    let has = |r: &usize| g.buildings.iter().any(|o| o.owner == me && o.complete && g.building_kinds[o.kind].counts_as.contains(r));
    for b in g.buildings.iter().filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].trains.is_empty()) {
        let slots = g.building_kinds[b.kind].slots as usize;
        // (Those that train nothing but workers, and those that train fighters.)
        let n = g.building_kinds[b.kind].trains.iter().any(|&k| fights[k]) as usize;
        side.slots[n] += slots as f64;
        let idle = slots.saturating_sub(b.active.len());
        side.idle_slots[n] += idle as f64;
        if n == 1 && idle > 0 {
            let room = p.supply_cap2.saturating_sub(p.supply_used2);
            let (matter, energy) = g.spendable(me);
            let mut can: Vec<usize> = g.building_kinds[b.kind].trains.iter().copied().filter(|&k| fights[k] && g.units[k].requires.iter().all(has)).collect();
            let mut why = 0;
            can.retain(|&k| g.units[k].supply2 <= room);
            if !can.is_empty() {
                why = 1;
                can.retain(|&k| g.units[k].cost.matter as u64 <= matter);
            }
            if why == 1 && !can.is_empty() {
                why = 2;
                can.retain(|&k| g.units[k].cost.energy as u64 <= energy);
            }
            if why == 2 && !can.is_empty() {
                why = if can.iter().any(|k| wants.contains(k)) { 3 } else { 4 };
            }
            side.why[why] += idle as f64;
        }
    }
    for (n, at) in [300, 600].into_iter().enumerate() {
        if s == at {
            side.halls[n] = g.buildings.iter().filter(|b| b.owner == me && !g.building_kinds[b.kind].dropoff.is_empty()).count();
            side.workers[n] = workers;
            side.army[n] = army;
        }
    }
}

/// The decks and the map of a pair: every setup against every other in turn, each map in turn.
pub(crate) fn pair(n: usize, seed: u64, only: Option<usize>, map: Option<&'static str>) -> ([Deck; 2], &'static str) {
    let setups = cards::setups().len();
    let of = |k: usize| only.unwrap_or(k % setups);
    let s = (seed << 20) + n as u64 * 2;
    ([Deck::drafted_on(of(n), s), Deck::drafted_on(of(n + n / setups), s + 1)], map.unwrap_or(MAPS[n % MAPS.len()].0))
}

/// One card of the first bot's deck made far too strong for its price, as a slip in the rules
/// would: does the bot find it out and make an army of it? (Henry, 2026-12-22: "if we
/// (accidentally) made one unit very overpowered, we'd hope the bot's decision making would be
/// general enough to figure that out and abuse it.")
#[derive(Clone, Debug)]
pub(crate) struct Strong {
    /// `damage`, `health`, `cost`, `spell` (what its abilities do), or `none`, to see how much of
    /// the same cards is made as they are. Or anything the army lab makes too strong
    /// (`armylab::BOOSTS`): a healer that can't attack, two that are only strong together.
    what: String,
    by: f64,
}

impl Strong {
    /// Which card of a deck: each of those it can be done to in turn, pair by pair.
    fn pick(&self, deck: &Deck, pair: usize, spells: bool) -> Option<usize> {
        let can: Vec<usize> = (0..deck.cards.len())
            .filter(|&i| {
                let Pick::Unit(c) = &deck.cards[i] else { return false };
                let u = cards::cards().unit(c).expect("a card's unit");
                !spells || u.abilities.iter().any(|a| Strong::stronger(a, 2.0).is_some())
            })
            .collect();
        (!can.is_empty()).then(|| can[pair % can.len()])
    }

    /// An ability that does so many times as much, if it's one that does something to a fight
    /// by its numbers.
    pub(crate) fn stronger(a: &Ability, by: f64) -> Option<Ability> {
        let mut a = a.clone();
        match &mut a {
            Ability::Heal { amount, health_per_mana, .. } => {
                *amount *= by;
                *health_per_mana *= by;
            }
            Ability::DefensiveMatrix { absorbs, .. } => *absorbs *= by,
            Ability::PoisonCloud { damage, .. } | Ability::SpellAttack { damage, .. } => *damage *= by,
            Ability::Deathtouch { percent, .. } => *percent = (*percent * by).min(100.0),
            Ability::ManaBurn { damage_per_mana, .. } => *damage_per_mana *= by,
            Ability::Lockdown { duration, .. } => *duration *= by,
            Ability::Stim { attack_speed_percent, .. } => *attack_speed_percent *= by,
            Ability::EnhancedAttack { damage_percent, .. } if *damage_percent > 0.0 => *damage_percent *= by,
            Ability::Buff { raises, .. } => {
                for x in [&mut raises.damage_percent, &mut raises.attack_speed_percent, &mut raises.health_regen, &mut raises.melee_defense, &mut raises.ranged_defense, &mut raises.special_defense] {
                    *x *= by;
                }
            }
            _ => return None,
        }
        Some(a)
    }

    /// Makes it strong for one of the two sides, and says which of its cards it's about.
    fn make(&self, setup: &mut Setup, player: usize, deck: &Deck, pair: usize, spells: bool) -> Vec<usize> {
        let mut f = Faction::parse(setup.custom[player].as_ref().expect("a deck's faction")).expect("a deck's faction");
        if !["damage", "health", "cost", "spell", "none"].contains(&self.what.as_str()) {
            let ids = boost(&mut f, &self.what, pair);
            setup.custom[player] = Some(f.to_toml());
            return (0..deck.cards.len()).filter(|&i| ids.contains(&deck.cards[i].id())).collect();
        }
        let Some(pick) = self.pick(deck, pair, spells) else { return Vec::new() };
        let id = deck.cards[pick].id();
        let u = f.units.iter_mut().find(|u| u.id == id).expect("the card's unit");
        match self.what.as_str() {
            "damage" => u.attacks.iter_mut().for_each(|a| a.damage *= self.by),
            "health" => u.health *= self.by,
            "cost" => u.cost = Cost { matter: ((u.cost.matter as f64 / self.by) as u32).max(1), energy: (u.cost.energy as f64 / self.by) as u32 },
            "spell" => {
                for a in &mut u.abilities {
                    if let Some(b) = Strong::stronger(a, self.by) {
                        *a = b;
                    }
                }
            }
            _ => {}
        }
        setup.custom[player] = Some(f.to_toml());
        vec![pick]
    }
}

/// A match between two decks.
pub(crate) fn setup_of(decks: &[Deck; 2], bots: [&str; 2], map: &str, seed: u64, minutes: u32) -> Setup {
    let mut setup = Setup::new([0, 0], bots, seed, minutes);
    setup.map = MapChoice::Named(map.to_string());
    setup.custom = [0, 1].map(|i| Some(cards::faction(&decks[i]).expect("a deck's faction").to_toml()));
    setup
}

pub fn drafts(args: &[String]) -> ExitCode {
    let usage = || {
        eprintln!(
            "usage: tools drafts --bots A,B [--pairs 30] [--seed 1] [--minutes 30] [--map NAME] [--setup ID]
       [--from N] [--places N] [--log] [--casts] [--cards]
  --from N    the first pair to play (they're numbered from 0)
  --places N  how many matches run at once on this machine, over every run of this tool
  --log       a line for every match, and one for every raid in it
  --timeline  plays only the first pair (and only once), and says every fifteen seconds
              what each side has and is about
  --casts     what was cast, by kind of ability: how often, how long a unit that could cast
              it had something to cast it at for each time it did, how much of it went on
              workers or with no fight about, and how many a cloud caught
  --strong WHAT[=N]  a card of the first bot's deck does N (3) times what it should for its
              price: damage, health, cost, spell, or none (those cards as they are). Or
              what `tools armylab blind --list` has: healer (a mighty heal on a card that
              can't attack), bearer, duo (two only strong together), and so on
  --strong-of spells  only cards with a spell, for comparing with --strong spell
  --cards     how much of its army each side made of each pick"
        );
        ExitCode::FAILURE
    };
    let mut bots: Vec<String> = Vec::new();
    let (mut pairs, mut seed, mut minutes, mut from) = (30usize, 1u64, 30u32, 0usize);
    let (mut map, mut only) = (None, None);
    let (mut strong, mut of_spells): (Option<Strong>, bool) = (None, false);
    let (mut log, mut casts, mut by_card, mut timeline) = (false, false, false, false);
    let mut places = std::thread::available_parallelism().map_or(8, |n| n.get()).saturating_sub(4).max(1);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().unwrap_or_default();
        match a.as_str() {
            "--bots" => bots = value().split(',').map(str::to_string).collect(),
            "--pairs" => pairs = value().parse().unwrap_or(30),
            "--seed" => seed = value().parse().unwrap_or(1),
            "--minutes" => minutes = value().parse().unwrap_or(30),
            "--from" => from = value().parse().unwrap_or(0),
            "--places" => places = value().parse().unwrap_or(places).max(1),
            "--log" => log = true,
            "--timeline" => timeline = true,
            "--casts" => casts = true,
            "--cards" => by_card = true,
            "--strong" => {
                let v = value();
                let (what, by) = v.split_once('=').unwrap_or((&v, "3"));
                of_spells |= what == "spell";
                if !["damage", "health", "cost", "spell", "none"].contains(&what) && BOOSTS.iter().all(|b| b.0 != what) {
                    eprintln!("nothing called {what} to make strong");
                    return usage();
                }
                strong = Some(Strong { what: what.to_string(), by: by.parse().unwrap_or(3.0) });
            }
            "--strong-of" => of_spells = value() == "spells",
            "--map" => {
                let v = value();
                let Some(m) = MAPS.iter().find(|m| m.0 == v) else {
                    eprintln!("no map called {v}");
                    return usage();
                };
                map = Some(m.0);
            }
            "--setup" => {
                let v = value();
                let Some(i) = cards::setups().iter().position(|s| s.id == v) else {
                    eprintln!("no setup called {v}");
                    return usage();
                };
                only = Some(i);
            }
            _ => return usage(),
        }
    }
    if bots.len() != 2 {
        return usage();
    }
    // (A bot against itself plays each pair once: the second match would be the first again.)
    let twice = bots[0] != bots[1];
    let jobs: Vec<(usize, usize)> = (from..from + if timeline { 1 } else { pairs }).flat_map(|p| (0..if twice && !timeline { 2 } else { 1 }).map(move |k| (p, k))).collect();
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Played>> = Mutex::new(Vec::new());
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..places.min(jobs.len()) {
            scope.spawn(|| {
                while let Some(&(p, k)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let _turn = Turn::take(places);
                    let (decks, map) = pair(p, seed, only, map);
                    let who = [k, 1 - k];
                    let mut setup = setup_of(&decks, [&bots[who[0]], &bots[who[1]]], map, seed + p as u64, minutes);
                    let first = who[0];
                    let made = strong.as_ref().map_or(Vec::new(), |s| s.make(&mut setup, first, &decks[first], p, of_spells));
                    match play(&setup, &decks, timeline) {
                        Ok((winner, seconds, sides)) => done.lock().unwrap().push(Played { pair: p, bots: who, decks, strong: made, map, winner, seconds, sides }),
                        Err(e) => eprintln!("pair {p}: {e}"),
                    }
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|p| (p.pair, p.bots[0]));
    print!("{}", report(&bots, &done, log, casts, by_card, twice));
    println!("{} matches in {:.0} s", done.len(), started.elapsed().as_secs_f64());
    ExitCode::SUCCESS
}

fn setup_name(d: &Deck) -> &'static str {
    &cards::setups()[d.setup].id
}

fn report(bots: &[String], done: &[Played], log: bool, casts: bool, by_card: bool, twice: bool) -> String {
    let mut o = String::new();
    let mean = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
    if log {
        for m in done {
            let score = |i: usize| {
                let s = &m.sides[i];
                format!("{} {} kept home {:.0}% longest {}s attacks {} raids {} workers killed {}", bots[m.bots[i]], setup_name(&m.decks[i]), 100.0 * s.kept as f64 / s.armed.max(1) as f64, s.kept_longest, s.attacks, s.raids.len(), m.sides[1 - i].workers_lost.len())
            };
            let won = m.winner.map_or("nobody".into(), |w| format!("player {} ({})", w + 1, bots[m.bots[w]]));
            let _ = writeln!(o, "pair {} {} {:.1} min, won by {won} | {} | {}", m.pair, m.map, m.seconds as f64 / 60.0, score(0), score(1));
            for i in 0..2 {
                for r in &m.sides[i].raids {
                    let _ = writeln!(o, "  {} raided at {}", bots[m.bots[i]], r.said);
                }
            }
        }
    }
    if twice {
        // Its score in each pair: 0, a half or 1 (a match nobody won is half a win each).
        let mut pairs: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for m in done {
            pairs.entry(m.pair).or_default().push(m.winner.map_or(0.5, |w| (m.bots[w] == 0) as u32 as f64));
        }
        let scores: Vec<f64> = pairs.values().map(|v| mean(v)).collect();
        let avg = mean(&scores);
        let error = (scores.iter().map(|s| (s - avg).powi(2)).sum::<f64>() / (scores.len().max(2) - 1) as f64 / scores.len().max(1) as f64).sqrt();
        let count = |w: Option<usize>| done.iter().filter(|m| m.winner.map(|x| m.bots[x]) == w).count();
        let _ = writeln!(o, "{} won {}, {} won {}, {} not over: {} scores {:.1}% (+-{:.1})", bots[0], count(Some(0)), bots[1], count(Some(1)), count(None), bots[0], 100.0 * avg, 100.0 * error);
        let by = |name: &dyn Fn(&Played) -> String| {
            let mut t: BTreeMap<String, (f64, usize)> = BTreeMap::new();
            for m in done {
                let e = t.entry(name(m)).or_default();
                e.0 += m.winner.map_or(0.5, |w| (m.bots[w] == 0) as u32 as f64);
                e.1 += 1;
            }
            t.into_iter().map(|(k, (w, n))| format!("{k} {w}/{n}")).collect::<Vec<_>>().join("  ")
        };
        let first = |m: &Played| m.bots.iter().position(|&b| b == 0).unwrap();
        let _ = writeln!(o, "  with each setup: {}", by(&|m| setup_name(&m.decks[first(m)]).to_string()));
        let _ = writeln!(o, "  on each map:     {}", by(&|m| m.map.to_string()));
    }
    let _ = writeln!(o, "  length: {:.1} minutes on average, longest {:.1}", mean(&done.iter().map(|m| m.seconds as f64 / 60.0).collect::<Vec<_>>()), done.iter().map(|m| m.seconds).max().unwrap_or(0) as f64 / 60.0);
    // Each bot's sides, with the other's beside them.
    let of = |b: usize| -> Vec<(&Side, &Side, f64)> { done.iter().flat_map(|m| (0..2).filter(move |&i| m.bots[i] == b || !twice).map(move |i| (&m.sides[i], &m.sides[1 - i], m.seconds as f64))).collect() };
    let shown: Vec<usize> = if twice { vec![0, 1] } else { vec![0] };
    let columns: Vec<Vec<(&Side, &Side, f64)>> = shown.iter().map(|&b| of(b)).collect();
    let _ = writeln!(o, "\n{:<44}{}", "", shown.iter().map(|&b| format!("{:>10}", bots[b])).collect::<String>());
    let mut row = |name: &str, f: &dyn Fn(&Side, &Side, f64) -> f64, digits: usize| {
        let _ = writeln!(o, "{name:<44}{}", columns.iter().map(|c| format!("{:>10.digits$}", mean(&c.iter().map(|(a, b, s)| f(a, b, *s)).collect::<Vec<_>>()))).collect::<String>());
    };
    let share = |s: &Side, i: usize| 100.0 * s.doing[i] / s.doing.iter().sum::<f64>().max(1.0);
    row("army fighting, % of its time", &|a, _, _| share(a, 0), 1);
    row("army out on the map, not fighting, %", &|a, _, _| share(a, 1), 1);
    row("army moving about at home, %", &|a, _, _| share(a, 2), 1);
    row("army standing at home, %", &|a, _, _| share(a, 3), 1);
    row("army sitting at home for 20 s or more, %", &|a, _, _| 100.0 * a.sits[1] / a.sits[0].max(1.0), 1);
    row("army sitting out on the map for 20 s, %", &|a, _, _| 100.0 * a.sits[2] / a.sits[0].max(1.0), 1);
    row("army kept home, % of the time it has one", &|a, _, _| 100.0 * a.kept as f64 / a.armed.max(1) as f64, 1);
    row("  longest at a stretch, s", &|a, _, _| a.kept_longest as f64, 0);
    row("fighters that never left home, %", &|a, _, _| 100.0 * a.stayed / a.lived.max(1.0), 1);
    row("longest with no fighting at all, s", &|a, _, _| a.quiet as f64, 0);
    row("first fight, s", &|a, _, s| a.first_fight.map_or(s, |f| f as f64), 0);
    row("attacks set out", &|a, _, _| a.attacks as f64, 1);
    row("time attacking, %", &|a, _, s| 100.0 * a.attacking as f64 / s, 1);
    let turned = |a: &Side| (a.ends.broken + a.ends.turned) as f64;
    row("  turned back on the way", &|a, _, _| a.ends.turned as f64, 2);
    row("  broken off in a fight", &|a, _, _| a.ends.broken as f64, 2);
    row("  called home", &|a, _, _| a.ends.called as f64, 2);
    row("where it waits moved, times a minute there", &|a, _, _| 60.0 * a.told_moves as f64 / a.told_s.max(1) as f64, 2);
    row("small threats at home, % of the time", &|a, _, s| 100.0 * a.small as f64 / s, 1);
    row("  s each, on average", &|a, _, _| a.small as f64 / a.small_times.max(1) as f64, 1);
    row("  army sent at them, %", &|a, _, _| 100.0 * a.small_sent / a.small.max(1) as f64, 1);
    row("raids", &|a, _, _| a.raids.len() as f64, 2);
    row("  that came to a base", &|a, _, _| a.raids.iter().filter(|r| r.there.is_some()).count() as f64, 2);
    row("  that killed a worker", &|a, _, _| a.raids.iter().filter(|r| r.workers > 0).count() as f64, 2);
    row("time raiding, %", &|a, _, s| 100.0 * a.raiding as f64 / s, 1);
    row("workers killed by raids", &|a, _, _| a.raids.iter().map(|r| r.workers).sum::<u32>() as f64, 1);
    row("army killed by raids, its worth", &|a, _, _| a.raids.iter().map(|r| r.killed).sum::<u64>() as f64, 0);
    row("army lost on raids, its worth", &|a, _, _| a.raids.iter().map(|r| r.lost).sum::<u64>() as f64, 0);
    row("workers killed before the last minute", &|_, b, _| b.workers_lost.len() as f64, 1);
    row("  of them in the first eight minutes", &|_, b, _| b.workers_lost.iter().filter(|&&t| t < 480).count() as f64, 1);
    row("army killed for each 100 lost", &|a, b, _| 100.0 * b.lost_worth as f64 / a.lost_worth.max(200) as f64, 0);
    row("map in sight, %", &|a, _, _| 100.0 * a.sees / a.looks.max(1) as f64, 1);
    row("enemy army known, %", &|a, _, _| 100.0 * a.knows_army / a.army_looks.max(1) as f64, 1);
    row("enemy buildings known, %", &|a, _, _| 100.0 * a.knows_buildings / a.looks.max(1) as f64, 1);
    row("enemy base seen in the last 30 s, %", &|a, _, s| 100.0 * a.watches / s, 1);
    row("enemy's first base first seen, s", &|a, _, s| a.eyes.found.map_or(s, |t| t as f64), 0);
    row("scouts out, on average", &|a, _, s| a.eyes.scouting as f64 / s, 2);
    row("  and standing watch", &|a, _, s| a.eyes.watching as f64 / s, 2);
    row("  lost", &|a, _, _| a.eyes.lost as f64, 1);
    row("  what they were worth", &|a, _, _| a.eyes.lost_worth as f64, 0);
    row("an enemy scout about its bases, % of the time", &|a, _, s| 100.0 * a.eyes.looked_over as f64 / s, 1);
    row("casts a minute", &|a, _, s| 60.0 * a.casts.values().map(|u| u.casts).sum::<u32>() as f64 / s, 1);
    row("casters' mana full, % of their time", &|a, _, _| 100.0 * a.full_s / a.caster_s.max(1.0), 1);
    row("places to make fighters idle, %", &|a, _, _| 100.0 * a.idle_slots[1] / a.slots[1].max(1.0), 1);
    row("places to make only workers idle, %", &|a, _, _| 100.0 * a.idle_slots[0] / a.slots[0].max(1.0), 1);
    for (i, name) in ["for want of supply", "for want of matter", "for want of energy alone", "by choice, with a unit of the army's to make", "by choice, with none"].into_iter().enumerate() {
        row(&format!("  {name}, %"), &|a, _, _| 100.0 * a.why[i] / a.slots[1].max(1.0), 1);
    }
    row("matter unspent, on average", &|a, _, s| a.banks[0] / s, 0);
    row("energy unspent, on average", &|a, _, s| a.banks[1] / s, 0);
    row("at 190 supply or more, s", &|a, _, _| a.full_supply as f64, 0);
    row("gathered a minute", &|a, _, _| a.gathered, 0);
    row("waited on supply, s", &|a, _, _| a.blocked, 0);
    for (n, at) in ["5", "10"].into_iter().enumerate() {
        row(&format!("at {at} minutes: main buildings"), &|a, _, _| a.halls[n] as f64, 2);
        row("  workers", &|a, _, _| a.workers[n] as f64, 1);
        row("  army's worth", &|a, _, _| a.army[n] as f64, 0);
    }
    row("cards it made any of", &|a, _, _| a.made.len() as f64, 1);
    let rarity = |a: &Side, picks: &[usize]| 100.0 * picks.iter().filter_map(|p| a.made.get(p)).sum::<u64>() as f64 / a.made.values().sum::<u64>().max(1) as f64;
    row("army made of rares, %", &|a, _, _| rarity(a, &[0, 6]), 1);
    row("army made of uncommons, %", &|a, _, _| rarity(a, &[1, 2, 7, 8]), 1);
    row("first rare, s", &|a, _, s| [0, 6].iter().filter_map(|p| a.first_made.get(p)).min().map_or(s, |&t| t as f64), 0);
    row("first uncommon, s", &|a, _, s| [1, 2, 7, 8].iter().filter_map(|p| a.first_made.get(p)).min().map_or(s, |&t| t as f64), 0);
    let made_strong: Vec<(&Played, usize)> = done.iter().filter(|m| !m.strong.is_empty()).filter_map(|m| Some((m, m.bots.iter().position(|&b| b == 0)?))).collect();
    if !made_strong.is_empty() {
        let share = |m: &Played, i: usize| 100.0 * m.strong.iter().filter_map(|n| m.sides[i].made.get(n)).sum::<u64>() as f64 / m.sides[i].made.values().sum::<u64>().max(1) as f64;
        // (Of two, the later: they're nothing much till there are both.)
        let since = |m: &Played, i: usize| m.strong.iter().map(|n| m.sides[i].first_made.get(n).copied()).max_by_key(|t| t.unwrap_or(u64::MAX)).flatten();
        let stands = |m: &Played, i: usize| 100.0 * m.strong.iter().filter_map(|n| m.sides[i].stood.get(n)).sum::<f64>() / m.sides[i].stood.values().sum::<f64>().max(1.0);
        let _ = writeln!(o, "\n{:<44}{:>10}{:>10}{:>10}{:>10}{:>10}{:>10}", "the card made strong, by its rarity", "sides", "won, %", "of made, %", "standing", "first, s", "never, %");
        for r in [Some(Rarity::Common), Some(Rarity::Uncommon), Some(Rarity::Rare), None] {
            let of: Vec<_> = made_strong.iter().filter(|(m, i)| r.is_none_or(|r| m.decks[*i].cards[m.strong[0]].rarity() == r)).collect();
            let col = |f: &dyn Fn(&Played, usize) -> f64| mean(&of.iter().map(|(m, i)| f(m, *i)).collect::<Vec<_>>());
            let _ = writeln!(
                o,
                "  {:<42}{:>10}{:>10.1}{:>10.1}{:>10.1}{:>10.0}{:>10.0}",
                r.map_or("all".to_string(), |r| format!("{r:?}")),
                of.len(),
                col(&|m, i| 100.0 * m.winner.map_or(0.5, |w| (w == i) as u32 as f64)),
                col(&share),
                // (Of the matches that lasted that long.)
                mean(&of.iter().filter(|(m, i)| !m.sides[*i].stood.is_empty()).map(|(m, i)| stands(m, *i)).collect::<Vec<_>>()),
                col(&|m, i| since(m, i).map_or(m.seconds as f64, |t| t as f64)),
                col(&|m, i| if since(m, i).is_none() { 100.0 } else { 0.0 }),
            );
        }
        if log {
            for (m, i) in &made_strong {
                let names: Vec<String> = m.strong.iter().map(|&n| m.decks[*i].cards[n].name().to_string()).collect();
                let _ = writeln!(o, "strong {} {} {}: {:.0}% of its army, from {}s, {}", m.pair, setup_name(&m.decks[*i]), names.join(" and "), share(m, *i), since(m, *i).map_or("never".into(), |t| t.to_string()), if m.winner == Some(*i) { "won" } else { "lost" });
            }
        }
    }
    // (Over all the matches together: each is a sum over another.)
    type Sum<'a> = &'a dyn Fn(&Eyes) -> f64;
    let mut pooled = |name: &str, f: Sum, per: Sum, digits: usize| {
        let _ = writeln!(
            o,
            "{name:<44}{}",
            columns
                .iter()
                .map(|c| {
                    let sum = |f: Sum| c.iter().map(|(a, _, _)| f(&a.eyes)).sum::<f64>();
                    let per = sum(per);
                    if per > 0.0 { format!("{:>10.digits$}", sum(f) / per) } else { format!("{:>10}", "none") }
                })
                .collect::<String>()
        );
    };
    // (Not the one it starts with.)
    let later = |e: &Eyes| e.halls.values().filter(|h| h.0 > 5).copied().collect::<Vec<_>>();
    let halls = |e: &Eyes, seen: bool| later(e).iter().filter(|h| h.1.is_some() == seen).count() as f64;
    pooled("enemy's new bases: first seen, s after begun", &|e| later(e).iter().filter_map(|h| Some((h.1? - h.0) as f64)).sum(), &|e| halls(e, true), 0);
    pooled("  never seen, %", &|e| 100.0 * halls(e, false), &|e| later(e).len() as f64, 1);
    pooled("attacks on its home, a match", &|e| e.hits as f64, &|_| 1.0, 1);
    pooled("  seen coming, s before", &|e| e.warned as f64, &|e| e.hits as f64, 1);
    pooled("  for less than 5 s, %", &|e| 100.0 * e.unwarned as f64, &|e| e.hits as f64, 0);
    pooled("  the army told 5 s before, %", &|e| 100.0 * e.told as f64, &|e| e.hits as f64, 0);
    pooled("enemy's hidden units by its army, s a match", &|e| e.hidden as f64, &|_| 1.0, 0);
    pooled("  detected, %", &|e| 100.0 * e.detected as f64, &|e| e.hidden as f64, 1);
    pooled("  the army has one that detects by it, %", &|e| 100.0 * e.with_army as f64, &|e| e.needs as f64, 0);
    for (c, b) in columns.iter().zip(&shown) {
        let (ended, all) = c.iter().fold((0.0, 0), |(n, all), (a, _, _)| (n + turned(a), all + a.ends.out));
        let won: Vec<f64> = done.iter().filter_map(|m| m.winner.filter(|&w| !twice || m.bots[w] == *b).map(|w| (m.seconds - m.sides[w].unsettled) as f64)).collect();
        let split: Vec<f64> = done.iter().filter_map(|m| m.winner.filter(|&w| !twice || m.bots[w] == *b).map(|w| m.sides[w].split as f64)).collect();
        let _ = writeln!(o, "{}: {:.0}% of its attacks ended by turning round; a match it won took {:.0} s more once settled, its army split for {:.0} s of it", bots[*b], 100.0 * ended / all.max(1) as f64, mean(&won), mean(&split));
    }
    if casts {
        for (c, b) in columns.iter().zip(&shown) {
            let mut all: BTreeMap<&str, Used> = BTreeMap::new();
            for (a, _, _) in c {
                for (k, u) in &a.casts {
                    let e = all.entry(k).or_default();
                    *e = Used { casts: e.casts + u.casts, wasted: e.wasted + u.wasted, caught: e.caught + u.caught, ready: e.ready + u.ready };
                }
            }
            let _ = writeln!(o, "\n{:<20}{:>14}{:>16}{:>12}{:>14}", bots[*b], "casts a match", "ready s a cast", "wasted, %", "caught a cast");
            for (k, u) in all {
                let n = u.casts.max(1) as f64;
                let caught = if u.caught > 0 { format!("{:.1}", u.caught as f64 / n) } else { String::new() };
                let _ = writeln!(o, "  {k:<18}{:>14.1}{:>16.1}{:>12.0}{caught:>14}", u.casts as f64 / c.len().max(1) as f64, u.ready as f64 / n, 100.0 * u.wasted as f64 / n);
            }
        }
    }
    if by_card {
        for m in done {
            for i in 0..2 {
                let s = &m.sides[i];
                let all = s.made.values().sum::<u64>().max(1);
                let cards: Vec<String> = m.decks[i].cards.iter().enumerate().map(|(n, c)| format!("{} {:.0}%{}", c.name(), 100.0 * s.made.get(&n).copied().unwrap_or(0) as f64 / all as f64, s.first_made.get(&n).map_or(String::new(), |t| format!(" from {t}s")))).collect();
                let _ = writeln!(o, "pair {} {} ({}, {}): {}", m.pair, bots[m.bots[i]], setup_name(&m.decks[i]), if m.winner == Some(i) { "won" } else { "lost" }, cards.join(", "));
            }
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card made too strong is so in the match itself, for the first bot's side and nobody
    /// else's, and nothing else of its deck is.
    #[test]
    fn a_card_made_strong_is_strong_in_the_match() {
        for (p, first) in [(0, 0), (0, 1), (5, 0), (5, 1)] {
            let (decks, map) = pair(p, 41, None, None);
            let setup = || setup_of(&decks, ["v5", "v5"], map, 41, 5);
            let plain = setup().game().unwrap();
            for what in ["damage", "health", "cost", "none"] {
                let strong = Strong { what: what.into(), by: 3.0 };
                let mut s = setup();
                let made = strong.make(&mut s, first, &decks[first], p, false);
                assert_eq!(made.len(), 1);
                let id = decks[first].cards[made[0]].id();
                let g = s.game().unwrap();
                let chosen = g.unit_kind_index(g.players[first].faction, &id).unwrap();
                for k in 0..g.units.len() {
                    let of = |g: &Game| [g.combat_kinds[k].attacks.first().map_or(0, |a| a.damage) as f64, g.combat_kinds[k].health as f64, g.units[k].cost.matter as f64];
                    let (now, was) = (of(&g), of(&plain));
                    for (i, name) in ["damage", "health", "cost"].into_iter().enumerate().filter(|&(i, _)| was[i] > 0.0) {
                        let by = if name == "cost" { was[i] / now[i] } else { now[i] / was[i] };
                        let want = if k == chosen && name == what { 3.0 } else { 1.0 };
                        assert!((by - want).abs() < 0.1, "{what} on {id}: {}'s {name} is {by} times what it was", g.world.kinds[k].id);
                    }
                }
            }
        }
    }
}
