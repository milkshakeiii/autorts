//! Cards: the deckbuilding layer over the army builder, and the rules of **the card draft**, a
//! mode of its own (the client's `mode.rs` lists them all).
//!
//! Henry, 2026-12-19: "We need to split army building into two conceptual levels. 1. The
//! stats, points, and wires based system we have now in its full granularity, which is the
//! true underlying system that we, the developers, balance, improve, and build in. ... 2. A
//! fun "deckbuilding" layer that is visible from the start. ... Your "deck" for now means the
//! same thing as the socket-based building system, but there's no maximum points for each
//! socket anymore. Instead how many points you have in each socket is just determined by the
//! rarity of the card you drafted." And: "The unit's sprite, its color palette, and its
//! rarity come together to deterministically determine its stats."
//!
//! A card is a creature (its sprite), a palette and a rarity, and `Cards::unit` makes its
//! unit: an ordinary `Unit`, priced by the points rules like any other. The steps, all
//! *Claude's draft* (design/cards.md has them with their reasons; every number is a lever in
//! `data/cards/cards.toml`):
//!
//! 1. The creature gives the body: its size (which is its supply), speed, sight, how it
//!    attacks, how tough it is for its damage, its defenses.
//! 2. The palette gives one trait (a splash, poison, a slow, more defense, more speed...) and
//!    the two skin colours. The Wild palette gives none.
//! 3. The rarity gives the points, the build time, how deep in the buildings it is, and how
//!    many of the creature's abilities the card has.
//! 4. Health and damage are scaled up together until the unit, at the least price the points
//!    rules allow, comes to exactly its rarity's points. So a trait or an ability is paid for
//!    in health and damage, and a card with neither has the most of both.
//!
//! A deck (`Deck`) is a setup, a worker and cards, and `faction` makes it a team: the hall and
//! depot of `data/cards/base.toml` and the setup's buildings (`data/cards/setups.toml`), with
//! the cards as their units.
//!
//! On a setup with places for them, some of the cards are research cards (`Study`;
//! `data/cards/research.toml`): each raises a stat or two of every unit of one adjective, one
//! family or the whole deck, once it's been researched in the match.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use serde::Deserialize;

use crate::art::{BUILDING_PICTURES, BuildingPicture, BuildingRole};
use crate::data::{
    Ability, Area, AreaShape, Attack, AttackType, Building, Cost, Defenses, Effect, Faction, MIN_SPEED, MOST_DEFENSE, MOST_RANGE, Mana, Movement, RULES_TOML, Research, ResearchEffect, Rules, Stat, Targets,
    Unit,
};
use crate::points::{self, Discount, Flag, Floors, Levers};
use crate::rng::Rng;

const CARDS_TOML: &str = include_str!("../../../data/cards/cards.toml");
const BASE_TOML: &str = include_str!("../../../data/cards/base.toml");
const SETUPS_TOML: &str = include_str!("../../../data/cards/setups.toml");
const RESEARCH_TOML: &str = include_str!("../../../data/cards/research.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
}

impl Rarity {
    pub const ALL: [Rarity; 3] = [Rarity::Common, Rarity::Uncommon, Rarity::Rare];

    pub fn word(self) -> &'static str {
        match self {
            Rarity::Common => "common",
            Rarity::Uncommon => "uncommon",
            Rarity::Rare => "rare",
        }
    }
}

/// What a rarity gives every card of it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tier {
    /// The unit's points, after its discounts.
    pub points: f64,
    /// Seconds.
    pub build_time: f64,
    /// How many buildings have to go up before one can be trained, in every setup.
    pub depth: u32,
    /// How many of its creature's abilities it has, from the first.
    pub abilities: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tiers {
    common: Tier,
    uncommon: Tier,
    rare: Tier,
}

/// What a palette does to a unit.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Trait {
    None,
    /// Its attack hits everything within the radius of its target, as a special attack
    /// (the game's rule: "area attacks are special").
    Splash { radius: f64 },
    /// Each hit does this share of its damage again as poison, over the time to its next
    /// attack. (No longer: the points rules count a poison as if one ran at a time, and the
    /// game runs every hit's, so a longer one would be worth more than it's priced.)
    Poison { share: f64 },
    Slow { move_percent: f64, attack_percent: f64, duration: f64 },
    Weaken { defense_percent: f64, attack_percent: f64, duration: f64, max_stacks: u32 },
    /// Added to each of the three defenses.
    Defense { add: f64 },
    /// Moves defense from one kind of attack to another (design/cards.md, P2): each is
    /// added to its defense after the tilt, or taken off it where it's below 0.
    Shift { melee: f64, ranged: f64, special: f64 },
    /// Percent faster.
    Speed { percent: f64 },
    /// Percent of its health mended a second.
    Regen { percent: f64 },
    /// Its trait is its price: it costs the lowest the points rules allow, where every
    /// other card costs more (`Price`), so it's cheaper and weaker. Henry, 2026-12-20: "where
    /// other adjectives spend that on making the unit better, this could spend it on making
    /// the unit cheaper", and "it would make more sense to have other adjectives not be at
    /// the minimum".
    Thrift,
    /// Sees invisible units within its sight (P4).
    Detect,
    /// Invisible until it attacks, and again this many seconds after (P5).
    Veil { again: f64 },
    /// Trains in this much of its rarity's build time, where every other card takes all of it
    /// (P7), or in the least the points rules allow a unit so strong, in whole seconds.
    Rapid { percent: f64 },
    /// Climbs cliffs (P8).
    Climb,
    /// Sees this many tiles farther (P9).
    Sight { add: f64 },
}

/// What a card costs, against the lowest price the points rules allow for it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    /// Every card but a Lost one costs this share more than the lowest price. The
    /// rules count it against the card, so it gets more health and damage for it.
    pub above_lowest: f64,
    /// How much lower the lowest price is, and the least build time, for each building a
    /// card is past the first (`deeper` in the points rules' levers, which is 0 for every
    /// team but a deck).
    pub deeper: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub id: String,
    /// The adjective: "Fiery".
    pub name: String,
    /// Main colour 1 and 2, by the skins' names; without them, as drawn.
    #[serde(default)]
    pub skin: Option<String>,
    #[serde(default)]
    pub skin2: Option<String>,
    /// The trait's word on the card.
    #[serde(default)]
    pub label: Option<String>,
    pub gives: Trait,
    /// The least rarity it comes at, where its trait would take too much of a lesser card
    /// (design/cards.md, "The algorithm", 4: "detection not at common").
    #[serde(default)]
    pub from: Option<Rarity>,
    /// Its tilt: steps toward or away from each stat, the same at every rarity.
    #[serde(default)]
    pub tilt: Tilt,
}

/// A palette's tilt (design/cards.md, "The algorithm", 3): steps toward (more than 0) or away
/// from (less) each of five stats, the same at every rarity. It moves power between them and
/// adds none: health and damage are scaled after it until the card comes to its rarity's
/// points. Henry, 2026-12-20: "palettes should have tilt values for health, damage, range,
/// defenses, and (lesser effect) speed too". A range step does nothing for a melee attack,
/// whose reach is fixed by rule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tilt {
    #[serde(default)]
    pub health: f64,
    #[serde(default)]
    pub damage: f64,
    #[serde(default)]
    pub range: f64,
    #[serde(default)]
    pub defenses: f64,
    #[serde(default)]
    pub speed: f64,
}

/// What one step of a palette's tilt does to each stat: health, damage, range and speed are
/// times (1 + this) a step, and defenses are this many more a step.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steps {
    pub health: f64,
    pub damage: f64,
    pub range: f64,
    pub defenses: f64,
    pub speed: f64,
}

/// How a creature's range and speed grow with its card, beside its health and damage
/// (design/cards.md, "The algorithm", 2 and 6). Each is the creature's as written at its
/// uncommon Wild card, and times (its card's scale ÷ that card's) to this power at the
/// others: 0 never grows, 1 grows as health and damage do. Henry, 2026-12-20: "creatures
/// should also have range and a little bit of speed as part of their tilt". Range grows
/// only for an attack out of melee, whose reach is fixed by rule.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grows {
    #[serde(default)]
    pub range: f64,
    #[serde(default)]
    pub speed: f64,
}

/// A creature's attack, but for its damage, which the card's points decide.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strike {
    #[serde(rename = "type")]
    pub kind: AttackType,
    pub cooldown: f64,
    pub range: f64,
    #[serde(default)]
    pub min_range: f64,
    pub targets: Targets,
    #[serde(default)]
    pub area: Option<Area>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Creature {
    /// The form it's drawn as (`art::forms`).
    pub sprite: String,
    pub name: String,
    /// Its sprite's size in tiles, and the least supply it takes.
    pub size: u32,
    #[serde(default)]
    pub flies: bool,
    pub speed: f64,
    pub sight: f64,
    /// Health for each point of damage a second.
    pub tough: f64,
    /// The rarity from which it climbs cliffs, if it learns to (a walker only). Henry,
    /// 2026-12-20: "I'm good with having those 5 be able to learn to climb. Some when
    /// uncommon some only when rare?", and of Claude's split, "Use that split".
    #[serde(default)]
    pub climbs_from: Option<Rarity>,
    /// It has nothing drawn to get up a cliff with: no jump, and no flying form whose take-off
    /// and landing could be one. So it never climbs.
    #[serde(default)]
    pub earthbound: bool,
    /// Another creature it's a second form of, by its sprite: each can turn into the other,
    /// whatever their palettes (Henry, 2026-12-20: "must be same palette or sprite-linked like
    /// robots and beetle flying forms").
    #[serde(default)]
    pub form_of: Option<String>,
    /// Nothing trains it: it's only dealt for a place another card turns into.
    #[serde(default)]
    pub only_form: bool,
    /// How its range and speed grow with its card.
    #[serde(default)]
    pub grows: Grows,
    pub defenses: Defenses,
    pub attack: Strike,
    /// An uncommon has the first, a rare both.
    pub abilities: Vec<Ability>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cards {
    mana: Mana,
    pub price: Price,
    pub tilt: Steps,
    rarity: Tiers,
    #[serde(rename = "palette")]
    pub palettes: Vec<Palette>,
    #[serde(rename = "creature")]
    pub creatures: Vec<Creature>,
}

/// A card: a creature by its sprite, a palette by its id, and a rarity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Card {
    pub creature: String,
    pub palette: String,
    pub rarity: Rarity,
}

impl Card {
    pub fn new(creature: &str, palette: &str, rarity: Rarity) -> Card {
        Card { creature: creature.into(), palette: palette.into(), rarity }
    }

    /// Its unit's id.
    pub fn id(&self) -> String {
        format!("{}_{}_{}", self.palette, self.creature, self.rarity.word())
    }

    /// The card a unit's id is from, if it's from one.
    pub fn of(id: &str) -> Option<Card> {
        let (front, word) = id.rsplit_once('_')?;
        let rarity = Rarity::ALL.into_iter().find(|r| r.word() == word)?;
        let all = cards();
        all.palettes.iter().find_map(|p| {
            let creature = front.strip_prefix(p.id.as_str())?.strip_prefix('_')?;
            all.creature(creature).map(|c| Card::new(&c.sprite, &p.id, rarity))
        })
    }
}

/// Who a research card helps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// Every card of one palette.
    Adjective,
    /// Every card of one family: the set its creature's sprite is drawn in.
    Family,
    /// Every card in the deck.
    Everyone,
}

/// What a research card adds: damage, speed and range in percent of each unit's own (range
/// only out of melee, whose reach is fixed by rule), and defenses in points on all three.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gives {
    #[serde(default)]
    pub damage: f64,
    #[serde(default)]
    pub defenses: f64,
    #[serde(default)]
    pub speed: f64,
    #[serde(default)]
    pub range: f64,
}

/// A kind of research card (`data/cards/research.toml`): all of it but which adjective or
/// family it helps.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudyKind {
    pub id: String,
    pub name: String,
    pub rarity: Rarity,
    pub reach: Reach,
    pub gives: Gives,
    pub cost: Cost,
    /// Seconds.
    pub time: f64,
}

/// The kinds of research card, read once.
pub fn study_kinds() -> &'static [StudyKind] {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        research: Vec<StudyKind>,
    }
    static K: OnceLock<Vec<StudyKind>> = OnceLock::new();
    K.get_or_init(|| toml::from_str::<File>(RESEARCH_TOML).expect("data/cards/research.toml reads").research)
}

/// A creature's family: the set its sprite is drawn in ("dinosaurs").
pub fn family(sprite: &str) -> &'static str {
    let flies = cards().creature(sprite).is_some_and(|c| c.flies);
    &crate::art::form(sprite, flies).set
}

/// Who a card that helps everyone helps, in its id.
const EVERYONE: &str = "everyone";

/// A research card: what it does, and who it helps.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Study {
    /// The id of its `StudyKind`.
    pub kind: String,
    /// A palette's id, a family, or "everyone".
    pub who: String,
}

