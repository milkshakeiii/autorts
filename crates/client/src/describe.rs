//! What a card's trait and abilities do, in words, shown while the pointer is on the card.
//!
//! Henry, 2026-12-21, of the lists on the screen that explains a card: "these parts don't add
//! much. I think what would add more is a description of each ability when you mouse over the
//! card that has it." The one place on the game's screens with sentences on it (the rest are
//! symbols and numbers): a line each, made from the ability's own data, so another version of
//! an ability says its own numbers.
//!
//! *Claude's draft*: the wording, the strip they're shown in, and saying it in a battle too,
//! for the card on the button that trains it.

use autorts_sim::cards::{self, Card, Deck, Pick, Reach, SocketSetup, Study, Trait};
use autorts_sim::data::{Ability, AttackType, BuffOn, Cost, Deposit, Effect, Faction, LockdownCondition, Raises, Resource, Targets, Unit};

use crate::card::{self, Art, INK, PARCHMENT, PARCHMENT_SHADE, short};
use crate::font::{text, text_width};
use crate::palette::{self, Index};
use crate::present::{FB_W, Framebuffer};

/// One of a card's lines: the symbol (with its colours on parchment, and on the dark) and the
/// word it has on the card, what it does, and what using it takes.
pub struct Line {
    pub symbol: Art,
    pub colours: [[Index; 3]; 2],
    pub word: String,
    pub says: String,
    pub takes: String,
}

/// "A", "A AND B", "A, B AND C".
fn list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} AND {last}", first.join(", ")),
    }
}

fn tiles(n: f64) -> String {
    format!("{} TILE{}", short(n), if n == 1.0 { "" } else { "S" })
}

fn seconds(n: f64) -> String {
    format!("{} SECOND{}", short(n), if n == 1.0 { "" } else { "S" })
}

/// How much faster or slower something moves and attacks; `many` for more than one of them.
fn pace(moves: f64, attacks: f64, word: &str, many: bool) -> Option<String> {
    let s = if many { "" } else { "S" };
    let (m, a) = (short(moves), short(attacks));
    match (moves > 0.0, attacks > 0.0) {
        (true, true) if moves == attacks => Some(format!("MOVE{s} AND ATTACK{s} {m}% {word}")),
        (true, true) => Some(format!("MOVE{s} {m}% AND ATTACK{s} {a}% {word}")),
        (true, false) => Some(format!("MOVE{s} {m}% {word}")),
        (false, true) => Some(format!("ATTACK{s} {a}% {word}")),
        (false, false) => None,
    }
}

/// What a buff's raises do for whoever has it.
fn raised(r: &Raises, many: bool) -> String {
    let s = if many { "" } else { "S" };
    let mut out: Vec<String> = Vec::new();
    if r.damage_percent > 0.0 {
        out.push(format!("DEAL{s} {}% MORE DAMAGE", short(r.damage_percent)));
    }
    out.extend(pace(r.move_speed_percent, r.attack_speed_percent, "FASTER", many));
    if r.attack_range > 0.0 {
        out.push(format!("REACH{} {} FARTHER", if many { "" } else { "ES" }, tiles(r.attack_range)));
    }
    let defenses = [(r.melee_defense, "MELEE"), (r.ranged_defense, "RANGED"), (r.special_defense, "SPECIAL")];
    if defenses.iter().all(|d| d.0 > 0.0 && d.0 == defenses[0].0) {
        out.push(format!("GET{s} +{} TO EACH DEFENSE", short(defenses[0].0)));
    } else {
        let some: Vec<String> = defenses.iter().filter(|d| d.0 > 0.0).map(|(n, word)| format!("+{} {word} DEFENSE", short(*n))).collect();
        if !some.is_empty() {
            out.push(format!("GET{s} {}", list(&some)));
        }
    }
    if r.health_regen > 0.0 {
        out.push(format!("HEAL{s} {} HEALTH A SECOND", short(r.health_regen)));
    }
    list(&out)
}

