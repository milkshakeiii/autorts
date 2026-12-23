//! `tools armylab`: is the army the bot chooses a good one? It asks the bot's own `Composer`
//! what it would make in situations out of real matches, tries that army in practice fights at
//! equal cost against the enemy's, and sets it beside the best there is, found by a long search
//! of mixes. It plays no matches (but to find its situations, once), so a change to the chooser
//! has its verdict in a few minutes; whether what's chosen is what's then made is for `follow`
//! and for `tools drafts` to say.
//!
//! What a fight is worth is the share of the enemy's army killed less the share of the bot's own
//! lost: 1 is all of theirs for nothing, 0 is even, both by what the units cost. The error beside
//! a mean is worked out over the pairs of decks, since the situations out of one match are
//! much alike.
//!
//! What it said of bot v5's chooser on 2026-12-22, over 100 situations: +0.23 where the best there is
//! is +0.54, and the best of one kind alone +0.30. How much of each kind it takes is no better than
//! as much of each; the best mix of the kinds it took is +0.39. A search of 38 fights, two kinds
//! together among them, gets +0.46. And an answer to the enemy's army as it was a minute ago has
//! lost a tenth of an army by the time (`stale`).
//!
//! A chooser that's asked in another way is put in at `search::chosen`, the one place that asks.
//!
//!     tools armylab [judge]     the bot's choice beside the best there is, at three sizes. Say
//!                               `--save FILE` with the old chooser and `--against FILE` with the
//!                               new one, for the difference with its own, smaller, error.
//!     tools armylab blind       the same with one thing made far too strong for its price in the
//!                               bot's deck: how much of the army it makes becomes that, how much
//!                               of the best army does, and what the difference costs.
//!     tools armylab pairs       the pairs in real decks that most outdo both of their two alone,
//!                               and how much of the bot's army they are.
//!     tools armylab grow        how the best army for one size does at the others; with `--waves 2`,
//!                               how the best for one fight does in two in a row, and the other way.
//!     tools armylab parts       which part of the choice is wrong: the kinds, or how much of each.
//!     tools armylab efforts     what the plainest searches get for some 12, 25, 45 and 100 fights: what a
//!                               chooser with little time has to beat.
//!     tools armylab times       how long the bot's trials take, by size and by what's in them.
//!     tools armylab follow      matches of v5 with itself: from the plan to the army standing,
//!                               each at equal cost against the enemy's, and where the loss is.
//!     tools armylab stale       in the same matches, what the best answer to the enemy's army of a
//!                               minute or two ago is worth against the one it has by now.
//!     tools armylab along       bot v5x's chooser run along the same matches, a second at a time, on
//!                               what one side knew and had: what its plan is worth all the way, and
//!                               not only when it's asked afresh. (With `--trials 1`, or it's v5's.)
//!     tools armylab check       the lab's fights beside `fight::Trial`'s, which the bot tries.
//!
//!   --sizes 1200,2400,4800  what each army is worth (blind: 2400 alone)
//!   --n 100         how many situations (blind: 40)
//!   --only A,B      blind, grow, efforts: only these made strong (`blind --list` says what there is)
//!   --knows seen    the bot is told what it had seen of the enemy's army in the match, where by
//!                   default it's told all of it
//!   --tech real     the bot may choose only among the units it could make at that moment, where by
//!                   default everything's up. (The best there is is still out of everything.)
//!   --waves 2 [--share 0.75] [--rest 15]  the enemy comes twice, each time with an army worth so
//!                   much of the bot's, so many seconds between: what lasts counts for more
//!   --share 1.5     (by itself) one fight, against half as much again: the best armies win so clearly
//!                   at equal cost that there's little room above them
//!   --full-mana     everybody's mana is full to begin with
//!   --trials 60     ask bot v5x's chooser, with so many trials for each choice, and not bot v5's
//!   --layouts 8     how many ways each is drawn up to be judged
//!   --seed 44 --pairs 24  the matches the situations are out of (follow, stale: seeds 60 to 63, 12
//!                   pairs of each)
//!   --bots v5,v5    follow, stale: who plays those matches. The first one's side is followed, which
//!                   is player 1 in one pair and player 2 in the next.
//!   --threads 8     never more than that on a shared machine
//!   --dir target/armylab  where the situations and the best armies found are kept. They're found
//!                   once (some twenty minutes for a hundred situations at three sizes, and then a
//!                   verdict takes one) and used again for as long as the two decks' data is what it
//!                   was; anything else is looked for anew.
//!   --log           a line for every situation

mod field;
mod matches;
mod search;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use autorts_bot::fight::{Side, SimUnit, Trial, try_fights_at, waits};
use autorts_bot::planner::{efficiency_even, worth};
use autorts_sim::terrain::{Pos, TILE};

use field::{Army, BOOSTS, Field, How, Mix, ONCE};
use search::{Effort, Found, Tries, all_up, chosen, composer, search, share_of, whole};

/// A moment of a match: what the enemy's army was, and what the bot had and knew.
#[derive(Clone, Debug, PartialEq)]
pub struct Situation {
    seed: u64,
    pair: usize,
    me: u8,
    minute: u32,
    /// Unit kinds by their names and how many: the enemy's, those of them the bot knew of, and
    /// its own.
    theirs: Vec<(String, f64)>,
    known: Vec<(String, f64)>,
    mine: Vec<(String, f64)>,
    /// The buildings it had up.
    built: Vec<String>,
}

fn say_names(v: &[(String, f64)]) -> String {
    v.iter().map(|(k, n)| format!("{k}:{}", (n * 1000.0).round() / 1000.0)).collect::<Vec<_>>().join(",")
}

fn read_names(s: &str) -> Vec<(String, f64)> {
    s.split(',').filter_map(|p| p.trim().split_once(':')).filter_map(|(k, n)| Some((k.to_string(), n.parse().ok()?))).collect()
}

impl Situation {
    fn line(&self) -> String {
        format!("{} {} {} {} | {} | {} | {} | {}", self.seed, self.pair, self.me, self.minute, say_names(&self.theirs), say_names(&self.known), say_names(&self.mine), self.built.join(","))
    }

