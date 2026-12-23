//! The best army there is for a situation, by a slow search of mixes; and the bot's own choice.

use std::collections::{BTreeMap, BTreeSet};

use autorts_bot::intel::fights;
use autorts_bot::planner::{Composer, plan4, worth};
use autorts_sim::game::Game;

use super::field::{Army, Field, How, Mix};

/// The army a bot would make against this one, as a mix by worth: what `Composer` chooses, with
/// the casters its plan has go along with so much supply of army. `known` is the enemy's kinds
/// and what's known of each, by worth, and `size` what the enemy's whole army is worth. `up` is
/// the buildings it has (every one there is, by default), and `among` the units it may choose
/// from if that's not all. (Its `by_supply` is as it's been set: nought, by default.)
///
/// **This is the one place that asks the bot.** A chooser with another way of being asked is put
/// in here, with everything it needs asked the way `Builder::recompose` asks it.
pub fn chosen(f: &Field, composer: &mut Composer, known: &[(usize, f64)], size: u32, up: &BTreeSet<usize>) -> Option<Mix> {
    let g = &f.g;
    autorts_bot::fight::try_fights_at(5);
    if composer.mixes.is_some() {
        let mut seen: Vec<(usize, i64)> = known.iter().map(|&(k, w)| (k, w.round() as i64)).filter(|m| m.1 > 0).collect();
        seen.sort_by_key(|&(k, w)| (std::cmp::Reverse(w), k));
        let w = autorts_bot::planner::Wanted { seen, foe_worth: size as f64, by_supply: composer.by_supply, ..Default::default() };
        let from = composer.mixes.as_ref().map_or(0, |m| m.fought);
        let mut last = None;
        for _ in 0..2000 {
            last = composer.compose_mixes(g, &w, up);
            let m = composer.mixes.as_ref().unwrap();
            if m.rests() || (last.is_some() && m.fought - from >= TRIES.load(std::sync::atomic::Ordering::Relaxed)) {
                break;
            }
        }
        return Some(by_worth(f, &last?.army, &[]));
    }
    composer.enemy_worth = size;
    let theirs = g.player(3 - f.me).faction;
    composer.air_threat = (0..g.units.len()).any(|u| g.units[u].faction == theirs && g.world.kinds[u].flies() && fights(g, u));
    let mut mix: Vec<(usize, i64)> = known.iter().map(|&(k, w)| (k, w.round() as i64)).filter(|m| m.1 > 0).collect();
    mix.sort_by_key(|&(k, w)| (std::cmp::Reverse(w), k));
    // (It tries one fight a call, twice a second in a match.)
    let mut army = composer.compose(g, &mix, up, up);
    while army.is_none() && composer.pending {
        army = composer.compose(g, &mix, up, up);
    }
    Some(by_worth(f, &army?.army, &plan4(g, g.player(f.me).faction).support))
}

/// How many fights a chooser that never quite stops may try before it's asked for its answer.
pub static TRIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(40);
/// Whether it's bot v5x's chooser that's asked.
pub static ALT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A composer as bot v5's build layer has it.
pub fn composer(f: &Field) -> Composer {
    if ALT.load(std::sync::atomic::Ordering::Relaxed) {
        return Composer::by_mixes(&f.g, f.me);
    }
    let mut c = Composer::with(&f.g, f.me, true);
    c.even = true;
    c.mixed = true;
    c.asks_ahead = true;
    c
}

/// An army's shares by supply, as the build layer trains it, as shares of its worth, with one
/// caster for so much supply of it.
pub fn by_worth(f: &Field, army: &[(usize, u32)], support: &[(usize, u32)]) -> Mix {
    let g = &f.g;
    let shares: f64 = army.iter().map(|a| a.1 as f64).sum::<f64>().max(1.0);
    let mut out: Mix = army.iter().map(|&(k, s)| (k, s as f64 / shares / g.units[k].supply2.max(1) as f64 * worth(g, k) as f64)).collect();
    out.extend(support.iter().map(|&(k, per)| (k, worth(g, k) as f64 / (2 * per.max(1)) as f64)));
    whole(&out)
}

/// A mix with each kind once and shares that come to 1.
pub fn whole(mix: &Mix) -> Mix {
    let mut by: BTreeMap<usize, f64> = BTreeMap::new();
    for &(k, w) in mix.iter().filter(|m| m.1 > 0.0) {
        *by.entry(k).or_default() += w;
    }
    let sum: f64 = by.values().sum::<f64>().max(1e-9);
    by.into_iter().map(|(k, w)| (k, w / sum)).collect()
}

/// Part of one mix and the rest of another.
pub fn blend(a: &Mix, b: &Mix, of_b: f64) -> Mix {
    whole(&whole(a).iter().map(|&(k, w)| (k, w * (1.0 - of_b))).chain(whole(b).iter().map(|&(k, w)| (k, w * of_b))).collect())
}