/// What an attack's effect does to what it hits ("EACH ATTACK ...").
fn effect(e: &Effect) -> String {
    match e {
        Effect::Poison { damage, duration } => format!("POISONS FOR {} DAMAGE OVER {}", short(*damage), seconds(*duration)),
        Effect::Slow { move_percent, attack_percent, duration } => {
            format!("MAKES ITS TARGET {} FOR {}", pace(*move_percent, *attack_percent, "SLOWER", true).unwrap_or_default(), seconds(*duration))
        }
        Effect::Weaken { defense_percent, attack_percent, duration, max_stacks } => format!(
            "TAKES {} OFF EACH DEFENSE AND SLOWS ATTACKS {}% FOR {}, UP TO {max_stacks} TIMES OVER",
            short(*defense_percent),
            short(*attack_percent),
            seconds(*duration)
        ),
        Effect::Lifelink { percent } => format!("HEALS IT FOR {}% OF THE DAMAGE IT DEALS", short(*percent)),
    }
}

/// What an ability does; nothing for what isn't one of a card's (building, transforming).
fn ability(a: &Ability) -> String {
    match a {
        Ability::EnhancedAttack { mana_cost, health_cost, damage_percent, effects, .. } => {
            let costs: Vec<String> =
                [(*mana_cost, "MANA"), (*health_cost, "HEALTH")].into_iter().filter(|c| c.0 > 0.0).map(|(n, word)| format!("{} {word}", short(n))).collect();
            let mut does: Vec<String> = Vec::new();
            if !costs.is_empty() {
                does.push(format!("COSTS {}", list(&costs)));
            }
            if *damage_percent > 0.0 {
                does.push(format!("DEALS {}% MORE DAMAGE", short(*damage_percent)));
            }
            does.extend(effects.iter().map(effect));
            format!("EACH ATTACK {}", list(&does))
        }
        Ability::Heal { health_per_mana, amount, cooldown, .. } => {
            format!("HEALS AN ALLY {} HEALTH A SECOND, {} FOR EACH MANA", short(amount / cooldown), short(*health_per_mana))
        }
        Ability::DefensiveMatrix { absorbs, duration, .. } => format!("SHIELDS AN ALLY FROM {} DAMAGE FOR {}", short(*absorbs), seconds(*duration)),
        Ability::SpellAttack { damage, attack_type, .. } => {
            let kind = match attack_type {
                AttackType::Melee => "MELEE",
                AttackType::Ranged => "RANGED",
                AttackType::Special => "SPECIAL",
            };
            format!("HITS AN ENEMY FOR {} {kind} DAMAGE", short(*damage))
        }
        Ability::Deathtouch { percent, targets, .. } => {
            let whose = match targets {
                Targets::Ground => "A GROUND ENEMY'S",
                Targets::Air => "A FLYING ENEMY'S",
                Targets::Both => "AN ENEMY'S",
            };
            format!("TAKES {}% OF {whose} FULL HEALTH", short(*percent))
        }
        Ability::Blink { range, .. } => format!("TELEPORTS UP TO {} AWAY", tiles(*range)),
        Ability::ManaBurn { amount, damage_per_mana, .. } => {
            let deals = if *damage_per_mana == 1.0 { "AND DEALS AS MUCH DAMAGE".to_string() } else { format!("AND DEALS {} DAMAGE FOR EACH", short(*damage_per_mana)) };
            format!("BURNS UP TO {} OF AN ENEMY'S MANA {deals}", short(*amount))
        }
        Ability::SlowCloud { radius, move_percent, attack_percent, duration, .. } => {
            format!("ENEMIES WITHIN {} OF A SPOT {} FOR {}", tiles(*radius), pace(*move_percent, *attack_percent, "SLOWER", true).unwrap_or_default(), seconds(*duration))
        }
        Ability::PoisonCloud { radius, damage, duration, can_kill, .. } => format!(
            "POISONS ENEMIES WITHIN {} OF A SPOT FOR {} DAMAGE OVER {}{}",
            tiles(*radius),
            short(*damage),
            seconds(*duration),
            if *can_kill { "" } else { ", BUT NEVER KILLS" }
        ),
        Ability::Emp { radius, .. } => format!("DRAINS ALL THE MANA OF ENEMIES WITHIN {} OF A SPOT", tiles(*radius)),
        Ability::Lockdown { duration, condition, .. } => {
            let whom = match condition {
                LockdownCondition::Ground => "A GROUND ENEMY",
                LockdownCondition::Air => "A FLYING ENEMY",
                LockdownCondition::Water => "AN ENEMY IN WATER",
                LockdownCondition::LowMana => "AN ENEMY WITH UNDER 50 MANA",
                // (By its circle, which the pips on its card don't quite follow: the buggy
                // is big at two.)
                LockdownCondition::Big => "A BIG ENEMY",
            };
            format!("STUNS {whom} FOR {}", seconds(*duration))
        }
        Ability::Stim { health_cost, attack_speed_percent, move_speed_percent, duration, .. } => {
            let costs = if *health_cost > 0.0 { format!(", FOR {} HEALTH", short(*health_cost)) } else { String::new() };
            format!("{} FOR {}{costs}", pace(*move_speed_percent, *attack_speed_percent, "FASTER", false).unwrap_or_default(), seconds(*duration))
        }
        Ability::Buff { on, raises, radius, range, duration, .. } => {
            let lasts = format!(" FOR {}", seconds(*duration));
            match on {
                BuffOn::Myself => format!("{}{lasts}", raised(raises, false)),
                BuffOn::Ally => format!("AN ALLY {}{lasts}", raised(raises, false)),
                BuffOn::Area if *range > 0.0 => format!("ALLIES WITHIN {} OF A SPOT {}{lasts}", tiles(*radius), raised(raises, true)),
                BuffOn::Area => format!("ALLIES WITHIN {} {}{lasts}", tiles(*radius), raised(raises, true)),
                BuffOn::Aura => format!("ALLIES WITHIN {} ALWAYS {}", tiles(*radius), raised(raises, true)),
            }
        }
        _ => String::new(),
    }
}