impl Study {
    /// The card of a kind for a palette (by its id) or a family; one for everyone needs no
    /// `who`. None if there's no such kind, palette or family.
    pub fn new(kind: &str, who: &str) -> Option<Study> {
        let all = cards();
        let ok = match study_kinds().iter().find(|k| k.id == kind)?.reach {
            Reach::Adjective => all.palette(who).is_some(),
            Reach::Family => all.creatures.iter().any(|c| family(&c.sprite) == who),
            Reach::Everyone => who.is_empty() || who == EVERYONE,
        };
        ok.then(|| Study { kind: kind.into(), who: if who.is_empty() { EVERYONE.into() } else { who.into() } })
    }

    /// Its research's id in a deck's team.
    pub fn id(&self) -> String {
        format!("{}_{}", self.who, self.kind)
    }

    /// The card a research's id is from, if it's from one.
    pub fn of(id: &str) -> Option<Study> {
        study_kinds().iter().find_map(|k| Study::new(&k.id, id.strip_suffix(k.id.as_str())?.strip_suffix('_').filter(|w| !w.is_empty())?))
    }

    pub fn kind(&self) -> &'static StudyKind {
        study_kinds().iter().find(|k| k.id == self.kind).expect("a research card is of a kind there is")
    }

    pub fn rarity(&self) -> Rarity {
        self.kind().rarity
    }

    /// The word for who it helps, before its name: "Fiery", "Dinosaur", "Everyone".
    pub fn who_word(&self) -> String {
        match self.kind().reach {
            Reach::Adjective => cards().palette(&self.who).map_or(self.who.clone(), |p| p.name.clone()),
            Reach::Family | Reach::Everyone => {
                let word = self.who.trim_end_matches('s');
                word[..1].to_uppercase() + &word[1..]
            }
        }
    }

    /// "Fiery fury", "Dinosaur haste"; for everyone's, its name alone.
    pub fn name(&self) -> String {
        let k = self.kind();
        if k.reach == Reach::Everyone { k.name.clone() } else { format!("{} {}", self.who_word(), k.name.to_lowercase()) }
    }

    /// Whether it helps a card's unit.
    pub fn helps(&self, card: &Card) -> bool {
        match self.kind().reach {
            Reach::Adjective => card.palette == self.who,
            Reach::Family => family(&card.creature) == self.who,
            Reach::Everyone => true,
        }
    }

    /// Its research in a team with these units, needing `requires` besides its building.
    fn research(&self, units: &[Unit], requires: Vec<String>) -> Research {
        let k = self.kind();
        let mut effects = Vec::new();
        for u in units.iter().filter(|u| Card::of(&u.id).is_some_and(|c| self.helps(&c))) {
            let mut add = |stat, x: f64| {
                if x > 0.0 {
                    effects.push(ResearchEffect { units: vec![u.id.clone()], stat, add: round_to(x, 3) });
                }
            };
            let a = u.attacks.first();
            add(Stat::Damage, a.map_or(0.0, |a| a.damage) * k.gives.damage / 100.0);
            add(Stat::Defense, k.gives.defenses);
            add(Stat::Speed, u.speed * k.gives.speed / 100.0);
            add(Stat::Range, a.filter(|a| a.kind != AttackType::Melee).map_or(0.0, |a| a.range) * k.gives.range / 100.0);
        }
        Research { id: self.id(), name: self.name(), cost: k.cost, time: k.time, levels: 1, cost_per_level: Cost::default(), requires, effects, socket: None }
    }
}

/// One of a deck's cards: a unit's or a research's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Unit(Card),
    Research(Study),
}

impl Pick {
    pub fn rarity(&self) -> Rarity {
        match self {
            Pick::Unit(c) => c.rarity,
            Pick::Research(s) => s.rarity(),
        }
    }

    /// Its unit's or its research's id.
    pub fn id(&self) -> String {
        match self {
            Pick::Unit(c) => c.id(),
            Pick::Research(s) => s.id(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            Pick::Unit(c) => cards().name(c),
            Pick::Research(s) => s.name(),
        }
    }

    pub fn unit(&self) -> Option<&Card> {
        if let Pick::Unit(c) = self { Some(c) } else { None }
    }
}

/// A card's unit, and the numbers it was made from: its scale, health, damage a second, how
/// far its range and speed grew, supply and cost.
struct Solved {
    unit: Unit,
    k: f64,
    #[cfg_attr(not(test), allow(dead_code))]
    health: f64,
    #[cfg_attr(not(test), allow(dead_code))]
    dps: f64,
    #[cfg_attr(not(test), allow(dead_code))]
    g: f64,
    #[cfg_attr(not(test), allow(dead_code))]
    supply: f64,
    #[cfg_attr(not(test), allow(dead_code))]
    cost: Cost,
}

/// A unit's price by the points rules, as `points::report` works it out for a unit that
/// gathers nothing.
pub struct Priced {
    pub points: f64,
    pub raw: f64,
    pub combat: f64,
    pub abilities: f64,
    pub discount: Discount,
    pub flags: Vec<Flag>,
}

pub fn price(l: &Levers, u: &Unit, depth: u32) -> Priced {
    let combat = points::unit_combat(l, u) * l.scale;
    let (mut roles, mut abilities) = (0.0, 0.0);
    for a in &u.abilities {
        let (r, b) = points::ability_part(l, u, a, combat);
        roles += r;
        abilities += b;
    }
    let raw = combat + abilities + roles;
    let mut flags = Vec::new();
    let discount = points::discounts(l, raw, abilities, l.deep(depth), u.cost, Some(u.supply), u.build_time, depth, &Floors::default(), &mut flags);
    Priced { points: raw * discount.mult, raw, combat, abilities, discount, flags }
}

/// The points rules a deck's units are priced by: every team's, but that a unit deeper in
/// the tech tree may cost less (`Price::deeper`).
pub fn levers() -> &'static Levers {
    static L: OnceLock<Levers> = OnceLock::new();
    L.get_or_init(|| {
        let mut l = Levers::standard();
        l.discounts.deeper = cards().price.deeper;
        l
    })
}

fn rules() -> Rules {
    Rules::parse(RULES_TOML).expect("data/rules.toml parses")
}

/// The cards' levers, read once.
pub fn cards() -> &'static Cards {
    static C: OnceLock<Cards> = OnceLock::new();
    C.get_or_init(|| toml::from_str(CARDS_TOML).expect("data/cards/cards.toml reads"))
}

/// A deck's setup (`data/cards/setups.toml`; design/cards.md, S): the buildings a deck has,
/// and which picks are trained at each.
#[derive(Debug, Clone)]
pub struct DeckSetup {
    pub id: String,
    pub name: String,
    /// The hall, the depot and the setup's buildings, with all three workers and no cards.
    pub base: Faction,
    /// In the order the board shows them.
    pub groups: Vec<Group>,
}

/// The picks trained, or researched, at one building, or that others turn into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// For what others turn into, the building that trains those.
    pub at: String,
    /// They're research cards.
    pub research: bool,
    /// The building that opens them, where it isn't the one that trains them.
    pub needs: Option<String>,
    /// By their places in `DRAFT`.
    pub picks: Vec<usize>,
    /// Nothing trains these: each is what the pick in the same place here turns into. Empty
    /// for the rest.
    pub from: Vec<usize>,
}

impl Group {
    /// The building that has to go up before these can be trained.
    pub fn opened_by(&self) -> &str {
        self.needs.as_ref().unwrap_or(&self.at)
    }
}

impl DeckSetup {
    /// The group a pick is in.
    pub fn group(&self, pick: usize) -> &Group {
        self.groups.iter().find(|g| g.picks.contains(&pick)).expect("every pick is in a group")
    }

    pub fn building(&self, id: &str) -> Option<&Building> {
        self.base.buildings.iter().find(|b| b.id == id)
    }

    /// Whether a pick is a research card.
    pub fn is_research(&self, pick: usize) -> bool {
        self.group(pick).research
    }

    /// The pick that turns into this one, if this one is a form.
    pub fn changes_from(&self, pick: usize) -> Option<usize> {
        let g = self.group(pick);
        g.picks.iter().position(|&p| p == pick).and_then(|i| g.from.get(i)).copied()
    }

    /// The pick this one turns into, if it turns into one.
    pub fn changes_into(&self, pick: usize) -> Option<usize> {
        self.groups.iter().find_map(|g| g.from.iter().position(|&p| p == pick).map(|i| g.picks[i]))
    }

    /// The building that opens the units of a rarity, which a research card of that rarity
    /// needs as well.
    pub fn opens_rarity(&self, r: Rarity) -> Option<&str> {
        self.groups.iter().find(|g| !g.research && g.picks.iter().any(|&p| DRAFT[p] == r)).map(|g| g.opened_by())
    }

    /// The setups the file describes.
    fn parse(base: &str, setups: &str) -> Result<Vec<DeckSetup>, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            setup: Vec<Written>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Written {
            id: String,
            name: String,
            /// What its Hall costs, where that isn't the base's.
            hall_cost: Option<Cost>,
            building: Vec<toml::Table>,
            group: Vec<WrittenGroup>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct WrittenGroup {
            /// Left out where there's a `from`.
            at: Option<String>,
            #[serde(default)]
            research: bool,
            needs: Option<String>,
            /// From 1.
            picks: Vec<usize>,
            /// From 1 as well.
            #[serde(default)]
            from: Vec<usize>,
        }
        let file: File = toml::from_str(setups).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for w in file.setup {
            // The base with the setup's buildings after its own, and the workers building all
            // of them.
            let mut t: toml::Table = toml::from_str(base).map_err(|e| e.to_string())?;
            let own: Vec<toml::Value> = w.building.iter().filter_map(|b| b.get("id").cloned()).collect();
            t.get_mut("building").and_then(|b| b.as_array_mut()).ok_or("the base has no buildings")?.extend(w.building.into_iter().map(toml::Value::Table));
            for u in t.get_mut("unit").and_then(|u| u.as_array_mut()).ok_or("the base has no workers")? {
                for a in u.get_mut("ability").and_then(|a| a.as_array_mut()).into_iter().flatten() {
                    if let Some(bs) = a.get_mut("buildings").and_then(|b| b.as_array_mut()) {
                        bs.extend(own.iter().cloned());
                    }
                }
            }
            if let Some(cost) = w.hall_cost {
                let hall = t["building"].as_array_mut().and_then(|bs| bs.iter_mut().find(|b| b.get("start_count").is_some())).and_then(|b| b.as_table_mut()).ok_or("the base has no hall")?;
                hall.insert("cost".into(), toml::Value::try_from(cost).map_err(|e| e.to_string())?);
            }
            let text = toml::to_string(&t).map_err(|e| e.to_string())?;
            let mut base = crate::teams::from_outline(&text, levers(), &rules()).map_err(|e| format!("{}: {e}", w.id))?.0;
            // (What others turn into goes with the building that trains those.)
            let trainers: Vec<(String, Vec<usize>)> = w.group.iter().filter_map(|g| g.at.clone().map(|at| (at, g.picks.clone()))).collect();
            let mut groups: Vec<Group> = Vec::new();
            for g in w.group {
                let at = match (g.at, g.from.first()) {
                    (Some(at), None) => at,
                    (None, Some(first)) if g.from.len() == g.picks.len() && g.needs.is_some() => {
                        let at = trainers.iter().find(|t| t.1.contains(first)).map(|t| t.0.clone());
                        at.filter(|a| g.from.iter().all(|p| trainers.iter().any(|t| t.0 == *a && t.1.contains(p)))).ok_or_else(|| format!("{}: one building has to train picks {:?}", w.id, g.from))?
                    }
                    _ => return Err(format!("{}: a group is either at a building, or from as many picks as it has with what it needs", w.id)),
                };
                if g.from.iter().zip(&g.picks).any(|(from, into)| from <= into) {
                    return Err(format!("{}: what a card turns into is picked before it", w.id));
                }
                let place = |ps: Vec<usize>| ps.into_iter().map(|p| p - 1).collect();
                groups.push(Group { at, research: g.research, needs: g.needs, picks: place(g.picks), from: place(g.from) });
            }
            dress(&mut base, &Look::default())?;
            out.push(DeckSetup { id: w.id, name: w.name, base, groups });
        }
        Ok(out)
    }
}

/// The setups a deck can have, read once.
pub fn setups() -> &'static [DeckSetup] {
    static S: OnceLock<Vec<DeckSetup>> = OnceLock::new();
    S.get_or_init(|| DeckSetup::parse(BASE_TOML, SETUPS_TOML).expect("data/cards/setups.toml reads"))
}

/// The worker choices: the same in every setup, but for what they can build.
pub fn workers() -> &'static [Unit] {
    &setups()[0].base.units
}

/// How a deck's buildings are drawn: the pictures chosen for them, by their ids, each by its
/// name. One with none chosen has the first of its `pictures`. (Henry, 2026-12-25: "let
/// people select each building separately for now among buildings of that size".)
pub type Look = BTreeMap<String, String>;

/// What a building of a deck's team is.
pub fn role(f: &Faction, b: &Building) -> BuildingRole {
    let trained: Vec<&Unit> = b.trains.iter().filter_map(|t| f.units.iter().find(|u| u.id == *t)).collect();
    let flies = |u: &Unit| u.movement.contains(&Movement::Fly);
    if !b.dropoff.is_empty() {
        BuildingRole::Hall
    } else if trained.is_empty() {
        if b.supply_provided > 0.0 { BuildingRole::Supply } else { BuildingRole::Research }
    } else if trained.iter().all(|u| flies(u)) {
        BuildingRole::Flying
    } else if trained.iter().any(|u| !flies(u) && crate::art::form(&u.sprite, false).radius as i32 >= crate::art::BIG_RADIUS) {
        BuildingRole::Heavy
    } else {
        BuildingRole::Training
    }
}