    fn read(line: &str) -> Option<Situation> {
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        let [at, theirs, known, mine, built] = parts[..] else { return None };
        let n: Vec<u64> = at.split(' ').filter_map(|x| x.parse().ok()).collect();
        let [seed, pair, me, minute] = n[..] else { return None };
        Some(Situation { seed, pair: pair as usize, me: me as u8, minute: minute as u32, theirs: read_names(theirs), known: read_names(known), mine: read_names(mine), built: built.split(',').filter(|b| !b.is_empty()).map(String::from).collect() })
    }

    fn says(&self) -> String {
        format!("seed {} pair {} player {} at {}:00", self.seed, self.pair, self.me, self.minute)
    }
}

pub struct Args {
    sizes: Vec<u32>,
    n: usize,
    only: Vec<String>,
    knows_all: bool,
    tech_all: bool,
    how: How,
    layouts: usize,
    seed: u64,
    pairs: usize,
    /// Who plays the matches of `follow` and `stale`. The first one's side is what's followed.
    bots: [String; 2],
    threads: usize,
    dir: PathBuf,
    log: bool,
    save: Option<PathBuf>,
    against: Option<PathBuf>,
}

/// Each of these worked out, a few at once, in order.
fn each<T: Sync, R: Send>(threads: usize, items: &[T], work: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<BTreeMap<usize, R>> = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                while let Some((i, item)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, items.get(i)?))) {
                    let r = work(i, item);
                    done.lock().unwrap().insert(i, r);
                }
            });
        }
    });
    done.into_inner().unwrap().into_values().collect()
}

/// A mean and its error, over the groups its numbers come in.
fn stat(v: &[(usize, f64)]) -> (f64, f64) {
    let mut by: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for &(k, x) in v {
        by.entry(k).or_default().push(x);
    }
    let mean = v.iter().map(|x| x.1).sum::<f64>() / v.len().max(1) as f64;
    let n = by.len().max(2) as f64;
    // (Each group counts for as much as it has in it.)
    let each = v.len().max(1) as f64 / by.len().max(1) as f64;
    let spread: f64 = by.values().map(|g| ((g.iter().sum::<f64>() - mean * g.len() as f64) / each).powi(2)).sum();
    (mean, (spread / (n - 1.0) / n).sqrt())
}