/// What using an ability takes: its mana, and how near it has to be. (How long until it can
/// be used again is left out: a card's mana comes back at 1 a second, so mana is what holds
/// every one of them back.)
fn takes(a: &Ability) -> String {
    let (mana, range) = match a {
        // (Its attacks' costs are in what it does.)
        Ability::Heal { range, .. } => (0.0, *range),
        Ability::Stim { mana_cost, .. } => (*mana_cost, 0.0),
        // (Its range is in what it does.)
        Ability::Blink { mana_cost, .. } => (*mana_cost, 0.0),
        Ability::Buff { mana_cost, range, .. }
        | Ability::DefensiveMatrix { mana_cost, range, .. }
        | Ability::SpellAttack { mana_cost, range, .. }
        | Ability::Deathtouch { mana_cost, range, .. }
        | Ability::ManaBurn { mana_cost, range, .. }
        | Ability::SlowCloud { mana_cost, range, .. }
        | Ability::PoisonCloud { mana_cost, range, .. }
        | Ability::Emp { mana_cost, range, .. }
        | Ability::Lockdown { mana_cost, range, .. } => (*mana_cost, *range),
        _ => (0.0, 0.0),
    };
    let mut out: Vec<String> = Vec::new();
    if mana > 0.0 {
        out.push(format!("{} MANA", short(mana)));
    }
    if range > 0.0 {
        out.push(format!("RANGE {}", short(range)));
    }
    out.join(", ")
}