/// The units of a deck's team a building has to do with: those it trains, opens or has
/// research for. The Hall and the Depot have to do with them all.
fn related<'a>(f: &'a Faction, b: &'a Building) -> impl Iterator<Item = &'a Unit> {
    let all = matches!(role(f, b), BuildingRole::Hall | BuildingRole::Supply);
    let improves = |u: &Unit| b.research.iter().flat_map(|r| &r.effects).any(|e| e.units.contains(&u.id));
    f.units.iter().filter(move |u| all || b.trains.contains(&u.id) || u.requires.contains(&b.id) || improves(u))
}

/// The pictures a building of a deck's team can have: those of its size from the set of one
/// of the units it has to do with (Henry, 2026-12-25: "Maybe add a condition that one of the
/// units related to it should match the building type?"), or where none of those has one that
/// size, or it has to do with none, every one of its size. A set at a time, the set of the
/// most of its units first (then of the most of the deck's), and in each what's drawn for a
/// building like it first: so the first of all is the one it has unless another is chosen.
pub fn pictures(f: &Faction, b: &Building) -> Vec<&'static BuildingPicture> {
    let role = role(f, b);
    let count = |units: &mut dyn Iterator<Item = &Unit>| {
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        units.for_each(|u| *n.entry(family(&u.sprite)).or_default() += 1);
        n
    };
    let (near, all) = (count(&mut related(f, b)), count(&mut f.units.iter()));
    let of = |n: &BTreeMap<&str, usize>, p: &BuildingPicture| n.get(p.set).copied().unwrap_or(0);
    let mut out: Vec<&BuildingPicture> = BUILDING_PICTURES.iter().filter(|p| p.role.size() == role.size()).collect();
    if out.iter().any(|p| of(&near, p) > 0) {
        out.retain(|p| of(&near, p) > 0);
    }
    let place = |set: &str| BUILDING_PICTURES.iter().position(|p| p.set == set);
    out.sort_by_key(|p| (std::cmp::Reverse((of(&near, p), of(&all, p))), place(p.set), p.role != role));
    out
}

/// Gives each of a deck's buildings its picture, and the room it takes: the size of what
/// pictures are drawn for one like it (Henry, 2026-12-21: "the other buildings are weird too
/// so we can fix them when we do the full socket-based draft rule set").
fn dress(f: &mut Faction, look: &Look) -> Result<(), String> {
    let mut worn = Vec::new();
    for b in &f.buildings {
        let can = pictures(f, b);
        let p = match look.get(&b.id) {
            Some(name) => can.iter().find(|p| p.name == name).ok_or_else(|| format!("{} can't be drawn as {name}", b.name))?,
            None => can.first().ok_or_else(|| format!("no picture for {}", b.name))?,
        };
        worn.push((role(f, b).size(), p.name.to_string()));
    }
    for (b, (size, picture)) in f.buildings.iter_mut().zip(worn) {
        b.size = size;
        b.sprite = Some(picture);
    }
    Ok(())
}

/// The rarity of the cards a building of a deck's team opens: those it trains, or, if it
/// trains none, those that can't be trained without it.
pub fn opens(f: &Faction, building: &str) -> Option<Rarity> {
    let of = |id: &str| Card::of(id).map(|c| c.rarity);
    let b = f.buildings.iter().find(|b| b.id == building)?;
    if b.start_count > 0 {
        return None;
    }
    b.trains.iter().find_map(|t| of(t)).or_else(|| f.units.iter().filter(|u| u.requires.iter().any(|r| r == building)).find_map(|u| of(&u.id)))
}

fn round_to(x: f64, places: i32) -> f64 {
    let m = 10f64.powi(places);
    (x * m).round() / m
}

/// Up to the next multiple of 5 (costs on a card are fives).
fn ceil5(x: f64) -> u32 {
    (((x - 1e-6) / 5.0).ceil().max(0.0) * 5.0) as u32
}

/// Up to the next half (supply comes in halves).
fn half_up(x: f64) -> f64 {
    ((x - 1e-9) * 2.0).ceil() / 2.0
}

/// The most damage a second the scaling tries: far past any card.
const MOST: f64 = 2e3;