/// How much of a mix would have to be something else to be the other: from 0 to 1.
pub fn apart(a: &Mix, b: &Mix) -> f64 {
    let (a, b): (BTreeMap<usize, f64>, BTreeMap<usize, f64>) = (whole(a).into_iter().collect(), whole(b).into_iter().collect());
    let kinds: BTreeSet<usize> = a.keys().chain(b.keys()).copied().collect();
    kinds.iter().map(|k| (a.get(k).unwrap_or(&0.0) - b.get(k).unwrap_or(&0.0)).abs()).sum::<f64>() / 2.0
}

pub fn share_of(mix: &Mix, kinds: &[usize]) -> f64 {
    whole(mix).iter().filter(|m| kinds.contains(&m.0)).map(|m| m.1).sum()
}

/// Mixes tried against one army for one amount of money, each on as many layouts as it's been
/// worth finding out about. Two mixes are always compared over the same layouts.
pub struct Tries<'a> {
    pub f: &'a Field,
    pub foe: &'a Army,
    pub how: How,
    /// The first of its layouts: searching and judging have their own, so that a mix that was
    /// lucky while it was looked for isn't lucky again.
    pub from: u64,
    done: BTreeMap<Army, Vec<f64>>,
    pub fights: usize,
}

impl<'a> Tries<'a> {
    pub fn new(f: &'a Field, foe: &'a Army, how: How, from: u64) -> Tries<'a> {
        Tries { f, foe, how, from, done: BTreeMap::new(), fights: 0 }
    }

    /// The money each side has: what the enemy's army came to, in all.
    pub fn budget(&self) -> u32 {
        (self.f.worth(self.foe) as f64 / self.how.share).round() as u32
    }

    /// What a mix is worth, over so many layouts.
    pub fn value(&mut self, mix: &Mix, layouts: usize) -> f64 {
        let army = self.f.counts(mix, self.budget());
        let had = self.done.entry(army.clone()).or_default();
        while had.len() < layouts {
            had.push(self.f.fight(&army, self.foe, self.from + had.len() as u64, &self.how).value());
            self.fights += 1;
        }
        had[..layouts].iter().sum::<f64>() / layouts.max(1) as f64
    }
}

/// What a search found.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub best: Mix,
    /// The best of one kind alone.
    pub alone: Mix,
    /// The two that together most outdid the better of them alone, over fresh layouts, and by
    /// how much.
    pub pair: Mix,
    pub gain: f64,
    pub fights: usize,
}

/// How thorough a search is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effort {
    /// Every two kinds, at three shares: some five hundred fights.
    All,
    /// The same with only the likeliest seven kinds' pairs, and those that were made too strong:
    /// some three hundred.
    Likely,
    /// The likeliest seven's pairs half and half, and less of everything after: some hundred.
    Quick,
    /// Each kind alone and the likeliest four's pairs, a look more at the best three of all, and
    /// one round of moving money about: some forty-five.
    Less,
    /// The same without the moving about: some twenty-five.
    Least,
    /// Each kind alone and then beside the best of them, for two fifths of the money, and a look
    /// more at the best three of all: some twenty-five.
    Beside,
    /// Each kind alone, once.
    Alone,
}