/// What a palette's trait does for a card's unit.
fn given(t: &Trait, card: &Card, unit: &Unit) -> String {
    let all = cards::cards();
    match t {
        Trait::None => "NO TRAIT, BUT MORE HEALTH AND DAMAGE".into(),
        Trait::Splash { radius } => {
            // (A creature whose attack hits an area already hits a wider one.)
            let r = unit.attacks.first().and_then(|a| a.area.as_ref()).map_or(*radius, |a| a.radius);
            format!("ALSO HURTS ENEMIES WITHIN {} OF ITS TARGET", tiles(r))
        }
        Trait::Poison { share } => format!("EACH HIT POISONS FOR {}% MORE DAMAGE, PAST ANY DEFENSE", short(share * 100.0)),
        Trait::Slow { move_percent, attack_percent, duration } => {
            format!("EACH HIT {}", effect(&Effect::Slow { move_percent: *move_percent, attack_percent: *attack_percent, duration: *duration }))
        }
        Trait::Weaken { defense_percent, attack_percent, duration, max_stacks } => format!(
            "EACH HIT {}",
            effect(&Effect::Weaken { defense_percent: *defense_percent, attack_percent: *attack_percent, duration: *duration, max_stacks: *max_stacks })
        ),
        Trait::Defense { add } => format!("+{} TO EACH DEFENSE", short(*add)),
        Trait::Shift { melee, ranged, special } => {
            let some: Vec<String> = [(*melee, "MELEE"), (*ranged, "RANGED"), (*special, "SPECIAL")]
                .into_iter()
                .filter(|d| d.0 != 0.0)
                .map(|(n, word)| format!("{}{} {word} DEFENSE", if n > 0.0 { "+" } else { "" }, short(n)))
                .collect();
            list(&some)
        }
        Trait::Speed { percent } => format!("MOVES {}% FASTER", short(*percent)),
        Trait::Regen { percent } => format!("HEALS {}% OF ITS HEALTH EVERY SECOND", short(*percent)),
        Trait::Thrift => format!("COSTS {}% LESS FOR WHAT IT DOES", short((100.0 * (1.0 - 1.0 / (1.0 + all.price.above_lowest))).round())),
        Trait::Detect => "SEES INVISIBLE ENEMIES".into(),
        Trait::Veil { again } => format!("INVISIBLE UNTIL IT ATTACKS, AND AGAIN {} LATER", seconds(*again)),
        Trait::Rapid { .. } => format!("TRAINS IN {}, NOT {}", seconds(unit.build_time), short(all.tier(card.rarity).build_time)),
        Trait::Climb => "CLIMBS CLIFFS".into(),
        Trait::Sight { add } => format!("SEES {} FARTHER", tiles(*add)),
    }
}

/// A card's lines, in the order its box has them: its trait, then its abilities.
pub fn card_lines(card: &Card, unit: &Unit) -> Vec<Line> {
    let all = cards::cards();
    let Some(p) = all.palette(&card.palette) else { return Vec::new() };
    let (main, shade) = card::frame_colours(p);
    let word = p.label.as_deref().unwrap_or(&p.name).to_uppercase();
    let dark = [card::over_colour(p, (main, shade)), shade, palette::WHITE];
    let mut out = vec![Line { symbol: card::trait_symbol(&p.gives), colours: [[shade, INK, main], dark], word, says: given(&p.gives, card, unit), takes: String::new() }];
    for a in unit.abilities.iter().take(all.tier(card.rarity).abilities) {
        out.push(Line { symbol: card::ability_symbol(a), colours: [card::ON_PARCHMENT, card::DIM], word: a.name().to_uppercase(), says: ability(a), takes: takes(a) });
    }
    out
}

/// A worker's: how it gathers matter, which is all the workers differ by in what they do.
pub fn worker_lines(unit: &Unit) -> Vec<Line> {
    let mut out = Vec::new();
    for a in &unit.abilities {
        let Ability::Gather { resource: Resource::Matter, deposit, amount, time, rate, .. } = a else { continue };
        let (word, says) = match (deposit, amount, time) {
            (Deposit::CarryBack, Some(n), Some(t)) => (
                format!("CARRIES {}", short(*n)),
                format!("GATHERS {} MATTER IN {}, THEN TAKES IT TO A HALL", short(*n), seconds(*t)),
            ),
            _ => ("NO TRIPS".into(), format!("GATHERS {} MATTER A SECOND, STAYING AT THE CRYSTALS", short(rate.unwrap_or(0.0)))),
        };
        let edge = palette::MATTER_EDGE;
        out.push(Line { symbol: card::CRYSTAL, colours: [[edge, INK, palette::MATTER], card::MATTER_COLOURS], word, says, takes: String::new() });
    }
    out
}

/// A cost in words: "45 MATTER AND 20 ENERGY".
fn resources(c: Cost) -> String {
    let some: Vec<String> = [(c.matter, "MATTER"), (c.energy, "ENERGY")].into_iter().filter(|p| p.0 > 0).map(|(n, word)| format!("{n} {word}")).collect();
    list(&some)
}