/// The `x` between `lo` and `hi` where a rising `f` comes to `target`.
fn solve(lo: f64, hi: f64, target: f64, f: impl Fn(f64) -> f64) -> Result<f64, String> {
    let (mut lo, mut hi) = (lo, hi);
    if f(lo) > target || f(hi) < target {
        return Err(format!("{target} points are out of reach (between {:.1} and {:.1})", f(lo), f(hi)));
    }
    for _ in 0..100 {
        let mid = (lo * hi).sqrt();
        if f(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok((lo * hi).sqrt())
}

impl Cards {
    pub fn tier(&self, r: Rarity) -> &Tier {
        match r {
            Rarity::Common => &self.rarity.common,
            Rarity::Uncommon => &self.rarity.uncommon,
            Rarity::Rare => &self.rarity.rare,
        }
    }

    pub fn palette(&self, id: &str) -> Option<&Palette> {
        self.palettes.iter().find(|p| p.id == id)
    }

    pub fn creature(&self, sprite: &str) -> Option<&Creature> {
        self.creatures.iter().find(|c| c.sprite == sprite)
    }

    /// Whether a palette goes with a creature at a rarity (design/cards.md, "The algorithm",
    /// 4): not under the palette's least rarity, and climbing only on a walker that has
    /// something to climb with and doesn't climb by itself at that rarity.
    pub fn goes(&self, c: &Creature, p: &Palette, r: Rarity) -> bool {
        p.from.is_none_or(|from| r >= from) && (p.gives != Trait::Climb || !(c.flies || c.earthbound || c.climbs_from.is_some_and(|from| r >= from)))
    }

    /// Every card there is: each creature in each palette that goes with it, at each rarity.
    pub fn all(&self) -> Vec<Card> {
        let mut out = Vec::new();
        for r in Rarity::ALL {
            for c in &self.creatures {
                for p in self.palettes.iter().filter(|p| self.goes(c, p, r)) {
                    out.push(Card::new(&c.sprite, &p.id, r));
                }
            }
        }
        out
    }

    /// A card's name: its palette's adjective and its creature.
    pub fn name(&self, card: &Card) -> String {
        match (self.palette(&card.palette), self.creature(&card.creature)) {
            (Some(p), Some(c)) => format!("{} {}", p.name, c.name),
            _ => card.id(),
        }
    }

    /// The tech depth of a card of this rarity: its building's, in every setup.
    pub fn depth(&self, r: Rarity) -> u32 {
        self.tier(r).depth
    }

    /// The card's unit with this much health and damage a second, at a supply and a cost:
    /// steps 1 to 3.
    /// `g` is how far its range and speed have grown: its scale ÷ its uncommon Wild card's.
    #[allow(clippy::too_many_arguments)]
    fn shaped(&self, card: &Card, (c, p): (&Creature, &Palette), health: f64, dps: f64, g: f64, supply: f64, cost: Cost) -> Unit {
        let tier = self.tier(card.rarity);
        let (t, step) = (&p.tilt, &self.tilt);
        let damage = dps * c.attack.cooldown;
        // Out of melee, the range grows with the card and leans with the palette; in melee
        // it's the rule's.
        let range = if c.attack.range < 1.0 {
            c.attack.range
        } else {
            round_to(c.attack.range * g.powf(c.grows.range) * (1.0 + step.range).powf(t.range), 1).min(MOST_RANGE)
        };
        let mut attack = Attack {
            kind: c.attack.kind,
            damage,
            cooldown: c.attack.cooldown,
            range,
            min_range: c.attack.min_range,
            targets: c.attack.targets,
            area: c.attack.area,
            effects: Vec::new(),
            note: None,
        };
        let lean = |d: f64| (d + step.defenses * t.defenses).clamp(0.0, MOST_DEFENSE);
        let mut defenses = Defenses { melee: lean(c.defenses.melee), ranged: lean(c.defenses.ranged), special: lean(c.defenses.special) };
        let mut speed = round_to(c.speed * g.powf(c.grows.speed) * (1.0 + step.speed).powf(t.speed), 2);
        let (mut regen, mut sight) = (0.0, c.sight);
        // An ability the palette gives, after the creature's own.
        let mut given: Option<Ability> = None;
        let word = || p.label.clone().unwrap_or_else(|| p.name.clone());
        match p.gives {
            Trait::None => {}
            Trait::Splash { radius } => {
                attack.kind = AttackType::Special;
                attack.area = Some(match attack.area {
                    Some(a) => Area { radius: a.radius + radius / 2.0, ..a },
                    None => Area { shape: AreaShape::Splash, radius, full_radius: None },
                });
            }
            Trait::Poison { share } => attack.effects.push(Effect::Poison { damage: share * damage, duration: c.attack.cooldown }),
            Trait::Slow { move_percent, attack_percent, duration } => attack.effects.push(Effect::Slow { move_percent, attack_percent, duration }),
            Trait::Weaken { defense_percent, attack_percent, duration, max_stacks } => {
                attack.effects.push(Effect::Weaken { defense_percent, attack_percent, duration, max_stacks })
            }
            Trait::Defense { add } => {
                let up = |d: f64| (d + add).min(MOST_DEFENSE);
                defenses = Defenses { melee: up(defenses.melee), ranged: up(defenses.ranged), special: up(defenses.special) };
            }
            Trait::Shift { melee, ranged, special } => {
                let by = |d: f64, x: f64| (d + x).clamp(0.0, MOST_DEFENSE);
                defenses = Defenses { melee: by(defenses.melee, melee), ranged: by(defenses.ranged, ranged), special: by(defenses.special, special) };
            }
            Trait::Speed { percent } => speed = round_to(speed * (1.0 + percent / 100.0), 2),
            Trait::Regen { percent } => regen = health * percent / 100.0,
            // Lost's price and Ready's build time are worked out with the rest (`solved_at`).
            Trait::Thrift | Trait::Climb | Trait::Rapid { .. } => {}
            Trait::Detect => given = Some(Ability::Detection { name: word(), research: None }),
            Trait::Veil { again } => given = Some(Ability::Invisibility { name: word(), mana_cost: 0.0, duration: None, cooldown: again, research: None }),
            Trait::Sight { add } => sight += add,
        }
        let mut movement = vec![if c.flies { Movement::Fly } else { Movement::Walk }];
        if p.gives == Trait::Climb || c.climbs_from.is_some_and(|from| card.rarity >= from) {
            movement.push(Movement::Climb);
        }
        let abilities: Vec<Ability> = c.abilities.iter().take(tier.abilities).cloned().chain(given).collect();
        let spends = abilities.iter().any(|a| a.mana_cost() > 0.0 || matches!(a, Ability::Heal { .. }));
        Unit {
            id: card.id(),
            name: self.name(card),
            health,
            health_regen: regen,
            mana: spends.then_some(self.mana),
            defenses,
            speed: speed.max(MIN_SPEED),
            movement,
            sight,
            sprite: c.sprite.clone(),
            supply,
            supply_provided: 0.0,
            cost,
            build_time: tier.build_time,
            requires: Vec::new(),
            start_count: 0,
            skin: p.skin.clone(),
            skin2: p.skin2.clone(),
            socket: None,
            lifetime: None,
            attacks: vec![attack],
            abilities,
            cost_rule_exempt: None,
            note: None,
        }
    }

    /// A card's unit (step 4): its health and damage scaled until it comes to exactly its
    /// rarity's points, at the least price the points rules allow, in fives, and the least
    /// supply (its size, or more if the rules ask it).
    pub fn unit(&self, card: &Card) -> Result<Unit, String> {
        self.unit_with(card, levers())
    }

    pub fn unit_with(&self, card: &Card, l: &Levers) -> Result<Unit, String> {
        self.solved(card, l).map(|s| s.unit)
    }

    /// A card's unit and how it was reached. Its range and speed grow from its uncommon Wild
    /// card's, which is worked out first with them as written.
    fn solved(&self, card: &Card, l: &Levers) -> Result<Solved, String> {
        let c = self.creature(&card.creature).ok_or_else(|| format!("no creature {}", card.creature))?;
        let reference = self.solved_at(&Card::new(&c.sprite, "wild", Rarity::Uncommon), l, None)?;
        self.solved_at(card, l, Some(reference.k))
    }

    /// `reference`: the scale at which range and speed are as written (none: always).
    fn solved_at(&self, card: &Card, l: &Levers, reference: Option<f64>) -> Result<Solved, String> {
        let c = self.creature(&card.creature).ok_or_else(|| format!("no creature {}", card.creature))?;
        let p = self.palette(&card.palette).ok_or_else(|| format!("no palette {}", card.palette))?;
        if !self.goes(c, p, card.rarity) {
            return Err(format!("{} doesn't come {}", self.name(card), card.rarity.word()));
        }
        let (target, depth) = (self.tier(card.rarity).points, self.depth(card.rarity));
        let name = self.name(card);
        // The palette's lean on health and damage, before they're scaled together.
        let (lean_h, lean_d) = ((1.0 + self.tilt.health).powf(p.tilt.health), (1.0 + self.tilt.damage).powf(p.tilt.damage));
        let grown = |k: f64| reference.map_or(1.0, |r| k / r);
        // Its build time: its rarity's, or a Ready card's share of it, a second more each time
        // the points rules want longer for a unit so strong.
        let time = Cell::new(match p.gives {
            Trait::Rapid { percent } => (self.tier(card.rarity).build_time * percent / 100.0).ceil(),
            _ => self.tier(card.rarity).build_time,
        });
        let shaped = |health: f64, dps: f64, g: f64, supply: f64, cost: Cost| Unit { build_time: time.get(), ..self.shaped(card, (c, p), health, dps, g, supply, cost) };
        let at = |k: f64, supply: f64, cost: Cost| shaped(c.tough * k * lean_h, k * lean_d, grown(k), supply, cost);
        let free = Cost::default();
        let mut supply = c.size as f64;
        // What it costs, against the lowest price: a Lost card the lowest, every other
        // card more.
        let above = if p.gives == Trait::Thrift { 1.0 } else { 1.0 + self.price.above_lowest };
        // Its cost at a size, that much above the lowest price for it there.
        let costed = |k: f64, supply: f64| {
            let fair = price(l, &at(k, supply, free), depth);
            let cost = if above > 1.0 {
                Cost { matter: (above * fair.discount.min_matter).round() as u32, energy: (above * fair.discount.min_energy).round() as u32 }
            } else {
                free
            };
            (fair, cost)
        };
        // A cost held from the round before: the least in fives, and five more matter each
        // time the damage that makes up for the rounding takes the unit past it.
        let mut held: Option<Cost> = None;
        for _ in 0..32 {
            let cost = match held {
                Some(cost) => cost,
                None => {
                    // At its price (a cost of nothing counts as the lowest).
                    let k = solve(1e-3, MOST, target, |k| {
                        let (_, cost) = costed(k, supply);
                        price(l, &at(k, supply, cost), depth).points
                    })
                    .map_err(|e| format!("{name}: {e}"))?;
                    let (fair, _) = costed(k, supply);
                    let need = half_up(fair.discount.min_supply.unwrap_or(0.0));
                    if need > supply + 1e-9 {
                        supply = need;
                        continue;
                    }
                    // In fives, which costs a little more: more health and damage make it up.
                    Cost { matter: ceil5(above * fair.discount.min_matter), energy: ceil5(above * fair.discount.min_energy) }
                }
            };
            let k = solve(1e-3, MOST, target, |k| price(l, &at(k, supply, cost), depth).points).map_err(|e| format!("{name}: {e}"))?;
            // Whole health, and the damage that brings it to the points exactly (to the
            // thousandth, as fine as the game counts damage).
            let (health, g) = ((c.tough * k * lean_h).round().max(1.0), grown(k));
            let dps = solve(1e-3, MOST, target, |d| price(l, &shaped(health, d, g, supply, cost), depth).points).map_err(|e| format!("{name}: {e}"))?;
            let mut u = shaped(health, dps, g, supply, cost);
            u.health_regen = round_to(u.health_regen, 3);
            for a in &mut u.attacks {
                a.damage = round_to(a.damage, 3);
                for e in &mut a.effects {
                    if let Effect::Poison { damage, .. } = e {
                        *damage = round_to(*damage, 3);
                    }
                }
            }
            let made = price(l, &u, depth);
            if made.discount.min_supply.is_some_and(|s| s > supply + 1e-9) {
                (supply, held) = (supply + 0.5, None);
                continue;
            }
            if matches!(p.gives, Trait::Rapid { .. }) && made.discount.min_time > time.get() + 1e-9 {
                time.set(time.get() + 1.0);
                held = None;
                continue;
            }
            if made.flags.iter().any(|f| matches!(f, Flag::Matter { .. })) {
                held = Some(Cost { matter: cost.matter + 5, ..cost });
                continue;
            }
            if let Some(f) = made.flags.iter().find(|f| f.breaks_rule()) {
                return Err(format!("{name}: {f}"));
            }
            if (made.points - target).abs() > 0.02 {
                return Err(format!("{name}: {:.2} points, not {target}", made.points));
            }
            return Ok(Solved { unit: u, k, health, dps, g, supply, cost });
        }
        Err(format!("{name}: its supply and cost don't settle"))
    }

    /// Whether two creatures are two forms of one.
    pub fn linked(&self, a: &str, b: &str) -> bool {
        let of = |x: &str, y: &str| self.creature(x).and_then(|c| c.form_of.as_deref()) == Some(y);
        of(a, b) || of(b, a)
    }

    /// Whether a card can turn into another: one of the same palette, or its creature's
    /// other form (Henry's rule), and by *Claude's*, never the same creature, never a smaller
    /// one, not from the air to the ground (it could be over a cliff), and never one that
    /// costs less of either resource or is trained as fast, as the change costs and takes the
    /// difference.
    pub fn turns_into(&self, from: &Card, to: &Card) -> bool {
        let (Some(a), Some(b)) = (self.creature(&from.creature), self.creature(&to.creature)) else { return false };
        if a.sprite == b.sprite || a.only_form || !(from.palette == to.palette || self.linked(&a.sprite, &b.sprite)) || a.size > b.size || (a.flies && !b.flies) {
            return false;
        }
        let (Some((a, a_time)), Some((b, b_time))) = (self.cost(from), self.cost(to)) else { return false };
        a.matter < b.matter && a.energy <= b.energy && a_time < b_time
    }

    /// What a card's unit costs and how long it takes to train. Each is worked out once: a
    /// place that others turn into asks for a hundred of them.
    fn cost(&self, card: &Card) -> Option<(Cost, f64)> {
        static KNOWN: Mutex<BTreeMap<Card, Option<(Cost, f64)>>> = Mutex::new(BTreeMap::new());
        if let Some(known) = KNOWN.lock().unwrap().get(card) {
            return *known;
        }
        let made = self.unit(card).ok().map(|u| (u.cost, u.build_time));
        KNOWN.lock().unwrap().insert(card.clone(), made);
        made
    }

    /// The cards of a rarity that can turn into one, but for those in `taken`.
    fn changers(&self, to: &Card, rarity: Rarity, taken: &[Card]) -> Vec<Card> {
        let mut out = Vec::new();
        for c in &self.creatures {
            for p in self.palettes.iter().filter(|p| p.id == to.palette || self.linked(&c.sprite, &to.creature)) {
                let card = Card::new(&c.sprite, &p.id, rarity);
                if self.goes(c, p, rarity) && !taken.contains(&card) && self.turns_into(&card, to) {
                    out.push(card);
                }
            }
        }
        out
    }

    /// `n` cards of a rarity to choose from for a place that cards of another turn into: as
    /// `offer`'s, with the creatures that are only forms among them, and each with enough
    /// cards that can turn into it to choose from next.
    pub fn offer_into(&self, rng: &mut Rng, rarity: Rarity, from: Rarity, n: usize, taken: &[Card]) -> Vec<Card> {
        let enough = |card: &Card| {
            let mut kinds: Vec<String> = self.changers(card, from, taken).into_iter().map(|c| c.creature).collect();
            kinds.dedup();
            kinds.len() >= n
        };
        self.deal(rng, rarity, n, taken, &self.creatures.iter().collect::<Vec<_>>(), enough)
    }

    /// `n` cards of a rarity that can turn into a card, each a different creature: its other
    /// form always one of them, if it has one that can.
    pub fn offer_from(&self, rng: &mut Rng, to: &Card, rarity: Rarity, n: usize, taken: &[Card]) -> Vec<Card> {
        let mut can = self.changers(to, rarity, taken);
        let mut out: Vec<Card> = Vec::new();
        let forms: Vec<Card> = can.iter().filter(|c| self.linked(&c.creature, &to.creature)).cloned().collect();
        if !forms.is_empty() {
            out.push(forms[rng.below(forms.len() as u64) as usize].clone());
        }
        can.retain(|c| !self.linked(&c.creature, &to.creature));
        while out.len() < n && !can.is_empty() {
            let c = can.swap_remove(rng.below(can.len() as u64) as usize);
            if !out.iter().any(|o| o.creature == c.creature) {
                out.push(c);
            }
        }
        // (So the other form isn't always the first.)
        for i in (1..out.len()).rev() {
            out.swap(i, rng.below(i as u64 + 1) as usize);
        }
        out
    }

    /// `n` cards of a rarity to choose from, each a different creature, none of them in
    /// `taken`.
    pub fn offer(&self, rng: &mut Rng, rarity: Rarity, n: usize, taken: &[Card]) -> Vec<Card> {
        self.deal(rng, rarity, n, taken, &self.creatures.iter().filter(|c| !c.only_form).collect::<Vec<_>>(), |_| true)
    }

    fn deal(&self, rng: &mut Rng, rarity: Rarity, n: usize, taken: &[Card], creatures: &[&Creature], fits: impl Fn(&Card) -> bool) -> Vec<Card> {
        let mut out: Vec<Card> = Vec::new();
        for _ in 0..1000 {
            if out.len() >= n {
                break;
            }
            let c = creatures[rng.below(creatures.len() as u64) as usize];
            let p = &self.palettes[rng.below(self.palettes.len() as u64) as usize];
            if !self.goes(c, p, rarity) {
                continue;
            }
            let card = Card::new(&c.sprite, &p.id, rarity);
            if !taken.contains(&card) && !out.iter().any(|o| o.creature == card.creature) && fits(&card) {
                out.push(card);
            }
        }
        out
    }
}

/// The draft (Henry, 2026-12-19: "choose a rare, choose 2 uncommons, 3 commons, repeat
/// twice"): each pick's rarity, in order. Twelve cards.
pub const DRAFT: [Rarity; 12] = {
    use Rarity::*;
    [Rare, Uncommon, Uncommon, Common, Common, Common, Rare, Uncommon, Uncommon, Common, Common, Common]
};

/// How many cards each pick is chosen from. *Claude's choice.*
pub const OFFERED: usize = 3;

/// How many of an adjective's or a family's cards a deck has before research for it is
/// offered. *Claude's choice.*
const ENOUGH: usize = 2;

/// Research cards of a rarity to choose from, for a deck with these units: as many as `n`,
/// each doing something else, and each for someone the deck has enough of. Range is left out
/// where fewer than half of those it would help shoot.
pub fn offer_research(rng: &mut Rng, rarity: Rarity, n: usize, units: &[Card]) -> Vec<Study> {
    let shoots = |c: &Card| cards().creature(&c.creature).is_some_and(|c| c.attack.kind != AttackType::Melee);
    let mut can: Vec<Study> = Vec::new();
    for k in study_kinds().iter().filter(|k| k.rarity == rarity) {
        let mut who: Vec<&str> = match k.reach {
            Reach::Adjective => units.iter().map(|c| c.palette.as_str()).collect(),
            Reach::Family => units.iter().map(|c| family(&c.creature)).collect(),
            Reach::Everyone => vec![EVERYONE],
        };
        who.sort();
        who.dedup();
        for s in who.into_iter().filter_map(|w| Study::new(&k.id, w)) {
            let helped: Vec<&Card> = units.iter().filter(|c| s.helps(c)).collect();
            let shooters = helped.iter().filter(|c| shoots(c)).count();
            if helped.len() >= ENOUGH && (k.gives.range == 0.0 || shooters * 2 >= helped.len()) {
                can.push(s);
            }
        }
    }
    let mut out: Vec<Study> = Vec::new();
    while out.len() < n && !can.is_empty() {
        let s = can.swap_remove(rng.below(can.len() as u64) as usize);
        let does = |s: &Study| {
            let g = s.kind().gives;
            [g.damage, g.defenses, g.speed, g.range].map(|x| x > 0.0)
        };
        if !out.iter().any(|o| does(o) == does(&s)) {
            out.push(s);
        }
    }
    out
}

/// A deck: its setup, by its place in `setups`, the worker chosen, by its id, the cards, in
/// the order they were picked, and how it looks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Deck {
    pub setup: usize,
    pub worker: String,
    pub cards: Vec<Pick>,
    pub team_color: Option<String>,
    pub look: Look,
}

impl Deck {
    /// A deck drafted by chance: a worker, one of each pick's offers, and a setup.
    pub fn drafted(seed: u64) -> Deck {
        Deck::chance(seed, None)
    }

    /// The same on a setup, by its place in `setups`.
    pub fn drafted_on(setup: usize, seed: u64) -> Deck {
        Deck::chance(seed, Some(setup))
    }

    /// (The setup is drawn after twelve units, and in place of some of them, after that, its
    /// research cards, or what its cards turn into and from: so the rest of a seed's units
    /// are the same on every setup.)
    fn chance(seed: u64, setup: Option<usize>) -> Deck {
        let mut rng = Rng::new(seed);
        let worker = workers()[rng.below(workers().len() as u64) as usize].id.clone();
        let mut units: Vec<Card> = Vec::new();
        for rarity in DRAFT {
            let offers = cards().offer(&mut rng, rarity, OFFERED, &units);
            let pick = rng.below(offers.len().max(1) as u64) as usize;
            units.extend(offers.into_iter().nth(pick));
        }
        let drawn = rng.below(setups().len() as u64) as usize;
        let mut deck = Deck { setup: setup.unwrap_or(drawn), worker, ..Deck::default() };
        for (k, unit) in units.iter().cloned().enumerate() {
            let s = &setups()[deck.setup];
            if s.is_research(k) || s.changes_from(k).is_some() || s.changes_into(k).is_some() {
                // (None of the units still to come, either.)
                let offers = deck.offers_but(&mut rng, &units[k..]);
                let pick = rng.below(offers.len().max(1) as u64) as usize;
                deck.cards.extend(offers.into_iter().nth(pick));
            } else {
                deck.cards.push(Pick::Unit(unit));
            }
        }
        deck
    }

    /// Its unit cards.
    pub fn units(&self) -> impl Iterator<Item = &Card> {
        self.cards.iter().filter_map(Pick::unit)
    }

    /// The cards its next pick is chosen from: none once it's whole.
    pub fn offers(&self, rng: &mut Rng) -> Vec<Pick> {
        self.offers_but(rng, &[])
    }

    fn offers_but(&self, rng: &mut Rng, but: &[Card]) -> Vec<Pick> {
        let k = self.cards.len();
        let (Some(&rarity), Some(setup)) = (DRAFT.get(k), setups().get(self.setup)) else { return Vec::new() };
        let units: Vec<Card> = self.units().cloned().collect();
        if setup.is_research(k) {
            return offer_research(rng, rarity, OFFERED, &units).into_iter().map(Pick::Research).collect();
        }
        let taken = [&units[..], but].concat();
        let into = setup.changes_into(k).and_then(|p| self.cards.get(p)).and_then(Pick::unit);
        let cards = match (setup.changes_from(k), into) {
            (Some(from), _) => cards().offer_into(rng, rarity, DRAFT[from], OFFERED, &taken),
            (_, Some(into)) => cards().offer_from(rng, into, rarity, OFFERED, &taken),
            _ => cards().offer(rng, rarity, OFFERED, &taken),
        };
        cards.into_iter().map(Pick::Unit).collect()
    }
}

/// A deck's team: its setup's buildings with the chosen worker and the cards' units, each
/// trained where the setup puts its pick, and its research cards' research. What another card
/// turns into isn't trained: the change costs what it costs more than that card, and takes
/// as much longer.
pub fn faction(deck: &Deck) -> Result<Faction, String> {
    let setup = setups().get(deck.setup).ok_or_else(|| format!("no setup {}", deck.setup))?;
    if deck.cards.len() > DRAFT.len() {
        return Err(format!("a deck of {} cards", deck.cards.len()));
    }
    let mut f = setup.base.clone();
    if !f.units.iter().any(|u| u.id == deck.worker) {
        return Err(format!("no worker {}", deck.worker));
    }
    f.units.retain(|u| u.id == deck.worker);
    for b in &mut f.buildings {
        b.trains.retain(|t| *t == deck.worker);
    }
    f.faction.team_color = deck.team_color.clone();
    for (pick, card) in deck.cards.iter().enumerate() {
        if setup.is_research(pick) != card.unit().is_none() {
            return Err(format!("{} can't be pick {} of {}", card.name(), pick + 1, setup.name));
        }
        let Some(card) = card.unit() else { continue };
        let mut u = cards().unit(card)?;
        if f.units.iter().any(|x| x.id == u.id) {
            return Err(format!("{} is in the deck twice", u.name));
        }
        u.requires.extend(setup.group(pick).needs.clone());
        f.units.push(u);
    }
    for (pick, card) in deck.cards.iter().enumerate() {
        let (Some(from), Some(into)) = (setup.changes_from(pick).and_then(|p| deck.cards.get(p)).and_then(Pick::unit), card.unit()) else { continue };
        if !cards().turns_into(from, into) {
            return Err(format!("{} can't turn into {}", cards().name(from), cards().name(into)));
        }
        let (from, into) = (from.id(), into.id());
        let at = |id: &str| f.units.iter().position(|u| u.id == id).expect("it's just been added");
        let (a, b) = (at(&from), at(&into));
        let (cost, time) = (f.units[a].cost, f.units[a].build_time);
        let name = format!("Become {}", f.units[b].name);
        let u = &mut f.units[b];
        u.cost = Cost { matter: u.cost.matter - cost.matter, energy: u.cost.energy - cost.energy };
        u.build_time -= time;
        f.units[a].abilities.push(Ability::Transform { name, into: vec![into], cooldown: 0.0, research: None });
    }
    // (In the board's order, so a building that trains every rarity lists the commons first.)
    for g in setup.groups.iter().filter(|g| g.from.is_empty()) {
        let b = f.buildings.iter_mut().find(|b| b.id == g.at).ok_or_else(|| format!("no building {}", g.at))?;
        for card in g.picks.iter().filter_map(|&k| deck.cards.get(k)) {
            match card {
                Pick::Unit(c) => b.trains.push(c.id()),
                // (What the building itself needs goes without saying.)
                Pick::Research(s) => {
                    let needs = setup.opens_rarity(s.rarity()).filter(|n| !b.requires.iter().any(|r| r == n));
                    let research = s.research(&f.units, needs.map(String::from).into_iter().collect());
                    b.research.push(research);
                }
            }
        }
    }
    dress(&mut f, &deck.look)?;
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{Kind, check_faction};
    use crate::points::{gather_ratio, report};

    /// A unit's id says which card it's from, and no other id is one.
    #[test]
    fn a_units_id_is_its_card() {
        for c in &cards().creatures {
            for p in &cards().palettes {
                for r in Rarity::ALL {
                    let card = Card::new(&c.sprite, &p.id, r);
                    assert_eq!(Card::of(&card.id()), Some(card));
                }
            }
        }
        for id in ["hauler", "wild_toad", "toad_wild_common", "wild_marine_rare", ""] {
            assert_eq!(Card::of(id), None, "{id}");
        }
    }

    fn priced(card: &Card) -> (Unit, Priced) {
        let u = cards().unit(card).unwrap_or_else(|e| panic!("{e}"));
        let p = price(levers(), &u, cards().depth(card.rarity));
        (u, p)
    }

    /// A creature's defenses are in fives, and none is bare (design/cards.md, P1; Henry:
    /// "every unit should have at least some points in some defense stat").
    #[test]
    fn every_creatures_defenses_are_in_fives_and_none_is_bare() {
        for c in &cards().creatures {
            let d = [c.defenses.melee, c.defenses.ranged, c.defenses.special];
            assert!(d.iter().all(|v| v % 5.0 == 0.0 && *v >= 0.0), "{}: {d:?}", c.name);
            assert!(d.iter().any(|v| *v > 0.0), "{} is bare", c.name);
        }
    }

    /// Henry: "rarity determines a unit's point values. All units of a given rarity should
    /// have that point value."
    #[test]
    fn every_card_of_a_rarity_comes_to_that_raritys_points_and_breaks_no_rule() {
        let all = cards().all();
        let cs = cards();
        let pairs = cs.creatures.iter().flat_map(|c| cs.palettes.iter().map(move |p| (c, p)));
        assert_eq!(all.len(), pairs.map(|(c, p)| Rarity::ALL.iter().filter(|r| cs.goes(c, p, **r)).count()).sum::<usize>());
        for card in &all {
            let (u, p) = priced(card);
            let want = cards().tier(card.rarity).points;
            assert!((p.points - want).abs() < 0.02, "{}: {:.3} points, not {want}", u.name, p.points);
            assert!(!p.flags.iter().any(Flag::breaks_rule), "{}: {:?}", u.name, p.flags);
        }
    }

    /// Henry: "The unit's sprite, its color palette, and its rarity come together to
    /// deterministically determine its stats."
    #[test]
    fn a_card_makes_the_same_unit_every_time() {
        for card in cards().all().iter().step_by(7) {
            let (a, b) = (cards().unit(card).unwrap(), cards().unit(card).unwrap());
            assert_eq!(toml::to_string(&a).unwrap(), toml::to_string(&b).unwrap());
        }
    }

    /// Henry: "if build time stays in the developer layer it will need to be always the same
    /// per-rarity. sight can be the same per-sprite." But for the palettes whose trait is one
    /// of the two: Ready trains in half the time, or the least whole seconds the points rules
    /// allow a unit so strong, and Keen sees farther.
    #[test]
    fn build_time_goes_by_rarity_and_sight_by_creature() {
        for card in &cards().all() {
            let (u, p) = priced(card);
            let (time, sight) = (cards().tier(card.rarity).build_time, cards().creature(&card.creature).unwrap().sight);
            let gives = &cards().palette(&card.palette).unwrap().gives;
            if let Trait::Rapid { percent } = gives {
                let half = (time * percent / 100.0).ceil();
                assert!(u.build_time < time && u.build_time >= half, "{}: {} s", u.name, u.build_time);
                assert!(u.build_time == half || u.build_time - 1.0 < p.discount.min_time + 0.5, "{}: {} s, where {:.1} would do", u.name, u.build_time, p.discount.min_time);
            } else {
                assert_eq!(u.build_time, time, "{}", u.name);
            }
            let add = if let Trait::Sight { add } = gives { *add } else { 0.0 };
            assert_eq!(u.sight, sight + add, "{}", u.name);
        }
    }

    /// Henry: "maybe uncommons get an ability based on the sprite and rares get a better
    /// ability or two abilities based on the sprite." One a palette gives comes on top.
    #[test]
    fn a_common_has_no_ability_an_uncommon_one_and_a_rare_two() {
        for card in &cards().all() {
            let u = cards().unit(card).unwrap();
            let want = match card.rarity {
                Rarity::Common => 0,
                Rarity::Uncommon => 1,
                Rarity::Rare => 2,
            };
            let given = matches!(cards().palette(&card.palette).unwrap().gives, Trait::Detect | Trait::Veil { .. }) as usize;
            assert_eq!(u.abilities.len(), want + given, "{}", u.name);
            assert_eq!(u.mana.is_some(), u.abilities.iter().any(|a| a.mana_cost() > 0.0 || matches!(a, Ability::Heal { .. })), "{}", u.name);
        }
    }

    /// Henry: "maybe there's also a null template that just gets you better stats but no
    /// ability." Nothing is taken from the Wild card for a trait, so it has more health and
    /// damage than any card of its creature and rarity that leans nowhere.
    #[test]
    fn the_wild_card_has_the_most_health_and_damage() {
        for c in &cards().creatures {
            for r in Rarity::ALL {
                let wild = cards().unit(&Card::new(&c.sprite, "wild", r)).unwrap();
                for p in cards().palettes.iter().filter(|p| p.id != "wild" && p.tilt == Tilt::default() && cards().goes(c, p, r)) {
                    let u = cards().unit(&Card::new(&c.sprite, &p.id, r)).unwrap();
                    assert!(u.health <= wild.health && u.attacks[0].damage <= wild.attacks[0].damage + 0.01, "{} against {}", u.name, wild.name);
                }
            }
        }
    }

    /// A card leans as its palette tilts, against the Wild card of its creature and rarity:
    /// more health for each point of damage where it tilts toward health over damage, and
    /// less the other way; more or less of every defense, speed and, for a shooter, range.
    #[test]
    fn a_card_leans_as_its_palette_tilts() {
        let cs = cards();
        let ratio = |u: &Unit| u.health / (u.attacks[0].damage / u.attacks[0].cooldown);
        let mut tried = 0;
        for c in &cs.creatures {
            for r in Rarity::ALL {
                let wild = cs.unit(&Card::new(&c.sprite, "wild", r)).unwrap();
                for p in cs.palettes.iter().filter(|p| p.tilt != Tilt::default() && cs.goes(c, p, r)) {
                    let (t, u) = (p.tilt, cs.unit(&Card::new(&c.sprite, &p.id, r)).unwrap());
                    let lean = t.health - t.damage;
                    if lean != 0.0 {
                        assert_eq!(ratio(&u) > ratio(&wild), lean > 0.0, "{}: health for damage", u.name);
                    }
                    let (d, w) = (u.defenses, wild.defenses);
                    if let Trait::Shift { melee, ranged, special } = p.gives {
                        // The tilt, then what it moves.
                        let want = |b: f64, x: f64| ((b + cs.tilt.defenses * t.defenses).clamp(0.0, MOST_DEFENSE) + x).clamp(0.0, MOST_DEFENSE);
                        assert_eq!([d.melee, d.ranged, d.special], [want(w.melee, melee), want(w.ranged, ranged), want(w.special, special)], "{}: defenses", u.name);
                    }
                    for (a, b) in [(d.melee, w.melee), (d.ranged, w.ranged), (d.special, w.special)].into_iter().filter(|_| !matches!(p.gives, Trait::Shift { .. })) {
                        if t.defenses > 0.0 {
                            assert!(a >= b && (a > b || a == MOST_DEFENSE), "{}: defenses", u.name);
                        } else if t.defenses < 0.0 {
                            assert!(a <= b && (a < b || a == 0.0), "{}: defenses", u.name);
                        }
                    }
                    if t.speed != 0.0 && !matches!(p.gives, Trait::Speed { .. }) {
                        assert_eq!(u.speed > wild.speed, t.speed > 0.0, "{}: speed", u.name);
                    }
                    if t.range > 0.0 && c.attack.range >= 1.0 {
                        assert!(u.attacks[0].range > wild.attacks[0].range || u.attacks[0].range == MOST_RANGE, "{}: range", u.name);
                    }
                    tried += 1;
                }
            }
        }
        assert!(tried > 0);
    }

    /// Henry, 2026-12-20: "creatures should also have range and a little bit of speed as part
    /// of their tilt". A creature's range and speed as written are its uncommon Wild card's;
    /// its common card has less of each that grows and its rare more. A melee attack's reach
    /// is the rule's at every card. Every creature's speed grows.
    #[test]
    fn range_and_speed_grow_with_the_card() {
        let cs = cards();
        for c in &cs.creatures {
            let [common, uncommon, rare] = Rarity::ALL.map(|r| cs.unit(&Card::new(&c.sprite, "wild", r)).unwrap());
            let range = |u: &Unit| u.attacks[0].range;
            assert!(c.grows.speed > 0.0, "{}: its speed doesn't grow", c.sprite);
            assert!((uncommon.speed - c.speed).abs() < 0.006, "{}: speed {} at uncommon", c.sprite, uncommon.speed);
            assert!(common.speed < uncommon.speed && uncommon.speed < rare.speed, "{}: speed", c.sprite);
            assert!((range(&uncommon) - c.attack.range).abs() < 0.06, "{}: range {} at uncommon", c.sprite, range(&uncommon));
            if c.attack.range < 1.0 {
                assert!(range(&common) == c.attack.range && range(&rare) == c.attack.range, "{}: a melee reach grew", c.sprite);
            } else {
                assert!(c.grows.range > 0.0, "{}: a shooter's range doesn't grow", c.sprite);
                assert!(range(&common) < range(&uncommon) && range(&uncommon) < range(&rare), "{}: range", c.sprite);
            }
        }
    }

    /// Henry: "every unit should have at least some points in some defense stat unless it's
    /// a conscious decision not to."
    #[test]
    fn no_card_is_without_a_defense() {
        for card in &cards().all() {
            let u = cards().unit(card).unwrap();
            let d = u.defenses;
            assert!(d.melee + d.ranged + d.special > 0.0, "{}", u.name);
        }
    }

    /// A creature's size is its sprite's, and every palette names skins there are.
    #[test]
    fn the_creatures_are_drawn_and_the_palettes_skins_exist() {
        // The client's `colors::SKINS`, then the ones only the cards use (`colors::CARD_SKINS`).
        const SKINS: [&str; 16] = ["natural", "pale", "dark", "chitin", "steel", "gold", "jade", "crimson", "peat", "ash", "amber", "azure", "ink", "violet", "rose", "teal"];
        for c in &cards().creatures {
            let form = crate::art::find(&c.sprite, c.flies).unwrap_or_else(|| panic!("{} isn't drawn", c.sprite));
            assert_eq!(form.name, c.sprite);
            let swing = form.swing(c.attack.kind);
            assert!(swing.is_some(), "{} has no {:?} attack drawn", c.sprite, c.attack.kind);
            assert_eq!(c.abilities.len(), 2, "{}", c.sprite);
            assert!(!(c.flies && c.climbs_from.is_some()), "{} flies, so it can't learn to climb", c.sprite);
        }
        for p in &cards().palettes {
            for s in [&p.skin, &p.skin2].into_iter().flatten() {
                assert!(SKINS.contains(&s.as_str()), "{}: no skin {s}", p.id);
            }
            assert_eq!(p.label.is_none(), p.gives == Trait::None, "{}", p.id);
        }
    }

    /// The toad, salamander and raptor climb from uncommon, the bullfrog and axolotl only at
    /// rare, and nothing else climbs by itself; a climber pays for it out of its health and
    /// damage, as the points price climbing.
    #[test]
    fn five_creatures_learn_to_climb_by_rarity() {
        let cs = cards();
        let climbs = |sprite: &str, r: Rarity| cs.unit(&Card::new(sprite, "wild", r)).unwrap().movement.contains(&Movement::Climb);
        let from = [("toad", Rarity::Uncommon), ("salamander", Rarity::Uncommon), ("raptor", Rarity::Uncommon), ("bullfrog", Rarity::Rare), ("axolotl", Rarity::Rare)];
        for c in &cs.creatures {
            let learns = from.iter().find(|(s, _)| *s == c.sprite).map(|(_, r)| *r);
            for r in Rarity::ALL {
                assert_eq!(climbs(&c.sprite, r), learns.is_some_and(|f| r >= f), "{} {}", c.sprite, r.word());
            }
        }
        // Against a creature like it that doesn't: the same points, less to fight with.
        let mut flat = cs.clone();
        for c in flat.creatures.iter_mut() {
            c.climbs_from = None;
        }
        let toad = cs.unit(&Card::new("toad", "wild", Rarity::Rare)).unwrap();
        let walker = flat.unit(&Card::new("toad", "wild", Rarity::Rare)).unwrap();
        assert!(toad.health < walker.health, "{} {}", toad.health, walker.health);
    }

    /// Henry: "Just present three worker options that all have the same theoretical
    /// gathering power (but in different ways)."
    #[test]
    fn the_three_workers_gather_as_fast_cost_the_same_and_are_worth_the_same() {
        let l = levers();
        let ws = workers();
        assert_eq!(ws.len(), 3);
        // Each in the team it would be in: a deck with that worker.
        let raw = |w: &Unit| {
            let f = faction(&Deck { worker: w.id.clone(), ..Deck::default() }).unwrap();
            let rep = report(l, &f, &rules());
            let it = rep.item(points::Kind::Unit, &w.id).unwrap();
            assert!(!it.breaks_rules(), "{}: {:?}", w.name, it.flags);
            let others: Vec<String> = rep.items.iter().filter(|i| i.breaks_rules()).map(|i| format!("{}: {:?}", i.name, i.flags)).collect();
            assert!(others.is_empty(), "{others:?}");
            it.raw
        };
        for w in ws {
            assert!((gather_ratio(l, w) - 1.0).abs() < 1e-3, "{} gathers {:.4} times as fast as the plain worker", w.name, gather_ratio(l, w));
            let energy = |u: &Unit| toml::to_string(&u.abilities[2]).unwrap();
            assert_eq!(energy(w), energy(&ws[0]), "{}", w.name);
            assert_eq!((w.cost, w.build_time, w.supply, w.start_count), (ws[0].cost, ws[0].build_time, ws[0].supply, ws[0].start_count), "{}", w.name);
            assert!((raw(w) - raw(&ws[0])).abs() < 0.5, "{} is worth {:.1}, {} {:.1}", w.name, raw(w), ws[0].name, raw(&ws[0]));
        }
        // Each in its own way.
        let ways: std::collections::BTreeSet<String> = ws.iter().map(|w| toml::to_string(&w.abilities[1]).unwrap()).collect();
        assert_eq!(ways.len(), 3);
    }

    /// Every setup has a place for each of the twelve picks, as deep in the buildings as its
    /// rarity is, and its buildings cost what the file says: none was under the least the
    /// points rules allow.
    #[test]
    fn every_setup_has_a_place_for_every_pick_at_its_rarity_s_depth() {
        let written: toml::Table = toml::from_str(SETUPS_TOML).unwrap();
        let written = written["setup"].as_array().unwrap();
        assert_eq!(setups().len(), written.len());
        for (s, w) in setups().iter().zip(written) {
            let mut picks: Vec<usize> = s.groups.iter().flat_map(|g| g.picks.clone()).collect();
            picks.sort();
            assert_eq!(picks, (0..DRAFT.len()).collect::<Vec<_>>(), "{}", s.id);
            let tree = points::Tree::new(&s.base);
            for (pick, &r) in DRAFT.iter().enumerate() {
                let g = s.group(pick);
                if g.research {
                    // (Its building needs the first, and it what its rarity's units need.)
                    assert_eq!(tree.building_depth(&g.at), 2, "{}, pick {}", s.id, pick + 1);
                    assert_eq!(s.opens_rarity(r).map(|b| tree.building_depth(b)), Some(cards().depth(r)), "{}, pick {}", s.id, pick + 1);
                    continue;
                }
                assert_eq!(tree.building_depth(g.opened_by()), cards().depth(r), "{}, pick {}", s.id, pick + 1);
                if let Some(from) = s.changes_from(pick) {
                    // (Trained a step up, and picked right after what it turns into.)
                    assert_eq!(cards().depth(DRAFT[from]) + 1, cards().depth(r), "{}, pick {}", s.id, pick + 1);
                    assert_eq!((from, s.changes_into(from)), (pick + 1, Some(pick)), "{}, pick {}", s.id, pick + 1);
                    assert_eq!(&s.group(from).at, &g.at);
                    assert!(s.changes_from(from).is_none());
                    continue;
                }
                assert!(g.needs.is_none() || tree.building_depth(&g.at) == 0, "{}, pick {}", s.id, pick + 1);
            }
            let hall = s.building("hall").unwrap().cost.matter as i64;
            assert_eq!(hall, w.get("hall_cost").map_or(96, |c| c["matter"].as_integer().unwrap()), "{}'s Hall", s.id);
            for b in w["building"].as_array().unwrap() {
                let made = s.building(b["id"].as_str().unwrap()).unwrap();
                let cost = |k: &str| b["cost"].get(k).and_then(|v| v.as_integer()).unwrap_or(0);
                assert_eq!((made.cost.matter as i64, made.cost.energy as i64), (cost("matter"), cost("energy")), "{}'s {}", s.id, made.name);
                // (And every worker can build it.)
                for u in &s.base.units {
                    assert!(u.abilities.iter().any(|a| matches!(a, Ability::Build { buildings, .. } if buildings.contains(&made.id))), "{} builds {}", u.name, made.id);
                }
            }
        }
    }

    /// A building's room follows what it trains, and what it opens is its cards' rarity.
    #[test]
    fn a_building_takes_the_room_of_its_picture() {
        use Rarity::*;
        let two = setups().iter().position(|s| s.id == "two_paths").unwrap();
        let hall = setups().iter().position(|s| s.id == "one_hall").unwrap();
        let mut deck = Deck::drafted_on(two, 1);
        // The west path flies, but for a big walker at the top; the east is small walkers.
        let made = |c: &str, r| Card::new(c, "wild", r);
        let again = |c: &str, r| Card::new(c, "iron", r);
        let of = |flies: bool, big: bool| -> Vec<String> {
            let is = |c: &Creature| c.flies == flies && (flies || (crate::art::form(&c.sprite, false).radius as i32 >= crate::art::BIG_RADIUS) == big);
            cards().creatures.iter().filter(|c| is(c)).map(|c| c.sprite.clone()).collect()
        };
        let (fly, small, big) = (of(true, false), of(false, false), of(false, true));
        deck.cards = [
            made(&big[0], Rare), made(&fly[0], Uncommon), made(&fly[1], Uncommon), made(&fly[0], Common), made(&fly[1], Common), again(&fly[0], Common),
            made(&small[0], Rare), made(&small[0], Uncommon), again(&fly[0], Uncommon), made(&small[0], Common), made(&small[1], Common), again(&small[0], Common),
        ]
        .map(Pick::Unit)
        .to_vec();
        let f = faction(&deck).unwrap();
        let of = |f: &Faction, id: &str| (f.buildings.iter().find(|b| b.id == id).unwrap().size, opens(f, id));
        assert_eq!(of(&f, "west_den"), ([2, 2], Some(Common)));
        assert_eq!(of(&f, "west_lair"), ([2, 2], Some(Uncommon)));
        assert_eq!(of(&f, "west_sanctum"), ([4, 3], Some(Rare)));
        // (One walker among the fliers is enough for the warren.)
        assert_eq!(of(&f, "east_lair"), ([3, 2], Some(Uncommon)));
        assert_eq!(of(&f, "east_sanctum"), ([3, 2], Some(Rare)));
        assert_eq!((of(&f, "hall"), of(&f, "depot")), (([4, 3], None), ([2, 2], None)));
        deck.setup = hall;
        let f = faction(&deck).unwrap();
        for (id, r) in [("den", Common), ("lair", Uncommon), ("sanctum", Rare)] {
            assert_eq!(of(&f, id), ([3, 3], Some(r)));
        }
        assert_eq!(of(&f, "hall"), ([4, 3], None));
    }

    /// A drafted deck is a sound team in every setup: twelve cards and a worker, every unit
    /// card at its rarity's points as the whole team's report counts them, nothing breaking a
    /// rule. (But a research card's price is the same in every deck, so it's under the least
    /// the rules allow in one that gains more from it than most: `research_prices` counts how
    /// often.)
    #[test]
    fn a_drafted_deck_is_a_sound_team() {
        let chosen: std::collections::BTreeSet<usize> = (1..=20).map(|s| Deck::drafted(s).setup).collect();
        assert_eq!(chosen.len(), setups().len(), "chance chooses every setup");
        for (seed, setup) in (1..=20).flat_map(|s| (0..setups().len()).map(move |k| (s, k))) {
            let deck = Deck::drafted_on(setup, seed);
            assert_eq!(deck.cards.len(), 12);
            let rarities: Vec<Rarity> = deck.cards.iter().map(Pick::rarity).collect();
            assert_eq!(rarities, DRAFT);
            let f = faction(&deck).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            assert_eq!(f.units.len(), 1 + deck.units().count());
            let research: usize = f.buildings.iter().map(|b| b.research.len()).sum();
            assert_eq!(f.units.len() + research, 13);
            let problems: Vec<String> = check_faction(&f, &rules()).into_iter().filter(|p| p.kind != Kind::CostRule).map(|p| p.to_string()).collect();
            assert!(problems.is_empty(), "seed {seed}: {problems:?}");
            let rep = report(levers(), &f, &rules());
            for card in deck.units() {
                let it = rep.item(points::Kind::Unit, &card.id()).unwrap();
                let want = cards().tier(card.rarity).points;
                assert!((it.points - want).abs() < 0.02, "seed {seed}: {} comes to {:.2} in its team, not {want}", it.name, it.points);
            }
            let broken: Vec<String> = rep.items.iter().filter(|i| i.kind != points::Kind::Research && i.breaks_rules()).map(|i| format!("{}: {:?}", i.name, i.flags)).collect();
            assert!(broken.is_empty(), "seed {seed}: {broken:?}");
            assert_eq!(Deck::drafted_on(setup, seed), deck);
            // (The same units whatever the setup.)
            let other = Deck::drafted_on(0, seed);
            let s = &setups()[setup];
            let changes = |k: usize| s.changes_from(k).is_some() || s.changes_into(k).is_some();
            assert!(deck.cards.iter().zip(&other.cards).enumerate().all(|(k, (a, b))| a == b || a.unit().is_none() || changes(k)));
        }
    }

    /// Which cards turn into which: Henry's rule, a palette's or a creature's two forms, and
    /// what's left out.
    #[test]
    fn a_card_turns_into_its_palettes_or_its_other_form() {
        use Rarity::*;
        let c = |creature: &str, palette: &str, r| Card::new(creature, palette, r);
        let turns = |a: &Card, b: &Card| cards().turns_into(a, b);
        assert!(turns(&c("toad", "fiery", Common), &c("raptor", "fiery", Uncommon)), "of one palette");
        assert!(!turns(&c("toad", "fiery", Common), &c("raptor", "frost", Uncommon)), "of two");
        assert!(turns(&c("beetle1", "fiery", Common), &c("beetle1_air", "frost", Uncommon)), "two forms of one, of two palettes");
        assert!(turns(&c("robot2", "wild", Uncommon), &c("robot2_buggy", "iron", Rare)));
        assert!(turns(&c("robot2_buggy", "wild", Common), &c("robot2", "iron", Uncommon)), "either way");
        assert!(!turns(&c("toad", "fiery", Common), &c("toad", "fiery", Uncommon)), "not itself");
        assert!(!turns(&c("raptor", "fiery", Common), &c("toad", "fiery", Uncommon)), "nothing shrinks");
        assert!(turns(&c("toad", "swift", Common), &c("treefrog_air", "swift", Uncommon)), "up into the air");
        assert!(!turns(&c("treefrog_air", "swift", Common), &c("raptor", "swift", Uncommon)), "and not down");
        assert!(!turns(&c("beetle1_air", "wild", Common), &c("pterosaur_air", "wild", Uncommon)), "a card nothing trains isn't one to start from");
        for (from, to) in [(Common, Uncommon), (Uncommon, Rare)] {
            for card in cards().all().iter().filter(|c| c.rarity == to).step_by(7) {
                for by in cards().changers(card, from, &[]) {
                    let (a, b) = (cards().unit(&by).unwrap().cost, cards().unit(card).unwrap().cost);
                    assert!(a.matter < b.matter && a.energy <= b.energy, "{} to {}", by.id(), card.id());
                }
            }
        }
    }

    fn changers() -> usize {
        setups().iter().position(|s| s.id == "changers").unwrap()
    }

    /// On Changers, what a card turns into is dealt first, then three that can turn into it,
    /// its other form among them if it has one; and in the team the change costs and takes
    /// the difference, so that the two together come to what the card would.
    #[test]
    fn a_change_costs_the_difference() {
        let s = &setups()[changers()];
        let mut flying = 0;
        for seed in 1..=40 {
            let deck = Deck::drafted_on(changers(), seed);
            let f = faction(&deck).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            let unit = |c: &Pick| f.units.iter().find(|u| u.id == c.id()).unwrap();
            for (pick, into) in deck.cards.iter().enumerate() {
                let trained = f.buildings.iter().any(|b| b.trains.contains(&into.id()));
                assert_eq!(trained, s.changes_from(pick).is_none(), "seed {seed}: {}", into.name());
                let Some(k) = s.changes_from(pick) else { continue };
                let (from, u) = (unit(&deck.cards[k]), unit(into));
                let whole = cards().unit(into.unit().unwrap()).unwrap();
                assert_eq!((from.cost.matter + u.cost.matter, from.cost.energy + u.cost.energy), (whole.cost.matter, whole.cost.energy), "seed {seed}: {}", u.name);
                assert_eq!(from.build_time + u.build_time, whole.build_time, "seed {seed}: {}", u.name);
                // (8 seconds, unless one of them is Ready.)
                assert!(u.build_time == 8.0 || u.build_time > 0.0 && [&deck.cards[k], into].iter().any(|c| c.unit().unwrap().palette == "ready"), "seed {seed}: {} in {}", u.name, u.build_time);
                assert_eq!((&u.requires, u.supply), (&s.group(pick).needs.clone().into_iter().collect(), whole.supply));
                assert!(from.abilities.iter().any(|a| matches!(a, Ability::Transform { into, .. } if *into == [u.id.clone()])), "seed {seed}: {}", from.name);
                flying += cards().creature(&into.unit().unwrap().creature).unwrap().only_form as usize;
                // Every one offered can: three of them, the other form with them.
                let begun = Deck { cards: deck.cards[..k].to_vec(), ..deck.clone() };
                let offers = begun.offers(&mut Rng::new(seed));
                assert_eq!(offers.len(), OFFERED, "seed {seed}: {}", u.name);
                assert!(offers.iter().all(|o| cards().turns_into(o.unit().unwrap(), into.unit().unwrap())));
            }
        }
        assert!(flying > 10, "the flying forms are dealt: {flying} of 160");
        assert!(Deck::drafted_on(0, 3).cards.iter().all(|c| !cards().creature(&c.unit().unwrap().creature).unwrap().only_form));
    }

    fn workshops() -> usize {
        setups().iter().position(|s| s.id == "workshops").unwrap()
    }

    /// A research's id says which card it's from, and no other id is one, nor a unit's.
    #[test]
    fn a_researchs_id_is_its_card() {
        let mut n = 0;
        for k in study_kinds() {
            let who: Vec<&str> = match k.reach {
                Reach::Adjective => cards().palettes.iter().map(|p| p.id.as_str()).collect(),
                Reach::Family => vec!["amphibians", "beetles", "dinosaurs", "robots"],
                Reach::Everyone => vec![""],
            };
            for w in who {
                let s = Study::new(&k.id, w).unwrap_or_else(|| panic!("{} for {w}", k.id));
                assert_eq!(Study::of(&s.id()).as_ref(), Some(&s));
                assert_eq!(Card::of(&s.id()), None);
                n += 1;
            }
        }
        assert_eq!(n, 4 * cards().palettes.len() + 4 * 4 + 4 + 3);
        for id in ["fury", "_fury", "dinosaurs_fury", "fiery_family_fury", "fiery_war_drums", "wild_toad_common", ""] {
            assert_eq!(Study::of(id), None, "{id}");
        }
        let named = |k: &str, w: &str| Study::new(k, w).unwrap().name();
        assert_eq!([named("fury", "fiery"), named("family_haste", "dinosaurs"), named("war_drums", "")], ["Fiery fury", "Dinosaur haste", "War drums"]);
    }

    /// The rarer a research card, the further it reaches, and it does at least as much.
    #[test]
    fn a_rarer_research_reaches_further() {
        for k in study_kinds() {
            let g = k.gives;
            let does = [g.damage, g.defenses, g.speed, g.range].iter().filter(|x| **x > 0.0).count();
            assert_eq!((k.reach == Reach::Everyone, does), (k.rarity > Rarity::Common, if k.rarity == Rarity::Rare { 2 } else { 1 }), "{}", k.id);
        }
    }

    /// Each of a deck's buildings can have the pictures of its size from the sets of the units
    /// it has to do with, wears the one chosen, and nothing else about the team is the
    /// picture's.
    #[test]
    fn a_decks_buildings_wear_what_goes_with_their_units() {
        for (setup, seed) in (0..setups().len()).flat_map(|k| (1..=3).map(move |s| (k, s))) {
            let deck = Deck::drafted_on(setup, seed);
            let plain = faction(&deck).unwrap();
            for b in &plain.buildings {
                let say = format!("{}, seed {seed}: {}", setups()[setup].id, b.id);
                let can = pictures(&plain, b);
                assert_eq!(b.sprite.as_deref(), Some(can[0].name), "{say}");
                assert!(can.iter().all(|p| p.role.size() == b.size), "{say}");
                // (Those it has to do with, by the setup: the picks trained at it, those it
                // opens, and those its research is for.)
                let mut ids: std::collections::BTreeSet<String> = b.research.iter().flat_map(|r| &r.effects).flat_map(|e| e.units.clone()).collect();
                for (k, card) in deck.cards.iter().enumerate() {
                    let g = setups()[setup].group(k);
                    if !g.research && (g.needs.as_ref() == Some(&b.id) || g.from.is_empty() && g.at == b.id) {
                        ids.insert(card.id());
                    }
                }
                let all = ["hall", "depot"].contains(&b.id.as_str());
                let near: Vec<&str> = plain.units.iter().filter(|u| all || ids.contains(&u.id)).map(|u| family(&u.sprite)).collect();
                assert!(!near.is_empty(), "{say} has to do with some");
                let of_size = |p: &&BuildingPicture| p.role.size() == b.size;
                let some = BUILDING_PICTURES.iter().filter(of_size).any(|p| near.contains(&p.set));
                let want = BUILDING_PICTURES.iter().filter(of_size).filter(|p| !some || near.contains(&p.set)).count();
                assert_eq!(can.len(), want, "{say}");
                // (No set has more of its units than the first's, of those there are.)
                let n = |set: &str| near.iter().filter(|s| **s == set).count();
                assert!(can.iter().all(|p| n(p.set) <= n(can[0].set)), "{say}");
                // (And each set's are together, one drawn for a building like it first.)
                let mut sets: Vec<&str> = can.iter().map(|p| p.set).collect();
                sets.dedup();
                assert_eq!(sets.len(), sets.iter().collect::<std::collections::BTreeSet<_>>().len(), "{say}: {sets:?}");
                assert!(can[0].role == role(&plain, b) || can.iter().all(|p| p.set != can[0].set || p.role != role(&plain, b)), "{say}");
                for p in &can {
                    let look = [(b.id.clone(), p.name.to_string())].into();
                    let mut f = faction(&Deck { look, ..deck.clone() }).unwrap();
                    let i = f.buildings.iter().position(|x| x.id == b.id).unwrap();
                    assert_eq!(f.buildings[i].sprite.as_deref(), Some(p.name), "{say}");
                    f.buildings[i].sprite = b.sprite.clone();
                    assert_eq!(f.to_toml(), plain.to_toml(), "{say}");
                }
            }
        }
        // One of another size, or of a set none of its units are in, it can't.
        let deck = Deck::drafted(1);
        for wrong in ["supply_pod", "player_hub", "spitter", "none"] {
            assert!(faction(&Deck { look: [("hall".to_string(), wrong.to_string())].into(), ..deck.clone() }).is_err(), "{wrong}");
        }
    }

    /// Research is only offered for an adjective or a family there are two cards of, and
    /// range only where at least half of those it helps shoot; each offer does something
    /// else, and there are always three.
    #[test]
    fn research_is_offered_for_what_the_deck_has() {
        let mut seen = [0usize; 3];
        for seed in 1..=60 {
            let deck = Deck::drafted_on(workshops(), seed);
            let mut rng = Rng::new(seed);
            for k in (0..DRAFT.len()).filter(|&k| setups()[workshops()].is_research(k)) {
                let so_far = Deck { cards: deck.cards[..k].to_vec(), ..deck.clone() };
                let offers = so_far.offers(&mut rng);
                assert_eq!(offers.len(), OFFERED, "seed {seed}, pick {}", k + 1);
                let mut does = std::collections::BTreeSet::new();
                for o in &offers {
                    let Pick::Research(s) = o else { panic!("{o:?} is research") };
                    let kind = s.kind();
                    assert_eq!(kind.rarity, DRAFT[k]);
                    seen[kind.reach as usize] += 1;
                    let helped: Vec<&Card> = so_far.units().filter(|c| s.helps(c)).collect();
                    assert!(helped.len() >= 2, "seed {seed}: {} helps {}", s.name(), helped.len());
                    let shoot = helped.iter().filter(|c| cards().unit(c).unwrap().attacks[0].kind != AttackType::Melee).count();
                    assert!(kind.gives.range == 0.0 || shoot * 2 >= helped.len(), "seed {seed}: {}", s.name());
                    does.insert(format!("{:?}", [kind.gives.damage, kind.gives.defenses, kind.gives.speed, kind.gives.range].map(|x| x > 0.0)));
                }
                assert_eq!(does.len(), offers.len(), "seed {seed}: each does something else");
            }
        }
        assert!(seen.iter().all(|n| *n > 5), "{seen:?}");
    }

    /// A research card raises what it says, by what it says, on the units it's for and no
    /// others.
    #[test]
    fn a_research_card_raises_what_it_says() {
        let made = |c: &str, p: &str, r| Pick::Unit(Card::new(c, p, r));
        let study = |k: &str, w: &str| Pick::Research(Study::new(k, w).unwrap());
        use Rarity::*;
        let deck = Deck {
            setup: workshops(),
            worker: workers()[0].id.clone(),
            cards: vec![
                made("raptor", "fiery", Rare), made("toad", "iron", Uncommon), made("ostrich", "wild", Uncommon),
                made("raptor", "wild", Common), made("toad", "fiery", Common), made("beetle1", "wild", Common),
                study("war_drums", ""), made("bullfrog", "swift", Uncommon), study("great_armor", ""),
                made("treefrog_air", "wild", Common), made("salamander", "wild", Common), study("family_reach", "amphibians"),
            ],
            ..Deck::default()
        };
        let f = faction(&deck).unwrap();
        let b = f.buildings.iter().find(|b| b.id == "workshop").unwrap();
        assert!(b.trains.is_empty());
        let got: Vec<(&str, &[String])> = b.research.iter().map(|r| (r.id.as_str(), &r.requires[..])).collect();
        assert_eq!(got, [("amphibians_family_reach", &[][..]), ("everyone_great_armor", &["lair".to_string()][..]), ("everyone_war_drums", &["sanctum".to_string()][..])]);
        for card in deck.units() {
            let u = f.units.iter().find(|u| u.id == card.id()).unwrap();
            let after = |i: usize| points::apply_research(u, &b.research[i], 1);
            let near = |a: f64, b: f64| (a - b).abs() < 0.002;
            let (reach, armor, drums) = (after(0), after(1), after(2));
            let shoots = u.attacks[0].kind != AttackType::Melee;
            let longer = if shoots && family(&card.creature) == "amphibians" { 1.3 } else { 1.0 };
            assert!(near(reach.attacks[0].range, (u.attacks[0].range * longer).min(MOST_RANGE)), "{}: {} to {}", u.name, u.attacks[0].range, reach.attacks[0].range);
            assert_eq!(armor.defenses.melee, (u.defenses.melee + 12.0).min(MOST_DEFENSE), "{}", u.name);
            assert!(near(drums.attacks[0].damage, u.attacks[0].damage * 1.3) && near(drums.speed, u.speed * 1.2), "{}", u.name);
        }
        // A unit in a research's place, or a research in a unit's, isn't a deck.
        assert!(faction(&Deck { setup: 0, ..deck.clone() }).is_err());
        let mut swapped = deck.clone();
        swapped.cards[6] = made("raptor", "iron", Rare);
        assert!(faction(&swapped).is_err());
    }

    /// Each research card in drafted decks: its points, and its price against the lowest the
    /// points rules allow it there: `cargo test -p autorts-sim cards::tests::research_prices
    /// -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn research_prices() {
        let mut got: std::collections::BTreeMap<String, Vec<(f64, f64, bool)>> = Default::default();
        for seed in 1..=400 {
            let f = faction(&Deck::drafted_on(workshops(), seed)).unwrap();
            let rep = report(levers(), &f, &rules());
            for i in rep.items.iter().filter(|i| i.kind == points::Kind::Research) {
                let k = Study::of(&i.id).unwrap().kind;
                let least = i.discount.min_matter + i.discount.min_energy;
                got.entry(k).or_default().push((i.points, i.cost.total() as f64 / least, least > i.cost.total() as f64));
            }
        }
        println!("{:<14} {:>5} {:>22} {:>28} {:>10}", "", "decks", "points 10/50/90%", "price / least 10/50/90%", "under it");
        for (k, mut v) in got {
            let n = v.len();
            let at = |v: &[(f64, f64, bool)], q: f64| v[((n - 1) as f64 * q) as usize];
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let p = [0.1, 0.5, 0.9].map(|q| at(&v, q).0);
            v.sort_by(|a, b| a.1.total_cmp(&b.1));
            let c = [0.1, 0.5, 0.9].map(|q| at(&v, q).1);
            println!("{k:<14} {n:>5} {:>8.0} {:>6.0} {:>6.0} {:>12.2} {:>7.2} {:>7.2} {:>9.0}%", p[0], p[1], p[2], c[0], c[1], c[2], 100.0 * v.iter().filter(|x| x.2).count() as f64 / n as f64);
        }
    }

    /// The whole table, for a look: `cargo test -p autorts-sim cards::tests::table -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn table() {
        let l = levers();
        println!("{:<24} {:>8} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>6} {:>6} {:>6}", "card", "rarity", "matter", "energy", "supply", "hp", "dmg", "dps", "raw", "combat", "abil");
        for card in &cards().all() {
            let (u, p) = priced(card);
            let a = &u.attacks[0];
            println!(
                "{:<24} {:>8} {:>6} {:>6} {:>6} {:>5} {:>5.1} {:>5.1} {:>6.1} {:>6.1} {:>6.1}",
                u.name, card.rarity.word(), u.cost.matter, u.cost.energy, u.supply, u.health, a.damage, a.damage / a.cooldown, p.raw, p.combat, p.abilities
            );
        }
        for w in workers() {
            let f = faction(&Deck { worker: w.id.clone(), ..Deck::default() }).unwrap();
            let rep = report(l, &f, &rules());
        for it in &rep.items {
            println!("{:<12} raw {:>6.1} combat {:>5.1} roles {:>5.1} cost {:?} points {:>5.1} {:?}", it.name, it.raw, it.combat, it.roles, it.cost, it.points, it.flags.iter().map(|f| f.to_string()).collect::<Vec<_>>());
        }
        }
    }

    /// The share of its card an adjective takes, in points (design/cards.md, "The
    /// algorithm", 3): how much less its card is worth by the points rules without its trait
    /// (its tilt kept) than the Wild card of the same creature and rarity, the middle one of
    /// every creature at every rarity. Worth is the raw points, before the price's
    /// discounts. Lost's trait is its price, so its card is worth less as it is.
    fn share(cs: &Cards, palette: &Palette) -> f64 {
        let mut cs = cs.clone();
        cs.palettes.retain(|p| p.id != palette.id);
        cs.palettes.push(palette.clone());
        let l = levers();
        let bare = Palette { gives: Trait::None, ..palette.clone() };
        let mut given: Vec<f64> = Vec::new();
        for c in &cs.creatures {
            for r in Rarity::ALL.into_iter().filter(|r| cs.goes(c, palette, *r)) {
                let depth = cs.depth(r);
                let wild = cs.unit(&Card::new(&c.sprite, "wild", r)).unwrap_or_else(|e| panic!("{e}"));
                let card = Card::new(&c.sprite, &palette.id, r);
                let s = cs.solved(&card, l).unwrap_or_else(|e| panic!("{e}"));
                let body = cs.shaped(&card, (c, &bare), s.health, s.dps, s.g, s.supply, s.cost);
                given.push(1.0 - price(l, &body, depth).raw / price(l, &wild, depth).raw);
            }
        }
        given.sort_by(f64::total_cmp);
        given[given.len() / 2]
    }

    /// Each adjective's share at each rarity, the least, middle and most of the creatures it
    /// goes with, and the least build time the points rules allow those cards:
    /// `cargo test -p autorts-sim cards::tests::shares -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn shares() {
        let (cs, l) = (cards(), levers());
        for p in cs.palettes.iter().filter(|p| p.gives != Trait::None) {
            let bare = Palette { gives: Trait::None, ..p.clone() };
            for r in Rarity::ALL {
                let depth = cs.depth(r);
                let (mut given, mut time) = (Vec::new(), 0.0f64);
                for c in cs.creatures.iter().filter(|c| cs.goes(c, p, r)) {
                    let wild = cs.unit(&Card::new(&c.sprite, "wild", r)).unwrap();
                    let card = Card::new(&c.sprite, &p.id, r);
                    let s = cs.solved(&card, l).unwrap_or_else(|e| panic!("{e}"));
                    let body = cs.shaped(&card, (c, &bare), s.health, s.dps, s.g, s.supply, s.cost);
                    given.push(100.0 * (1.0 - price(l, &body, depth).raw / price(l, &wild, depth).raw));
                    time = time.max(price(l, &s.unit, depth).discount.min_time);
                }
                given.sort_by(f64::total_cmp);
                if let (Some(lo), Some(hi)) = (given.first(), given.last()) {
                    println!("{:<9} {:<8} {:>2} cards {lo:>5.1} {:>5.1} {hi:>5.1}%  least time {time:.1}", p.id, r.word(), given.len(), given[given.len() / 2]);
                }
            }
        }
    }

    /// The share every adjective is tuned to (design/cards.md, "The algorithm", 3): "about
    /// the same share of its card". Henry agreed it on 2026-12-20.
    const SHARE: f64 = 0.15;

    /// Each adjective takes about the same share of its card, within what rounding its one
    /// number leaves. Lost's share is its price's, set by what every other card costs above
    /// the lowest (`Price`, 25%), not by a number of its own: 11.9% since the creatures'
    /// defenses went to fives (11.7% before, and 12.9% before the lowest price came down a
    /// fifth); a third above would make it 15% (`tune`).
    #[test]
    fn every_adjective_takes_about_the_same_share() {
        let cs = cards();
        for p in cs.palettes.iter().filter(|p| p.gives != Trait::None) {
            let s = share(cs, p);
            // What a trait with no number to tune comes to: it takes what it can.
            let about = match p.gives {
                Trait::Thrift => 0.10..=SHARE + 0.025,
                // Half the build time, or as little as the rules allow a rare.
                Trait::Rapid { .. } => 0.08..=0.125,
                // Climbing is a tenth more of what it fights with, however strong.
                Trait::Climb => 0.07..=0.10,
                // Seeing the invisible is 25 points at any size: 20% of an uncommon card and
                // 12% of a rare (34% of a common, which it doesn't come in).
                Trait::Detect => 0.10..=0.21,
                // Invisible until it attacks is a quarter of what it fights with, more than an
                // adjective's share. *Claude's draft*, for Henry to decide.
                Trait::Veil { .. } => 0.19..=0.23,
                _ => SHARE - 0.025..=SHARE + 0.025,
            };
            assert!(about.contains(&s), "{}: {:.1}%", p.id, s * 100.0);
        }
    }

    /// Each adjective's one number, set so that it takes `SHARE` of its card, for putting
    /// into data/cards/cards.toml: `cargo test -p autorts-sim cards::tests::tune -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn tune() {
        let cs = cards();
        let with = |t: &Trait, x: f64| match t.clone() {
            Trait::Splash { .. } => Trait::Splash { radius: x },
            Trait::Poison { .. } => Trait::Poison { share: x },
            Trait::Slow { duration, .. } => Trait::Slow { move_percent: x, attack_percent: x / 2.0, duration },
            Trait::Weaken { duration, max_stacks, .. } => Trait::Weaken { defense_percent: x, attack_percent: x, duration, max_stacks },
            Trait::Defense { .. } => Trait::Defense { add: x },
            // What it gives, with what it takes for it kept.
            Trait::Shift { melee, ranged, special } if ranged > 0.0 => Trait::Shift { melee, ranged: x, special },
            Trait::Speed { .. } => Trait::Speed { percent: x },
            Trait::Regen { .. } => Trait::Regen { percent: x },
            Trait::Sight { .. } => Trait::Sight { add: x },
            t => t,
        };
        // Lost's share is its price's: it takes `SHARE` when every other card costs this much
        // above the lowest price.
        for p in cs.palettes.iter().filter(|p| p.gives == Trait::Thrift) {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..30 {
                let mid = (lo + hi) / 2.0;
                let mut at = cs.clone();
                at.price.above_lowest = mid;
                if share(&at, p) < SHARE { lo = mid } else { hi = mid }
            }
            println!("{}: {:.1}% now, its price; above_lowest {:.3} for {:.0}%", p.id, share(cs, p) * 100.0, lo, SHARE * 100.0);
        }
        for p in cs.palettes.iter().filter(|p| !matches!(p.gives, Trait::None | Trait::Thrift | Trait::Detect | Trait::Climb | Trait::Veil { .. } | Trait::Rapid { .. })) {
            let most = match p.gives {
                Trait::Splash { .. } => 2.0,
                Trait::Poison { .. } => 2.0,
                Trait::Slow { .. } => 90.0,
                Trait::Weaken { .. } => 40.0,
                Trait::Defense { .. } => 60.0,
                Trait::Shift { .. } => 90.0,
                Trait::Speed { .. } => 150.0,
                _ => 10.0,
            };
            let (mut lo, mut hi) = (0.0, most);
            for _ in 0..30 {
                let mid = (lo + hi) / 2.0;
                let q = Palette { gives: with(&p.gives, mid), ..p.clone() };
                if share(cs, &q) < SHARE { lo = mid } else { hi = mid }
            }
            println!("{}: {:.1}% now, {:.3} for {:.0}%", p.id, share(cs, p) * 100.0, lo, SHARE * 100.0);
        }
    }
}