/// The best mix of these kinds there is: each kind alone, two of them together, and then from the
/// best of those by moving money about while it helps. `also` are mixes to be tried as they are:
/// the search never does worse than they do.
pub fn search(f: &Field, foe: &Army, how: How, kinds: &[usize], also: &[Mix], effort: Effort) -> Found {
    let slow = matches!(effort, Effort::All | Effort::Likely);
    let mut t = Tries::new(f, foe, how, 1000);
    if matches!(effort, Effort::Less | Effort::Least | Effort::Beside | Effort::Alone) {
        return little(&mut t, kinds, effort);
    }
    let mut alone: Vec<(f64, usize)> = kinds.iter().map(|&k| (t.value(&vec![(k, 1.0)], if slow { 2 } else { 1 }), k)).collect();
    alone.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut all: Vec<(f64, Mix)> = alone.iter().map(|&(_, k)| (t.value(&vec![(k, 1.0)], 1), vec![(k, 1.0)])).collect();
    let of: Vec<usize> = alone.iter().enumerate().filter(|(i, a)| effort == Effort::All || *i < 7 || f.strong.contains(&a.1)).map(|(_, a)| a.1).collect();
    let mut pairs: Vec<(f64, Mix)> = Vec::new();
    for (i, &a) in of.iter().enumerate() {
        for &b in &of[i + 1..] {
            for share in if slow { &[0.5, 0.2, 0.8][..] } else { &[0.5] } {
                let m = whole(&vec![(a, 1.0 - share), (b, *share)]);
                let v = t.value(&m, 1);
                pairs.push((v, m.clone()));
                all.push((v, m));
            }
        }
    }
    all.extend(also.iter().filter(|m| !m.is_empty()).map(|m| (2.0, whole(m))));
    // The likeliest, over more and more layouts.
    let sift = |t: &mut Tries, all: &mut Vec<(f64, Mix)>, keep: usize, layouts: usize| {
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.dedup_by(|a, b| a.1 == b.1);
        all.truncate(keep);
        for m in all.iter_mut() {
            m.0 = t.value(&m.1, layouts);
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
    };
    sift(&mut t, &mut all, if slow { 14 } else { 5 }, 3);
    if slow {
        sift(&mut t, &mut all, 6, 6);
    }
    let sure = if slow { 6 } else { 3 };
    let mut ends: Vec<(f64, Mix)> = all.clone();
    for (_, from) in all.iter().take(if slow { 2 } else { 1 }) {
        let mut now = from.clone();
        for step in if slow { &[0.3, 0.15][..] } else { &[0.3] } {
            for _ in 0..if slow { 4 } else { 2 } {
                let mut next: Vec<(f64, Mix)> = kinds.iter().map(|&k| blend(&now, &vec![(k, 1.0)], *step)).map(|m| (0.0, m)).collect();
                if now.len() > 1 {
                    next.extend(now.iter().map(|&(k, _)| (0.0, whole(&now.iter().copied().filter(|m| m.0 != k).collect()))));
                }
                let screen = if slow { 2 } else { 1 };
                for m in next.iter_mut() {
                    m.0 = t.value(&m.1, screen);
                }
                sift(&mut t, &mut next, 3, sure);
                let was = t.value(&now, sure);
                match next.first() {
                    Some((v, m)) if *v > was + 0.015 => now = m.clone(),
                    _ => break,
                }
            }
        }
        ends.push((t.value(&now, sure), now));
    }
    sift(&mut t, &mut ends, if slow { 5 } else { 2 }, if slow { 14 } else { 5 });
    let mut found = Found { best: ends.first().map_or(Vec::new(), |e| e.1.clone()), alone: vec![(alone[0].1, 1.0)], ..Found::default() };
    if slow {
        // The pair that most outdoes both of its two: the likeliest dozen by the search's
        // fights, and the best of them by fresh ones.
        let single: BTreeMap<usize, f64> = alone.iter().map(|&(_, k)| (k, t.value(&vec![(k, 1.0)], 2))).collect();
        let over = |v: f64, m: &Mix| v - m.iter().map(|x| single[&x.0]).fold(f64::MIN, f64::max);
        let mut by: Vec<(f64, Mix)> = pairs.into_iter().map(|(v, m)| (over(v, &m), m)).collect();
        by.sort_by(|a, b| b.0.total_cmp(&a.0));
        by.truncate(8);
        for m in by.iter_mut() {
            m.0 = over(t.value(&m.1, 4), &m.1);
        }
        by.sort_by(|a, b| b.0.total_cmp(&a.0));
        if let Some((_, m)) = by.first() {
            let mut fresh = Tries::new(f, foe, how, 2000);
            let both = fresh.value(m, 8);
            found.gain = both - m.iter().map(|x| fresh.value(&vec![(x.0, 1.0)], 8)).fold(f64::MIN, f64::max);
            found.pair = m.clone();
            t.fights += fresh.fights;
        }
    }
    found.fights = t.fights;
    found
}

/// The plainest searches, for few fights.
fn little(t: &mut Tries, kinds: &[usize], effort: Effort) -> Found {
    let best_first = |all: &mut Vec<(f64, Mix)>| all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut all: Vec<(f64, Mix)> = kinds.iter().map(|&k| vec![(k, 1.0)]).map(|m| (t.value(&m, 1), m)).collect();
    best_first(&mut all);
    let alone = all[0].1.clone();
    if effort != Effort::Alone {
        let four: Vec<Mix> = all.iter().take(4).map(|m| m.1.clone()).collect();
        let with: Vec<Mix> = if effort == Effort::Beside {
            all[1..].iter().map(|m| blend(&alone, &m.1, 0.4)).collect()
        } else {
            four.iter().enumerate().flat_map(|(i, a)| four[i + 1..].iter().map(move |b| blend(a, b, 0.5))).collect()
        };
        all.extend(with.into_iter().map(|m| (t.value(&m, 1), m)).collect::<Vec<_>>());
        let again = |t: &mut Tries, all: &mut Vec<(f64, Mix)>| {
            best_first(all);
            all.truncate(3);
            all.iter_mut().for_each(|m| m.0 = t.value(&m.1, 3));
            best_first(all);
        };
        again(t, &mut all);
        if effort == Effort::Less {
            let from = all[0].1.clone();
            all.extend(kinds.iter().map(|&k| blend(&from, &vec![(k, 1.0)], 0.3)).map(|m| (t.value(&m, 1), m)).collect::<Vec<_>>());
            // (One look at a new one and three at the old: what's new has to be the best by its one
            // look to be looked at again.)
            again(t, &mut all);
        }
    }
    Found { best: all[0].1.clone(), alone, fights: t.fights, ..Found::default() }
}

/// Every building kind of a side's faction.
pub fn all_up(g: &Game, player: u8) -> BTreeSet<usize> {
    let faction = g.player(player).faction;
    (0..g.building_kinds.len()).filter(|&b| g.building_kinds[b].faction == faction).collect()
}