/// A line about one unit turning into another.
fn change_line(says: String, needs: &str) -> Line {
    Line { symbol: card::TURN, colours: [[INK; 3], [palette::WHITE; 3]], word: "CHANGES".into(), says, takes: format!("NEEDS THE {}", needs.to_uppercase()) }
}

/// What a card of a deck, or one offered as its next, turns into or from on the deck's setup,
/// and for what: the difference between the two cards.
pub fn change_lines(deck: &Deck, pick: &Pick, unit: &Unit) -> Option<Line> {
    let setup = cards::setups().get(deck.setup)?;
    let at = deck.cards.iter().position(|c| c == pick).unwrap_or(deck.cards.len());
    if at >= cards::DRAFT.len() {
        return None;
    }
    let other = |i: usize| deck.cards.get(i).and_then(Pick::unit).and_then(|c| cards::cards().unit(c).ok());
    let difference = |from: &Unit, to: &Unit| {
        let c = Cost { matter: to.cost.matter - from.cost.matter, energy: to.cost.energy - from.cost.energy };
        format!("{} IN {}", resources(c), seconds(to.build_time - from.build_time))
    };
    let needs = |form: usize| setup.building(setup.group(form).opened_by()).map_or("", |b| &b.name);
    if let Some(source) = setup.changes_from(at) {
        let says = match other(source) {
            Some(from) => format!("MADE FROM {} FOR {}", from.name.to_uppercase(), difference(&from, unit)),
            None => "MADE FROM ANOTHER OF YOUR CARDS, FOR THE DIFFERENCE IN PRICE".into(),
        };
        return Some(change_line(says, needs(at)));
    }
    let form = setup.changes_into(at)?;
    let into = other(form)?;
    Some(change_line(format!("TURNS INTO {} FOR {}", into.name.to_uppercase(), difference(unit, &into)), needs(form)))
}

/// A research card's one line: what it does for whom, and what has to stand on its setup
/// before it can be researched, besides the building it's researched at.
pub fn research_lines(s: &Study, setup: Option<&SocketSetup>) -> Vec<Line> {
    let k = s.kind();
    let g = k.gives;
    let who = match k.reach {
        Reach::Adjective => format!("{} CARDS", s.who_word().to_uppercase()),
        Reach::Family => s.who.to_uppercase(),
        Reach::Everyone => "ALL YOUR CARDS".to_string(),
    };
    let mut does: Vec<String> = Vec::new();
    if g.damage > 0.0 {
        does.push(format!("DEAL {}% MORE DAMAGE", short(g.damage)));
    }
    if g.defenses > 0.0 {
        does.push(format!("GET +{} TO EACH DEFENSE", short(g.defenses)));
    }
    does.extend(pace(g.speed, 0.0, "FASTER", true));
    if g.range > 0.0 {
        does.push(format!("REACH {}% FARTHER, BUT FOR MELEE", short(g.range)));
    }
    // (Its building needs what a common's does already.)
    let needs = setup.filter(|_| k.rarity > cards::Rarity::Common).and_then(|t| t.opens_rarity(k.rarity).and_then(|b| t.building(b)));
    let art = card::study_raises(s).first().map_or(card::UP, |r| r.0);
    vec![Line {
        symbol: art,
        colours: [[INK; 3], [palette::WHITE, palette::TEXT_DIM, palette::WHITE]],
        word: k.name.to_uppercase(),
        says: format!("{who} {}", list(&does)),
        takes: needs.map_or(String::new(), |b| format!("NEEDS THE {}", b.name.to_uppercase())),
    }]
}

/// The lines of a unit in a battle, by the card it's from: with what it turns into, or from,
/// in its faction. (There a form's cost and time are the change's own.)
pub fn unit_lines(unit: &Unit, mine: &Faction) -> Vec<Line> {
    let Some(card) = Card::of(&unit.id) else { return Vec::new() };
    let mut out = card_lines(&card, unit);
    let turns = |from: &Unit, to: &Unit| from.abilities.iter().any(|a| matches!(a, Ability::Transform { into, .. } if into.contains(&to.id)));
    let needs = |form: &Unit| form.requires.first().and_then(|r| mine.buildings.iter().find(|b| &b.id == r)).map_or(String::new(), |b| b.name.clone());
    for other in &mine.units {
        let (word, name, form) = match (turns(unit, other), turns(other, unit)) {
            (true, false) => ("TURNS INTO", other, other),
            (false, true) => ("MADE FROM", other, unit),
            _ => continue,
        };
        out.push(change_line(format!("{word} {} FOR {} IN {}", name.name.to_uppercase(), resources(form.cost), seconds(form.build_time)), &needs(form)));
    }
    out
}