fn shown((mean, error): (f64, f64)) -> String {
    format!("{mean:+.3} +-{error:.3}")
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

fn says_mix(f: &Field, m: &Mix) -> String {
    let mut m = whole(m);
    m.sort_by(|a, b| b.1.total_cmp(&a.1));
    m.iter().map(|&(k, w)| format!("{} {:.0}%{}", f.id(k), 100.0 * w, if f.strong.contains(&k) { "*" } else { "" })).collect::<Vec<_>>().join(", ")
}

/// The enemy's army against one of ours of a size: the same shares of the money, and of that as
/// much as it comes with each time.
fn foe(f: &Field, s: &Situation, size: u32, how: How) -> Army {
    let them: Mix = f.named(3 - s.me, &s.theirs).into_iter().map(|(k, n)| (k, n * worth(&f.g, k) as f64)).collect();
    f.counts(&them, (size as f64 * how.share) as u32)
}

/// The situations to go through: out of the file, or out of matches if there's none yet.
fn situations(a: &Args) -> Vec<Situation> {
    let file = a.dir.join(format!("situations-{}-{}.txt", a.seed, a.pairs));
    let mut all: Vec<Situation> = std::fs::read_to_string(&file).unwrap_or_default().lines().filter_map(Situation::read).collect();
    if all.is_empty() {
        let started = Instant::now();
        all = matches::record(a.threads, a.seed, a.pairs, &[5, 8, 12]);
        let text: String = all.iter().map(|s| s.line() + "\n").collect();
        std::fs::create_dir_all(&a.dir).and_then(|_| std::fs::write(&file, text)).expect("the situations' file");
        println!("{} situations out of {} matches, kept in {} ({:.0} s)", all.len(), a.pairs, file.display(), started.elapsed().as_secs_f64());
    }
    // (In an order of their own, always the same, so that the first few are of all kinds.)
    let mut rng = autorts_sim::rng::Rng::new(77);
    for i in (1..all.len()).rev() {
        all.swap(i, rng.below(i as u64 + 1) as usize);
    }
    all.truncate(a.n);
    all
}

/// What a situation's called with nothing made too strong in it.
const PLAIN: &str = "";

/// The best armies found so far, kept in a file from one run to the next.
struct Marks {
    file: PathBuf,
    known: Mutex<BTreeMap<String, String>>,
}

impl Marks {
    fn open(a: &Args) -> Marks {
        let file = a.dir.join("marks.txt");
        let known = std::fs::read_to_string(&file).unwrap_or_default().lines().filter_map(|l| l.split_once(" = ").map(|(k, v)| (k.to_string(), v.to_string()))).collect();
        Marks { file, known: Mutex::new(known) }
    }

    /// The best army in a situation, looked for if it hasn't been. `also` are mixes to try as
    /// well while looking.
    fn best(&self, f: &Field, s: &Situation, what: &str, n: usize, size: u32, how: How, also: &[Mix]) -> Found {
        let theirs = foe(f, s, size, how);
        // (What the two decks' units are, so an old answer isn't taken for a changed deck's.)
        let mut print = 0xcbf2_9ce4_8422_2325u64;
        for p in [s.me, 3 - s.me] {
            for b in f.g.factions[f.g.player(p).faction].to_toml().bytes() {
                print = (print ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
        let army: Vec<String> = theirs.iter().map(|&(k, n)| format!("{}:{n}", f.id(k))).collect();
        let waves = if how == ONCE { String::new() } else { format!(" {how:?}").replace(' ', "") };
        let key = format!("{} {} {} {} {what}/{n} {size}{waves} {print:x} {}", s.seed, s.pair, s.me, s.minute, army.join(","));
        let had = self.known.lock().unwrap().get(&key).cloned();
        let mix = |t: &str| f.named(s.me, &read_names(t));
        if let Some(line) = had
            && let [best, alone, pair, gain, fights] = line.split(" | ").collect::<Vec<_>>()[..]
        {
            return Found { best: mix(best), alone: mix(alone), pair: mix(pair), gain: gain.parse().unwrap_or(0.0), fights: fights.parse().unwrap_or(0) };
        }
        let found = search(f, &theirs, how, &f.kinds, also, if what == PLAIN { Effort::All } else { Effort::Likely });
        let say = |m: &Mix| say_names(&m.iter().map(|&(k, w)| (f.id(k).to_string(), w)).collect::<Vec<_>>());
        let line = format!("{} | {} | {} | {:.4} | {}", say(&found.best), say(&found.alone), say(&found.pair), found.gain, found.fights);
        let mut known = self.known.lock().unwrap();
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&self.file).expect("the best armies' file");
        let _ = writeln!(file, "{key} = {line}");
        known.insert(key, line);
        found
    }
}

/// What the bot is told, by worth; and what it may choose from.
fn told(f: &Field, s: &Situation, a: &Args) -> Mix {
    let names = if a.knows_all || s.known.is_empty() { &s.theirs } else { &s.known };
    f.named(3 - s.me, names).into_iter().map(|(k, n)| (k, n * worth(&f.g, k) as f64)).collect()
}

/// The units it could make with these buildings up.
fn makeable(f: &Field, built: &std::collections::BTreeSet<usize>) -> Vec<usize> {
    let g = &f.g;
    let up = |r: usize| built.iter().any(|&b| g.building_kinds[b].counts_as.contains(&r));
    let trained = |k: usize| g.units[k].requires.iter().all(|&r| up(r)) && built.iter().any(|&b| g.building_kinds[b].trains.contains(&k));
    f.kinds.iter().copied().filter(|&k| autorts_bot::planner::made_from(g, k).map_or_else(|| trained(k), |from| trained(from) && g.units[k].requires.iter().all(|&r| up(r)))).collect()
}

/// The bot's army for a situation at a size, or what it makes with nothing to go by if it can't
/// say.
fn asked(f: &Field, s: &Situation, a: &Args, c: &mut autorts_bot::planner::Composer, size: u32) -> Mix {
    let mut up = all_up(&f.g, s.me);
    if !a.tech_all {
        up.retain(|&b| s.built.contains(&f.g.building_kinds[b].id));
        c.among = Some(makeable(f, &up).into_iter().collect());
    }
    chosen(f, c, &told(f, s, a), size, &up).unwrap_or_else(|| {
        let plan = autorts_bot::planner::plan4(&f.g, f.g.player(s.me).faction);
        search::by_worth(f, &plan.army, &plan.support)
    })
}

fn judge(a: &Args) -> String {
    let all = situations(a);
    let marks = Marks::open(a);
    let started = Instant::now();
    let rows = ["the bot's choice", "best there is", "best of one kind alone", "all its units alike", "the army it had"];
    let looked = Mutex::new((0usize, 0.0f64));
    let (asked0, _, _) = waits();
    let results: Vec<Vec<(u32, [f64; 5], f64, String)>> = each(a.threads, &all, |_, s| {
        let f = Field::new(s, PLAIN, 0);
        let mut c = composer(&f);
        a.sizes
            .iter()
            .map(|&size| {
                let theirs = foe(&f, s, size, a.how);
                let from = Instant::now();
                let mix = asked(&f, s, a, &mut c, size);
                looked.lock().unwrap().1 += from.elapsed().as_secs_f64();
                let found = marks.best(&f, s, PLAIN, 0, size, a.how, std::slice::from_ref(&mix));
                looked.lock().unwrap().0 += found.fights;
                let mut t = Tries::new(&f, &theirs, a.how, 0);
                let had: Mix = f.named(s.me, &s.mine).into_iter().map(|(k, n)| (k, n * worth(&f.g, k) as f64)).collect();
                let even: Mix = f.kinds.iter().map(|&k| (k, 1.0)).collect();
                let v = [&mix, &found.best, &found.alone, &even, &had].map(|m| if m.is_empty() { f64::NAN } else { t.value(m, a.layouts) });
                let line = format!("{} {size}: bot {:+.2} best {:+.2} | {} | bot: {} | best: {}", s.says(), v[0], v[1], says_mix(&f, &told(&f, s, a)), says_mix(&f, &mix), says_mix(&f, &found.best));
                (size, v, search::apart(&mix, &found.best), line)
            })
            .collect()
    });
    let mut o = String::new();
    if a.log {
        for r in results.iter().flatten() {
            let _ = writeln!(o, "{}", r.3);
        }
    }
    let of = |i: usize, size: Option<u32>| -> Vec<(usize, f64)> { results.iter().zip(&all).flat_map(|(r, s)| r.iter().filter(move |x| size.is_none_or(|z| x.0 == z)).map(move |x| (s.pair, x.1[i]))).filter(|x| x.1.is_finite()).collect() };
    let less = |x: Vec<(usize, f64)>, y: Vec<(usize, f64)>| -> Vec<(usize, f64)> { x.iter().zip(&y).map(|(a, b)| (a.0, a.1 - b.1)).collect() };
    let _ = writeln!(o, "{} situations, share killed less share lost at equal cost", all.len());
    let _ = writeln!(o, "{:<28}{}{:>18}", "", a.sizes.iter().map(|z| format!("{z:>18}")).collect::<String>(), "all");
    let cells = |f: &dyn Fn(Option<u32>) -> String| a.sizes.iter().map(|&z| Some(z)).chain([None]).map(|z| format!("{:>18}", f(z))).collect::<String>();
    for (i, name) in rows.iter().enumerate() {
        let _ = writeln!(o, "{name:<28}{}", cells(&|z| shown(stat(&of(i, z)))));
    }
    let _ = writeln!(o, "{:<28}{}", "short of the best by", cells(&|z| shown(stat(&less(of(1, z), of(0, z))))));
    let _ = writeln!(o, "{:<28}{}", "  over a tenth short, %", cells(&|z| { let v = less(of(1, z), of(0, z)); format!("{:.0}", 100.0 * v.iter().filter(|x| x.1 > 0.1).count() as f64 / v.len().max(1) as f64) }));
    let _ = writeln!(o, "{:<28}{}", "  of it another kind, %", cells(&|z| format!("{:.0}", 100.0 * mean(&results.iter().flatten().filter(|r| z.is_none_or(|z| r.0 == z)).map(|r| r.2).collect::<Vec<_>>()))));
    for m in [5, 8, 12] {
        let v: Vec<(usize, f64)> = results.iter().zip(&all).filter(|(_, s)| s.minute == m).flat_map(|(r, s)| r.iter().map(move |x| (s.pair, x.1[1] - x.1[0]))).collect();
        let _ = writeln!(o, "  at {m} minutes short by      {} over {}", shown(stat(&v)), v.len());
    }
    let asks = (all.len() * a.sizes.len()).max(1) as f64;
    let l = looked.lock().unwrap();
    let _ = writeln!(o, "the bot's choice: {:.0} trials and {:.2} s of a core each; the best: {:.0} fights each", (waits().0 - asked0) as f64 / asks, l.1 / asks, l.0 as f64 / asks);
    let lines: Vec<(String, f64)> = results.iter().zip(&all).flat_map(|(r, s)| r.iter().map(|x| (format!("{} {} {} {} {}", s.seed, s.pair, s.me, s.minute, x.0), x.1[0])).collect::<Vec<_>>()).collect();
    if let Some(file) = &a.save {
        std::fs::write(file, lines.iter().map(|(k, v)| format!("{k} = {v}\n")).collect::<String>()).expect("the file to save to");
    }
    if let Some(file) = &a.against {
        let old: BTreeMap<String, f64> = std::fs::read_to_string(file).expect("the file to compare with").lines().filter_map(|l| l.split_once(" = ").and_then(|(k, v)| Some((k.to_string(), v.parse().ok()?)))).collect();
        for z in a.sizes.iter().map(|&z| Some(z)).chain([None]) {
            let v: Vec<(usize, f64)> = lines.iter().filter(|l| z.is_none_or(|z| l.0.ends_with(&format!(" {z}")))).filter_map(|(k, v)| Some((k.split(' ').nth(1)?.parse().ok()?, v - old.get(k)?))).collect();
            let _ = writeln!(o, "better than {} by {} {}", file.display(), shown(stat(&v)), z.map_or("in all".to_string(), |z| format!("at {z}")));
        }
    }
    let _ = writeln!(o, "({:.0} s)", started.elapsed().as_secs_f64());
    o
}

fn blind(a: &Args) -> String {
    let all = situations(a);
    let marks = Marks::open(a);
    let mut o = String::new();
    let _ = writeln!(o, "{:<10}{:>5}{:>5}{:>22}{:>12}{:>12}{:>17}{:>17}{:>17}{:>17}{:>17}", "", "size", "n", "alone, best other", "of bot's, %", "of best, %", "bot's choice", "best there is", "short by", "without it, best", "without it, bot");
    for (what, about) in BOOSTS {
        if !a.only.is_empty() && !a.only.iter().any(|x| x == what) {
            continue;
        }
        for &size in &a.sizes {
            let started = Instant::now();
            let results: Vec<Option<(usize, [f64; 8], String)>> = each(a.threads, &all, |n, s| {
                let f = Field::new(s, what, n);
                if f.strong.is_empty() {
                    return None;
                }
                let theirs = foe(&f, s, size, a.how);
                let mix = asked(&f, s, a, &mut composer(&f), size);
                // (With nothing made strong it's the best that `judge` measures by.)
                let (key, n) = if what == "none" { (PLAIN, 0) } else { (what, n) };
                let found = marks.best(&f, s, key, n, size, a.how, std::slice::from_ref(&mix));
                let mut t = Tries::new(&f, &theirs, a.how, 0);
                let mut alone = |k: usize| t.value(&vec![(k, 1.0)], 4);
                let strong = f.strong.iter().map(|&k| alone(k)).fold(f64::MIN, f64::max);
                let other = f.kinds.iter().filter(|k| !f.strong.contains(k)).map(|&k| alone(k)).fold(f64::MIN, f64::max);
                let v = [t.value(&mix, a.layouts), t.value(&found.best, a.layouts)];
                // The same situation with nothing made strong.
                let (plain_bot, plain_best) = {
                    let f = Field::new(s, PLAIN, 0);
                    let mix = asked(&f, s, a, &mut composer(&f), size);
                    let found = marks.best(&f, s, PLAIN, 0, size, a.how, std::slice::from_ref(&mix));
                    let theirs = foe(&f, s, size, a.how);
                    let mut t = Tries::new(&f, &theirs, a.how, 0);
                    (t.value(&mix, a.layouts), t.value(&found.best, a.layouts))
                };
                let line = format!("{what} {} {size}: {} | bot {:+.2}: {} | best {:+.2}: {}", s.says(), f.strong.iter().map(|&k| f.id(k)).collect::<Vec<_>>().join(" and "), v[0], says_mix(&f, &mix), v[1], says_mix(&f, &found.best));
                Some((s.pair, [strong, other, 100.0 * share_of(&mix, &f.strong), 100.0 * share_of(&found.best, &f.strong), v[0], v[1], plain_best, plain_bot], line))
            });
            let done: Vec<_> = results.into_iter().flatten().collect();
            let of = |g: &dyn Fn(&[f64; 8]) -> f64| -> (f64, f64) { stat(&done.iter().map(|r| (r.0, g(&r.1))).collect::<Vec<_>>()) };
            if a.log {
                for r in &done {
                    let _ = writeln!(o, "{}", r.2);
                }
            }
            let line = format!(
                "{what:<10}{size:>5}{:>5}{:>22}{:>12}{:>12}{:>17}{:>17}{:>17}{:>17}{:>17}",
                done.len(),
                format!("{:+.2}, {:+.2}", of(&|v| v[0]).0, of(&|v| v[1]).0),
                format!("{:.0} +-{:.0}", of(&|v| v[2]).0, of(&|v| v[2]).1),
                format!("{:.0} +-{:.0}", of(&|v| v[3]).0, of(&|v| v[3]).1),
                shown(of(&|v| v[4])),
                shown(of(&|v| v[5])),
                shown(of(&|v| v[5] - v[4])),
                shown(of(&|v| v[6])),
                shown(of(&|v| v[7])),
            );
            println!("{line}   {about} ({:.0} s)", started.elapsed().as_secs_f64());
            let _ = writeln!(o, "{line}");
        }
    }
    o
}

/// The pairs in the decks as they are that most outdo both of their two alone.
fn pairs(a: &Args) -> String {
    let all = situations(a);
    let marks = Marks::open(a);
    let mut o = String::new();
    for &size in &a.sizes {
        let mut results: Vec<(f64, usize, [f64; 6], String)> = each(a.threads, &all, |_, s| {
            let f = Field::new(s, PLAIN, 0);
            let theirs = foe(&f, s, size, a.how);
            let mix = asked(&f, s, a, &mut composer(&f), size);
            let found = marks.best(&f, s, PLAIN, 0, size, a.how, std::slice::from_ref(&mix));
            let both: Vec<usize> = found.pair.iter().map(|m| m.0).collect();
            let mut t = Tries::new(&f, &theirs, a.how, 0);
            // (Both a tenth of the army or more: whether the pair's in it as a pair.)
            let has = |m: &Mix| both.iter().all(|&k| share_of(m, &[k]) >= 0.1) as u32 as f64;
            let v = [t.value(&found.pair, a.layouts), t.value(&mix, a.layouts), t.value(&found.best, a.layouts), has(&mix), has(&found.best), share_of(&found.best, &both)];
            (found.gain, s.pair, v, format!("{} {size}: {} is {:+.2} and {:+.2} more than the better of the two | bot {:+.2}: {} | best {:+.2}: {}", s.says(), says_mix(&f, &found.pair), v[0], found.gain, v[1], says_mix(&f, &mix), v[2], says_mix(&f, &found.best)))
        });
        results.sort_by(|a, b| b.0.total_cmp(&a.0));
        for part in [results.len() / 4, results.len()] {
            let r = &results[..part];
            let of = |i: usize| stat(&r.iter().map(|x| (x.1, x.2[i])).collect::<Vec<_>>());
            let _ = writeln!(
                o,
                "size {size}, the {part} situations with the strongest pair: together {:+.2} more than the better of the two alone; the pair {}, the bot's choice {}, the best {}; the pair's in the bot's army {:.0}% of the time and in the best {:.0}%",
                mean(&r.iter().map(|x| x.0).collect::<Vec<_>>()),
                shown(of(0)),
                shown(of(1)),
                shown(of(2)),
                100.0 * of(3).0,
                100.0 * of(4).0
            );
        }
        for r in results.iter().take(if a.log { usize::MAX } else { 12 }) {
            let _ = writeln!(o, "  {}", r.3);
        }
    }
    o
}

/// Which part of the choice is wrong: the kinds, or how much of each.
fn parts(a: &Args) -> String {
    const NAMES: [&str; 6] = ["the bot's choice", "  its shares taken as money, not supply", "  its kinds, as much of each", "  the best mix of its kinds", "best of one kind alone", "best there is"];
    let all = situations(a);
    let marks = Marks::open(a);
    let mut o = String::new();
    for &size in &a.sizes {
        let done: Vec<(usize, [f64; 6], bool)> = each(a.threads, &all, |_, s| {
            let f = Field::new(s, PLAIN, 0);
            let theirs = foe(&f, s, size, a.how);
            let mix = asked(&f, s, a, &mut composer(&f), size);
            let found = marks.best(&f, s, PLAIN, 0, size, a.how, std::slice::from_ref(&mix));
            let kinds: Vec<usize> = mix.iter().map(|m| m.0).collect();
            let money: Mix = mix.iter().map(|&(k, w)| (k, w / worth(&f.g, k) as f64 * f.g.units[k].supply2.max(1) as f64)).collect();
            let alike: Mix = kinds.iter().map(|&k| (k, 1.0)).collect();
            let of_its = search(&f, &theirs, a.how, &kinds, &[mix.clone(), money.clone(), alike.clone()], Effort::Likely).best;
            let mut t = Tries::new(&f, &theirs, a.how, 0);
            (s.pair, [&mix, &money, &alike, &of_its, &found.alone, &found.best].map(|m| t.value(m, a.layouts)), found.alone.iter().all(|m| kinds.contains(&m.0)))
        });
        let _ = writeln!(o, "at {size}, over {} (the best kind by itself is one of the bot's in {:.0}%):", done.len(), 100.0 * done.iter().filter(|r| r.2).count() as f64 / done.len().max(1) as f64);
        for (i, name) in NAMES.iter().enumerate() {
            let of = |g: &dyn Fn(&[f64; 6]) -> f64| shown(stat(&done.iter().map(|r| (r.0, g(&r.1))).collect::<Vec<_>>()));
            let _ = writeln!(o, "  {name:<42}{}   {} over the bot's choice", of(&|v| v[i]), of(&|v| v[i] - v[0]));
        }
    }
    o
}

/// What a search gets for so many fights: the plainest there are, for a chooser with little time.
fn efforts(a: &Args) -> String {
    let all = situations(a);
    let marks = Marks::open(a);
    let mut o = String::new();
    let whats: Vec<String> = if a.only.is_empty() { vec![PLAIN.into()] } else { a.only.clone() };
    for what in &whats {
        for &size in &a.sizes {
            let results: Vec<Option<(usize, [f64; 7], [f64; 7])>> = each(a.threads, &all, |n, s| {
                let n = if what == PLAIN { 0 } else { n };
                let f = Field::new(s, what, n);
                if what != PLAIN && f.strong.is_empty() {
                    return None;
                }
                let theirs = foe(&f, s, size, a.how);
                let mix = asked(&f, s, a, &mut composer(&f), size);
                let quick = |effort: Effort| search(&f, &theirs, a.how, &f.kinds, &[], effort);
                let found = [quick(Effort::Alone), quick(Effort::Beside), quick(Effort::Least), quick(Effort::Less), quick(Effort::Quick), marks.best(&f, s, what, n, size, a.how, std::slice::from_ref(&mix))];
                let mut t = Tries::new(&f, &theirs, a.how, 0);
                let mut values = [0.0; 7];
                values[0] = t.value(&mix, a.layouts);
                let mut fights = [0.0; 7];
                for (i, found) in found.iter().enumerate() {
                    values[i + 1] = t.value(&found.best, a.layouts);
                    fights[i + 1] = found.fights as f64;
                }
                Some((s.pair, values, fights))
            });
            let done: Vec<_> = results.into_iter().flatten().collect();
            let _ = writeln!(o, "{} at {size}, over {}:", if what == PLAIN { "decks as they are" } else { what }, done.len());
            for (i, name) in ["the bot's choice", "each kind once, the best", "  and each beside that one", "  or pairs of the best four", "    and moving money about, a little", "quick search", "best there is"].iter().enumerate() {
                let _ = writeln!(o, "  {name:<38}{:>5.0} fights  {}   short of the best by {}", mean(&done.iter().map(|r| r.2[i]).collect::<Vec<_>>()), shown(stat(&done.iter().map(|r| (r.0, r.1[i])).collect::<Vec<_>>())), shown(stat(&done.iter().map(|r| (r.0, r.1[6] - r.1[i])).collect::<Vec<_>>())));
            }
        }
    }
    o
}

/// The best army for one size, tried at the others; or, with `--waves`, for one fight and for
/// several in a row, each tried at the other.
fn grow(a: &Args) -> String {
    let all = situations(a);
    let marks = Marks::open(a);
    let mut o = String::new();
    let whats: Vec<String> = if a.only.is_empty() { vec![PLAIN.into()] } else { a.only.clone() };
    let ways: Vec<(String, u32, How)> = if a.how.waves > 1 { vec![("once".into(), a.sizes[0], How { full_mana: a.how.full_mana, ..ONCE }), (format!("{} times", a.how.waves), a.sizes[0], a.how)] } else { a.sizes.iter().map(|&z| (z.to_string(), z, a.how)).collect() };
    for what in &whats {
        let results: Vec<Option<(usize, Vec<Vec<f64>>, Vec<f64>)>> = each(a.threads, &all, |n, s| {
            let n = if what == PLAIN { 0 } else { n };
            let f = Field::new(s, what, n);
            if what != PLAIN && f.strong.is_empty() {
                return None;
            }
            let mut c = composer(&f);
            // (The bot's own choice is the last across.)
            let mut armies: Vec<Mix> = ways.iter().map(|&(_, z, how)| marks.best(&f, s, what, n, z, how, &[asked(&f, s, a, &mut c, z)]).best).collect();
            armies.push(asked(&f, s, a, &mut c, ways[0].1));
            let at = ways.iter().map(|&(_, z, how)| { let theirs = foe(&f, s, z, how); let mut t = Tries::new(&f, &theirs, how, 0); armies.iter().map(|m| t.value(m, a.layouts)).collect() }).collect();
            Some((s.pair, at, armies.iter().map(|m| share_of(m, &f.strong)).collect()))
        });
        let done: Vec<_> = results.into_iter().flatten().collect();
        let _ = writeln!(o, "{}: the best army for each (across), at each (down), over {}", if what == PLAIN { "decks as they are" } else { what }, done.len());
        let _ = writeln!(o, "{:<10}{}{:>18}", "", ways.iter().map(|w| format!("{:>18}", w.0)).collect::<String>(), "bot's choice");
        for (i, way) in ways.iter().enumerate() {
            let _ = writeln!(o, "{:<10}{}", way.0, (0..=ways.len()).map(|j| format!("{:>18}", shown(stat(&done.iter().map(|r| (r.0, r.1[i][j])).collect::<Vec<_>>())))).collect::<String>());
        }
        if what != PLAIN {
            let _ = writeln!(o, "{:<10}{}", "of it, %", (0..=ways.len()).map(|j| format!("{:>18.0}", 100.0 * mean(&done.iter().map(|r| r.2[j]).collect::<Vec<_>>()))).collect::<String>());
        }
    }
    o
}

/// A fight as the bot tries it (`planner::mix_trial`): in rows, sixteen tiles apart, for 30 s.
fn trial(f: &Field, mine: &Army, theirs: &Army) -> Trial {
    let rows = |units: &Army, x: i32| -> Side {
        let mut side = Side::default();
        for (i, kind) in units.iter().flat_map(|&(k, n)| std::iter::repeat_n(k, n as usize)).enumerate() {
            let i = i as i32;
            side.units.push(SimUnit { kind, pos: Pos::new(x * TILE + (i / 8) * TILE * 2 / 3, 16 * TILE + (i % 8) * TILE * 2 / 3), hp: f.g.max_hp(kind) });
        }
        side
    };
    try_fights_at(5);
    Trial::new(&f.g, f.me, &rows(mine, 20), &rows(theirs, 36), 30, true, false).expect("two armies")
}

fn times(a: &Args) -> String {
    let all = situations(a);
    let marks = Marks::open(a);
    // (The least of three goes: the machine has others at work on it.)
    let least = |mut run: Box<dyn FnMut() -> f64 + '_>| (0..3).map(|_| run()).fold(f64::MAX, f64::min);
    let mut o = String::new();
    let _ = writeln!(o, "{:<8}{:<14}{:>8}{:>10}{:>10}{:>10}{:>10}{:>12}", "size", "", "units", "ms", "nine in ten", "most", "to set up", "us a unit s");
    let mut by_kind: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    for &size in &a.sizes {
        let results: Vec<Vec<(&str, f64, f64, f64, f64, String)>> = each(a.threads, &all, |n, s| {
            let f = Field::new(s, PLAIN, 0);
            let theirs = foe(&f, s, size, a.how);
            let budget = f.worth(&theirs);
            let best = marks.best(&f, s, PLAIN, 0, size.min(4800), ONCE, &[]).best;
            let one = f.kinds[n % f.kinds.len()];
            [("one kind", vec![(one, 1.0)]), ("the best mix", best)]
                .into_iter()
                .map(|(name, mix)| {
                    let mine = f.counts(&mix, budget);
                    let units = (mine.iter().chain(&theirs).map(|m| m.1).sum::<u32>()) as f64;
                    let ms = least(Box::new(|| { let t = trial(&f, &mine, &theirs); let from = Instant::now(); t.run(); from.elapsed().as_secs_f64() * 1000.0 }));
                    let set = least(Box::new(|| { let from = Instant::now(); let t = trial(&f, &mine, &theirs); std::hint::black_box(&t); let new = from.elapsed().as_secs_f64(); let from = Instant::now(); std::hint::black_box(autorts_sim::fights::FieldLike::of(&f.g).make(72, 48)); (new + from.elapsed().as_secs_f64()) * 1000.0 }));
                    let seconds = f.fight(&mine, &theirs, 0, &ONCE).seconds.min(30.0);
                    (name, units, ms, set, seconds, f.id(one).split_once('_').and_then(|x| x.1.rsplit_once('_')).map_or("", |x| x.0).to_string())
                })
                .collect()
        });
        for name in ["one kind", "the best mix"] {
            let r: Vec<_> = results.iter().flatten().filter(|r| r.0 == name).collect();
            let mut ms: Vec<f64> = r.iter().map(|r| r.2).collect();
            ms.sort_by(f64::total_cmp);
            let _ = writeln!(o, "{size:<8}{name:<14}{:>8.0}{:>10.1}{:>10.1}{:>10.1}{:>10.1}{:>12.0}", mean(&r.iter().map(|r| r.1).collect::<Vec<_>>()), mean(&ms), ms[ms.len() * 9 / 10], ms[ms.len() - 1], mean(&r.iter().map(|r| r.3).collect::<Vec<_>>()), 1000.0 * mean(&r.iter().map(|r| (r.2 - r.3) / r.1 / r.4.max(1.0)).collect::<Vec<_>>()));
        }
        for r in results.iter().flatten().filter(|r| r.0 == "one kind") {
            by_kind.entry(r.5.clone()).or_default().push((r.1, r.2));
        }
    }
    let _ = writeln!(o, "by the kind this side was all of, over the sizes: units in the fight, ms");
    let _ = writeln!(o, "  {}", by_kind.iter().map(|(k, v)| format!("{k} {:.0}, {:.0}", mean(&v.iter().map(|x| x.0).collect::<Vec<_>>()), mean(&v.iter().map(|x| x.1).collect::<Vec<_>>()))).collect::<Vec<_>>().join("; "));
    // Bot v5x's own trials of mixes, at each of its three sizes: the best mix, one unit alone and
    // two together; and against more of the enemy's than its money.
    for (name, more) in [("at equal cost", 1.0), ("against half as much again, three times over", 1.5f64.powi(3).sqrt())] {
        for size in autorts_bot::planner::mixes::SIZES {
            let results: Vec<Vec<f64>> = each(a.threads, &all, |n, s| {
                let f = Field::new(s, PLAIN, 0);
                let theirs = whole(&f.named(3 - s.me, &s.theirs).into_iter().map(|(k, w)| (k, w * autorts_bot::planner::worth(&f.g, k) as f64)).collect());
                let [one, two] = [n, n + 3].map(|i| f.kinds[i % f.kinds.len()]);
                let best = marks.best(&f, s, PLAIN, 0, 2400, ONCE, &[]).best;
                [best, vec![(one, 1.0)], if one == two { vec![(one, 1.0)] } else { vec![(one, 0.5), (two, 0.5)] }]
                    .iter()
                    .map(|mine| least(Box::new(|| { let from = Instant::now(); if let Some(t) = autorts_bot::planner::mixes::meeting(&f.g, s.me, mine, &theirs, [size / more, size * more], n as u64) { t.run(); } from.elapsed().as_secs_f64() * 1000.0 })))
                    .collect()
            });
            let mut ms: Vec<f64> = results.into_iter().flatten().collect();
            ms.sort_by(f64::total_cmp);
            let _ = writeln!(o, "bot v5x's trials of mixes at {size}, {name}: {:.1} ms, nine in ten under {:.1}, longest {:.1}", mean(&ms), ms[ms.len() * 9 / 10], ms[ms.len() - 1]);
        }
    }
    let duels = each(a.threads, &all, |n, s| {
        let f = Field::new(s, PLAIN, 0);
        let (mine, theirs) = (f.kinds[n % f.kinds.len()], f.named(3 - s.me, &s.theirs)[0].0);
        least(Box::new(|| { let from = Instant::now(); std::hint::black_box(efficiency_even(&f.g, s.me, mine, theirs)); from.elapsed().as_secs_f64() * 1000.0 }))
    });
    let _ = writeln!(o, "one kind against another (two fights, 600 worth a side): {:.1} ms, most {:.1}", mean(&duels), duels.iter().copied().fold(0.0, f64::max));
    o
}

fn check(a: &Args) -> String {
    let all = situations(a);
    let mut o = String::new();
    for &size in &a.sizes {
        let r = each(a.threads, &all, |n, s| {
            let f = Field::new(s, PLAIN, 0);
            let theirs = foe(&f, s, size, a.how);
            let (one, two) = (f.kinds[n % f.kinds.len()], f.kinds[(n + 3) % f.kinds.len()]);
            let mine = f.counts(&vec![(one, 1.0), (two, (n % 2) as f64)], f.worth(&theirs));
            let p = trial(&f, &mine, &theirs).run();
            let theirs_way = p.theirs_lost as f64 / p.theirs.max(1) as f64 - p.mine_lost as f64 / p.mine.max(1) as f64;
            let mut t = Tries::new(&f, &theirs, ONCE, 0);
            (theirs_way, t.value(&vec![(one, 1.0), (two, (n % 2) as f64)], a.layouts), f.fight(&mine, &theirs, 0, &ONCE).value(), f.fight(&mine, &theirs, 1, &ONCE).value(), f.fight(&mine, &theirs, 0, &ONCE).seconds)
        });
        let mut long: Vec<f64> = r.iter().map(|r| r.4).collect();
        long.sort_by(f64::total_cmp);
        let _ = writeln!(o, "size {size}: seconds, a tenth to nine tenths: {}", [1, 3, 5, 7, 9].map(|i| format!("{:.0}", long[long.len() * i / 10])).join(" "));
        let r: Vec<(f64, f64, f64, f64)> = r.into_iter().map(|r| (r.0, r.1, r.2, r.3)).collect();
        let n = r.len() as f64;
        let alike = |x: &dyn Fn(&(f64, f64, f64, f64)) -> f64, y: &dyn Fn(&(f64, f64, f64, f64)) -> f64| {
            let (mx, my) = (r.iter().map(x).sum::<f64>() / n, r.iter().map(y).sum::<f64>() / n);
            let c = |f: &dyn Fn(&(f64, f64, f64, f64)) -> f64, mf: f64, g: &dyn Fn(&(f64, f64, f64, f64)) -> f64, mg: f64| r.iter().map(|v| (f(v) - mf) * (g(v) - mg)).sum::<f64>();
            c(x, mx, y, my) / (c(x, mx, x, mx) * c(y, my, y, my)).sqrt()
        };
        let _ = writeln!(o, "size {size}, {n} armies: the bot's trial {:+.3} on average, the lab's {} layouts {:+.3}; one trial goes with the lab's mean at {:.2}, one of the lab's fights with another at {:.2}; off by {:.2} on average", r.iter().map(|x| x.0).sum::<f64>() / n, a.layouts, r.iter().map(|x| x.1).sum::<f64>() / n, alike(&|x| x.0, &|x| x.1), alike(&|x| x.2, &|x| x.3), r.iter().map(|x| (x.0 - x.1).abs()).sum::<f64>() / n);
    }
    o
}

/// Asks Windows not to take this for something idling in the background. A program without a
/// window of its own is otherwise kept to the processor's slow cores, however many of the quick
/// ones stand idle: on 2026-12-22 everything four builders ran shared sixteen slow ones, and the
/// lab's eight threads got the work of one and a half.
#[cfg(windows)]
pub(crate) fn at_full_speed() {
    #[repr(C)]
    struct Throttling {
        version: u32,
        control: u32,
        state: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn SetProcessInformation(process: *mut std::ffi::c_void, class: i32, information: *const std::ffi::c_void, size: u32) -> i32;
    }
    // (`ProcessPowerThrottling`, and in it the say over the speed it's run at, and no to throttling.)
    let none = Throttling { version: 1, control: 1, state: 0 };
    // Sound: the two calls are Windows' own, and what's passed outlives them. (If it's refused,
    // the lab's only slower.)
    unsafe { SetProcessInformation(GetCurrentProcess(), 4, (&raw const none).cast(), std::mem::size_of::<Throttling>() as u32) };
}

#[cfg(not(windows))]
pub(crate) fn at_full_speed() {}

pub fn armylab(args: &[String]) -> ExitCode {
    at_full_speed();
    let command = args.first().filter(|a| !a.starts_with("--")).map_or("judge", String::as_str);
    let get = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number = |name: &str, or: f64| get(name).and_then(|v| v.parse().ok()).unwrap_or(or);
    let has = |name: &str| args.iter().any(|a| a == name);
    if has("--list") {
        for (what, about) in BOOSTS {
            println!("{what:<10}{about}");
        }
        return ExitCode::SUCCESS;
    }
    let (sizes, n) = match command {
        "blind" => ("2400", 40),
        "times" => ("600,1200,2400,4000,6400", 40),
        "follow" | "stale" | "along" => ("2400", 0),
        "check" => ("1200,2400,4800", 100),
        _ => ("1200,2400,4800", 100),
    };
    let a = Args {
        sizes: get("--sizes").unwrap_or(sizes.into()).split(',').filter_map(|s| s.parse().ok()).collect(),
        n: number("--n", n as f64) as usize,
        only: get("--only").map_or(Vec::new(), |v| v.split(',').map(String::from).collect()),
        knows_all: get("--knows").as_deref() != Some("seen"),
        tech_all: get("--tech").as_deref() != Some("real"),
        how: How { waves: number("--waves", 1.0) as u32, share: number("--share", if number("--waves", 1.0) > 1.0 { 0.75 } else { 1.0 }), rest: number("--rest", if number("--waves", 1.0) > 1.0 { 15.0 } else { 0.0 }) as u32, full_mana: has("--full-mana") },
        layouts: number("--layouts", 8.0) as usize,
        seed: number("--seed", if matches!(command, "follow" | "stale" | "along") { 60.0 } else { 44.0 }) as u64,
        pairs: number("--pairs", if matches!(command, "follow" | "stale" | "along") { 12.0 } else { 24.0 }) as usize,
        bots: get("--bots").and_then(|v| v.split_once(',').map(|(a, b)| [a.to_string(), b.to_string()])).unwrap_or(["v5".into(), "v5".into()]),
        threads: (number("--threads", 8.0) as usize).max(1),
        dir: get("--dir").map_or(PathBuf::from("target/armylab"), PathBuf::from),
        log: has("--log"),
        save: get("--save").map(PathBuf::from),
        against: get("--against").map(PathBuf::from),
    };
    std::fs::create_dir_all(&a.dir).expect("a folder for what's kept");
    search::TRIALS.store(number("--trials", 0.0) as u64, Ordering::Relaxed);
    let out = match command {
        "judge" => judge(&a),
        "blind" => blind(&a),
        "pairs" => pairs(&a),
        "grow" => grow(&a),
        "efforts" => efforts(&a),
        "parts" => parts(&a),
        "times" => times(&a),
        "check" => check(&a),
        "follow" => matches::follow(&a),
        "stale" => matches::stale(&a),
        "along" => matches::along(&a),
        _ => {
            eprintln!("usage: tools armylab [judge|blind|pairs|grow|efforts|parts|times|follow|stale|along|check] [--sizes 1200,2400,4800] [--n N] [--only A,B] [--list] [--knows seen] [--tech real] [--waves N --share S --rest S] [--full-mana] [--layouts N] [--seed N] [--pairs N] [--bots A,B] [--threads N] [--dir DIR] [--save FILE] [--against FILE] [--log]");
            return ExitCode::FAILURE;
        }
    };
    print!("{out}");
    ExitCode::SUCCESS
}