/// How high a line is, and the room over and under them all.
const LINE_H: i32 = 14;
const PAD: i32 = 5;
/// How wide the strip is, the same for every card.
pub const STRIP_W: i32 = 760;

pub fn strip_height(lines: usize) -> i32 {
    lines as i32 * LINE_H + 2 * PAD
}

/// Where a line's parts start, from the strip's left: its word, and what it says (after the
/// widest word).
const WORD_X: i32 = 24;
fn says_x(lines: &[Line]) -> i32 {
    WORD_X + lines.iter().map(|l| text_width(&l.word)).max().unwrap_or(0) + 14
}

/// What the strip is drawn on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// Parchment, as the box on the card they're from.
    Parchment,
    /// The dark of a battle's panel (a battle's colours have no parchment).
    Dark,
}

/// Draws the strip across the middle of the screen, its top at `y`.
pub fn draw(fb: &mut Framebuffer, y: i32, lines: &[Line], on: On) {
    if lines.is_empty() {
        return;
    }
    let (ground, edge, ink) = match on {
        On::Parchment => (PARCHMENT, PARCHMENT_SHADE, INK),
        On::Dark => (palette::PANEL_DARK, palette::TEXT_DIM, palette::WHITE),
    };
    let (x, w, h) = ((FB_W as i32 - STRIP_W) / 2, STRIP_W, strip_height(lines.len()));
    fb.fill_rect(x - 1, y - 1, w + 2, h + 2, palette::BLACK);
    fb.fill_rect(x, y, w, h, ground);
    fb.rect_outline(x, y, w, h, edge);
    let says = x + says_x(lines);
    for (k, l) in lines.iter().enumerate() {
        let ry = y + PAD + k as i32 * LINE_H + 2;
        card::symbol(fb, x + 7, ry, l.symbol, l.colours[(on == On::Dark) as usize]);
        text(fb, x + WORD_X, ry + 2, &l.word, ink);
        text(fb, says, ry + 2, &l.says, ink);
        text(fb, x + w - 8 - text_width(&l.takes), ry + 2, &l.takes, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::cards::Rarity;

    fn each_card(mut f: impl FnMut(&Card, &Unit)) {
        let all = cards::cards();
        for c in &all.creatures {
            for p in &all.palettes {
                for r in Rarity::ALL {
                    let card = Card::new(&c.sprite, &p.id, r);
                    if let Ok(u) = all.unit(&card) {
                        f(&card, &u);
                    }
                }
            }
        }
    }

    /// What a deck's cards turn into or from is said on each of the ones that do, before and
    /// after the other is picked, and fits on the strip.
    #[test]
    fn every_change_is_said_and_fits() {
        let at = cards::setups().iter().position(|s| s.id == "changers").unwrap();
        let setup = &cards::setups()[at];
        for seed in 0..60 {
            let deck = Deck::drafted_on(at, seed);
            for (k, pick) in deck.cards.iter().enumerate() {
                let card = pick.unit().unwrap();
                let unit = cards::cards().unit(card).unwrap();
                let turns = setup.changes_from(k).or(setup.changes_into(k)).is_some();
                let before = Deck { cards: deck.cards[..k].to_vec(), ..deck.clone() };
                for deck in [&before, &deck] {
                    let line = change_lines(deck, pick, &unit);
                    assert_eq!(line.is_some(), turns, "seed {seed}: {}", pick.name());
                    let Some(line) = line else { continue };
                    let mut all = card_lines(card, &unit);
                    all.push(line);
                    let l = all.last().unwrap();
                    assert!(says_x(&all) + text_width(&l.says) + 20 + text_width(&l.takes) <= STRIP_W, "{}: {}", pick.name(), l.says);
                }
            }
        }
    }

    /// Every card says something of its trait and each of its abilities, and it all fits on
    /// the strip.
    #[test]
    fn every_card_says_what_it_does() {
        let mut seen = std::collections::BTreeSet::new();
        each_card(|card, u| {
            let l = card_lines(card, u);
            assert_eq!(unit_lines(u, &cards::setups()[0].base).len(), l.len(), "{} is known in a battle", card.id());
            assert_eq!(l.len(), 1 + cards::cards().tier(card.rarity).abilities, "{}", card.id());
            let from = says_x(&l);
            for line in &l {
                assert!(!line.says.is_empty(), "{}: {}", card.id(), line.word);
                let end = from + text_width(&line.says) + if line.takes.is_empty() { 8 } else { 8 + 12 + text_width(&line.takes) };
                assert!(end <= STRIP_W, "{}: {} is {} too wide", card.id(), line.says, end - STRIP_W);
                seen.insert(format!("{} | {} | {}", line.word, line.says, line.takes));
            }
        });
        for s in seen {
            println!("{s}");
        }
    }

    /// Every research card says who it helps and everything it raises, and it fits.
    #[test]
    fn every_research_card_says_what_it_does() {
        let setup = cards::setups().iter().find(|s| s.id == "workshops").unwrap();
        let of = |k: &str, w: &str| {
            let l = research_lines(&Study::new(k, w).unwrap(), Some(setup)).remove(0);
            format!("{} | {} | {}", l.word, l.says, l.takes)
        };
        assert_eq!(of("fury", "fiery"), "FURY | FIERY CARDS DEAL 30% MORE DAMAGE | ");
        assert_eq!(of("family_haste", "dinosaurs"), "HASTE | DINOSAURS MOVE 15% FASTER | ");
        assert_eq!(of("great_armor", ""), "ARMOR | ALL YOUR CARDS GET +12 TO EACH DEFENSE | NEEDS THE LAIR");
        assert_eq!(of("war_drums", ""), "WAR DRUMS | ALL YOUR CARDS DEAL 30% MORE DAMAGE AND MOVE 20% FASTER | NEEDS THE SANCTUM");
        for k in cards::study_kinds() {
            let who = match k.reach {
                Reach::Adjective => "venomous",
                Reach::Family => "amphibians",
                Reach::Everyone => "",
            };
            let l = research_lines(&Study::new(&k.id, who).unwrap(), Some(setup));
            assert_eq!(l.len(), 1);
            assert!(says_x(&l) + text_width(&l[0].says) + 20 + text_width(&l[0].takes) <= STRIP_W, "{}", l[0].says);
        }
    }

    /// A buff says who it's on and everything it raises, whatever the numbers.
    #[test]
    fn any_buff_reads_right() {
        let says = |t: &str| ability(&toml::from_str::<Ability>(&format!("kind = \"buff\"\nname = \"UP\"\n{t}")).unwrap());
        assert_eq!(says("on = \"self\"\nduration = 1\nraises = { attack_range = 1 }"), "REACHES 1 TILE FARTHER FOR 1 SECOND");
        assert_eq!(
            says("on = \"ally\"\nrange = 5\nduration = 8\nraises = { damage_percent = 20, move_speed_percent = 30, attack_speed_percent = 30, health_regen = 2 }"),
            "AN ALLY DEALS 20% MORE DAMAGE, MOVES AND ATTACKS 30% FASTER AND HEALS 2 HEALTH A SECOND FOR 8 SECONDS"
        );
        assert_eq!(
            says("on = \"area\"\nrange = 5\nradius = 2\nduration = 8\nraises = { melee_defense = 10, ranged_defense = 20 }"),
            "ALLIES WITHIN 2 TILES OF A SPOT GET +10 MELEE DEFENSE AND +20 RANGED DEFENSE FOR 8 SECONDS"
        );
        assert_eq!(says("on = \"aura\"\nradius = 3\nraises = { special_defense = 10, melee_defense = 10, ranged_defense = 10 }"), "ALLIES WITHIN 3 TILES ALWAYS GET +10 TO EACH DEFENSE");
    }
}
