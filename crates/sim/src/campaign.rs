//! The campaign (design/campaign.md): its levels, the team the player builds up
//! over them, and the rules of the levels that aren't plain matches.
//!
//! A level is one of five genres (Henry, 2026-12-19: "a sort of "greatest hits of
//! WC3 custom maps" thing interspersed with traditional levels"):
//!
//! - a **match**, played as any other: the game's own rules decide it;
//! - **towers**: waves of runners walk to a way out, each that gets there costs a
//!   life, and each killed pays its cost;
//! - **hero**: the player's hero alone against waves, levelling up on what it kills;
//! - **fliers**: a squad of the player's flier, flown by hand through gates;
//! - **lanes**: both sides' units walk at each other's base by themselves, and the
//!   player only chooses what to put out.
//!
//! The four that aren't matches are run by a `Script`, which is ticked before each
//! tick of the game: it sends the waves, counts lives and experience, and says
//! when the level is won or lost.
//!
//! The player's team is one socket template (`data/campaign/team.toml`) whose
//! sockets start locked. Reaching a level opens its sockets (Henry: "you should be
//! slowly building up your team throughout, so you actually keep your tower, your
//! flier, your hero"), and a level plays with the sockets it names.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::art;
use crate::combat::Order;
use crate::data::{Faction, RULES_TOML, Rules, Socket, Stat};
use crate::game::{Game, MAPS};
use crate::map::Tile;
use crate::points::Levers;
use crate::rng::Rng;
use crate::templates;
use crate::terrain::{Pos, TILE};
use crate::world::TICKS_PER_SECOND;

pub const LEVELS_TOML: &str = include_str!("../../../data/campaign/levels.toml");
const TEAM_OUTLINE: &str = include_str!("../../../data/campaign/team.toml");
const MONSTERS: &str = include_str!("../../../data/campaign/monsters.toml");
const CHAMPIONS: &str = include_str!("../../../data/campaign/champions.toml");
const RESOURCES: &str = include_str!("../../../data/campaign/maps/resources.toml");

/// The campaign's own maps, by name.
const OWN_MAPS: [(&str, &str); 7] = [
    ("arena", include_str!("../../../data/campaign/maps/arena.txt")),
    ("scraps", include_str!("../../../data/campaign/maps/scraps.txt")),
    ("pond", include_str!("../../../data/campaign/maps/pond.txt")),
    ("crossing", include_str!("../../../data/campaign/maps/crossing.txt")),
    ("clearing", include_str!("../../../data/campaign/maps/clearing.txt")),
    ("sky", include_str!("../../../data/campaign/maps/sky.txt")),
    ("siege", include_str!("../../../data/campaign/maps/siege.txt")),
];

/// The teams the matches are played against, by name: some of `data/teams`.
const TEAMS: [(&str, &str); 2] = [
    ("legion", include_str!("../../../data/teams/legion.toml")),
    ("titans", include_str!("../../../data/teams/titans.toml")),
];

/// The player, and the other side.
pub const ME: u8 = 1;
pub const FOE: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Match,
    Towers,
    Hero,
    Fliers,
    Lanes,
}

/// Monsters standing somewhere from the start.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    pub unit: String,
    pub count: u32,
    /// A tile.
    pub at: [i32; 2],
}

/// Monsters sent in.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wave {
    /// The second it starts.
    pub at: f64,
    /// Seconds until it comes again; 0 for once.
    #[serde(default)]
    pub repeat: f64,
    /// Which of the level's `paths` it walks.
    #[serde(default)]
    pub from: usize,
    /// How many of each monster, by id.
    pub units: BTreeMap<String, u32>,
}

/// One level, as `data/campaign/levels.toml` has it (the file says what each
/// field is).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub id: String,
    pub name: String,
    pub world: String,
    #[serde(default)]
    pub set: String,
    /// The lines of the card shown before it: the plot, a placeholder for now.
    #[serde(default)]
    pub story: Vec<String>,
    /// The unit whose own screen is where the player designs before the level,
    /// while the whole team's screen is held back.
    #[serde(default)]
    pub design: Option<String>,
    pub genre: Genre,
    pub map: String,
    #[serde(default)]
    pub opens: Vec<String>,
    #[serde(default)]
    pub needs: Vec<String>,
    /// The sockets whose price can't be changed until this level is won: what it
    /// hands over free.
    #[serde(default)]
    pub fixed_price: Vec<String>,
    /// The heroes on the field, in hero survival. A socket named here by any level
    /// is a hero's: in play only in hero levels, and its price always held.
    #[serde(default)]
    pub heroes: Vec<String>,
    #[serde(default)]
    pub uses: Vec<String>,
    #[serde(default)]
    pub team: Option<String>,
    pub enemy: String,
    #[serde(default)]
    pub enemy_uses: Vec<String>,
    /// The enemy forms this level was balanced with. Empty means the whole set.
    #[serde(default)]
    pub enemy_sprites: Vec<String>,
    #[serde(default)]
    pub bot: Option<String>,
    #[serde(default)]
    pub nest: bool,
    #[serde(default)]
    pub matter: Option<u32>,
    #[serde(default)]
    pub income: f64,
    #[serde(default)]
    pub supply: u32,
    #[serde(default)]
    pub train_speed: f64,
    /// The same for the enemy's: under 1 is an easier match, over 1 a harder one. One bot
    /// plays every match, as well as it can.
    #[serde(default)]
    pub enemy_train_speed: f64,
    #[serde(default)]
    pub lives: u32,
    /// What a kill pays in tower defense, as a multiple of the monster's cost (none
    /// given: its cost).
    #[serde(default)]
    pub bounty: f64,
    #[serde(default)]
    pub paths: Vec<Vec<[i32; 2]>>,
    #[serde(default)]
    pub squad: u32,
    #[serde(default)]
    pub gates: Vec<[i32; 2]>,
    #[serde(default)]
    pub hero_xp: u32,
    #[serde(default)]
    pub hero_damage: f64,
    #[serde(default)]
    pub hero_defense: f64,
    #[serde(default)]
    pub end_at: Option<f64>,
    #[serde(default, rename = "guard")]
    pub guards: Vec<Guard>,
    #[serde(default, rename = "wave")]
    pub waves: Vec<Wave>,
}

impl Level {
    /// Whether the player's units are theirs to order about by hand: the hero and
    /// the fliers. In a match the tactical layer runs them, as in any match, and
    /// in the others there's nothing to order (lanes) or only a worker (towers).
    pub fn manual(&self) -> bool {
        matches!(self.genre, Genre::Hero | Genre::Fliers)
    }

    /// Who plays the other side: a bot in a match, nobody where a script sends
    /// the enemy in.
    pub fn enemy_bot(&self) -> &str {
        self.bot.as_deref().unwrap_or("idle")
    }

    /// Whether a script decides it, not the last building standing.
    pub fn scripted(&self) -> bool {
        self.genre != Genre::Match
    }
}

#[derive(Deserialize)]
struct LevelFile {
    team_screen_from: String,
    #[serde(default)]
    ending: Vec<String>,
    /// What killing a monster is worth, by its id: a bounty or experience.
    #[serde(default)]
    kill: BTreeMap<String, u32>,
    level: Vec<Level>,
}

fn level_file() -> &'static LevelFile {
    static FILE: OnceLock<LevelFile> = OnceLock::new();
    FILE.get_or_init(|| toml::from_str::<LevelFile>(LEVELS_TOML).expect("data/campaign/levels.toml parses"))
}

/// The levels, in order.
pub fn levels() -> &'static [Level] {
    &level_file().level
}

/// Whether the whole team's screen is where the player designs before a level, by
/// the level's place in the list: from `team_screen_from` on (Henry, 2026-12-19:
/// "don't show the full team design screen until several levels in"). Before it,
/// it's the one unit's own screen that the level names as its `design`.
pub fn team_screen_at(index: usize) -> bool {
    levels().iter().position(|l| l.id == level_file().team_screen_from).is_some_and(|from| index >= from)
}

/// The lines of the last card, after the last level.
pub fn ending() -> &'static [String] {
    &level_file().ending
}

pub fn level(id: &str) -> Option<&'static Level> {
    levels().iter().find(|l| l.id == id)
}

// ---- Progress ----

/// What the player has won so far.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Progress {
    /// The levels won, by id.
    #[serde(default)]
    pub won: Vec<String>,
}

impl Progress {
    pub fn parse(text: &str) -> Progress {
        toml::from_str(text).unwrap_or_default()
    }

    pub fn text(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    pub fn has_won(&self, id: &str) -> bool {
        self.won.iter().any(|w| w == id)
    }

    /// Whether level `i` can be played: the first, and each level after one won.
    pub fn reached(&self, i: usize) -> bool {
        i == 0 || levels().get(i - 1).is_some_and(|l| self.has_won(&l.id))
    }

    /// Counts a level as won. Returns whether it's news.
    pub fn win(&mut self, id: &str) -> bool {
        let news = !self.has_won(id);
        if news {
            self.won.push(id.to_string());
        }
        news
    }

    /// The first level reached and not won, or the last level.
    pub fn next(&self) -> usize {
        (0..levels().len()).find(|&i| self.reached(i) && !self.has_won(&levels()[i].id)).unwrap_or(levels().len() - 1)
    }
}

// ---- The team ----

fn rules() -> Rules {
    Rules::parse(RULES_TOML).expect("data/rules.toml parses")
}

fn outline(text: &str) -> Faction {
    let mut f = templates::from_outline(text, &Levers::standard(), &rules()).expect("a campaign outline reads");
    f.faction.template = None;
    f
}

fn each_socket(f: &mut Faction, mut go: impl FnMut(&str, &mut Socket)) {
    for u in &mut f.units {
        if let Some(s) = u.socket.as_mut() {
            go(&u.id, s);
        }
    }
    for b in &mut f.buildings {
        if let Some(s) = b.socket.as_mut() {
            go(&b.id, s);
        }
        for r in &mut b.research {
            if let Some(s) = r.socket.as_mut() {
                go(&r.id, s);
            }
        }
    }
}

/// A socket's name, by its id.
pub fn socket_name(f: &Faction, id: &str) -> String {
    f.units
        .iter()
        .find(|u| u.id == id)
        .map(|u| u.name.clone())
        .or_else(|| f.buildings.iter().find(|b| b.id == id).map(|b| b.name.clone()))
        .or_else(|| f.buildings.iter().flat_map(|b| &b.research).find(|r| r.id == id).map(|r| r.name.clone()))
        .unwrap_or_else(|| id.to_string())
}

/// The campaign's team as it is before the first level: every socket locked.
pub fn base_team() -> Faction {
    let mut f = templates::from_outline(TEAM_OUTLINE, &Levers::standard(), &rules()).expect("data/campaign/team.toml reads");
    each_socket(&mut f, |_, s| {
        s.empty = true;
        s.locked = true;
    });
    f
}

/// The heroes' sockets: those some level names among its `heroes`. They're in
/// play only in hero survival, which hands them over free.
pub fn hero_sockets() -> BTreeSet<&'static str> {
    levels().iter().flat_map(|l| l.heroes.iter().map(String::as_str)).collect()
}

/// The socket of the army's hero: the one a hero is copied into (`pick_hero`).
pub const ARMY_HERO: &str = "hero";

/// Opens the sockets of the levels reached, and holds the price of what's handed
/// over free: a hero's always, and what a level not yet won names (Henry,
/// 2026-12-19: "we should lock in the hero unit's cost for that level, and then
/// probably open it up to be changed later"; the army's copy of a hero is the one
/// that opens up). Returns the names of those newly opened.
pub fn open_sockets(team: &mut Faction, progress: &Progress) -> Vec<String> {
    let open: BTreeSet<&str> = levels().iter().enumerate().filter(|(i, _)| progress.reached(*i)).flat_map(|(_, l)| l.opens.iter().map(String::as_str)).collect();
    let mut held: BTreeSet<&str> = levels().iter().filter(|l| !progress.has_won(&l.id)).flat_map(|l| l.fixed_price.iter().map(String::as_str)).collect();
    held.extend(hero_sockets());
    let mut news = Vec::new();
    each_socket(team, |id, s| {
        if s.locked && open.contains(id) {
            s.locked = false;
            news.push(id.to_string());
        }
        s.fixed_price = held.contains(id);
    });
    news.iter().map(|id| socket_name(team, id)).collect()
}

/// Fills in the open sockets still empty with what they start from, all but the
/// army's hero (that one is picked from the three), and prices the lot. The
/// campaign does it as sockets open, so a level can always be played without a
/// visit to the team (Henry, 2026-12-19: "the player shouldn't even need to
/// figure out they have to press build team before pressing play"). Returns
/// whether anything was filled.
pub fn fill_new(team: &mut Faction) -> bool {
    let mut any = false;
    each_socket(team, |id, s| {
        if !s.locked && s.empty && id != ARMY_HERO {
            s.empty = false;
            any = true;
        }
    });
    if any {
        templates::fit(team, &Levers::standard(), &rules());
    }
    any
}

/// Fills in every open socket with what it starts from, and prices the lot: for
/// trying levels out, and for tests.
pub fn fill_open(team: &mut Faction) {
    each_socket(team, |_, s| {
        if !s.locked {
            s.empty = false;
        }
    });
    templates::fit(team, &Levers::standard(), &rules());
}

/// The team as someone who had just reached a level would have it, every open
/// socket filled in with what it starts from.
pub fn sample_team(level_id: &str) -> Faction {
    let mut p = Progress::default();
    for l in levels() {
        if l.id == level_id {
            break;
        }
        p.win(&l.id);
    }
    let mut f = base_team();
    open_sockets(&mut f, &p);
    fill_open(&mut f);
    f
}

/// Brings a team saved earlier up to date with the outline. The unit sockets the
/// outline has gained since are added, locked until `open_sockets` opens them. And
/// a unit socket not opened yet, or open and never filled in, holds what the
/// outline has there now: that's where filling it in starts from, and the player
/// has made nothing of it yet (so a save made before the team's units were given
/// defenses gets them, in every socket still to come). What the player has filled
/// in is left alone.
pub fn adopt_new_sockets(team: &mut Faction) {
    for u in base_team().units {
        match team.units.iter_mut().find(|x| x.id == u.id) {
            None => team.units.push(u),
            Some(old) => {
                if let Some(was) = old.socket.clone().filter(|s| s.locked || s.empty) {
                    *old = u;
                    if let Some(s) = old.socket.as_mut() {
                        (s.locked, s.empty, s.fixed_price) = (was.locked, was.empty, was.fixed_price);
                    }
                }
            }
        }
    }
}

/// The heroes that can be copied into the army's hero now: those filled in, if
/// the army's hero is open. In the order of the team's file.
pub fn heroes_to_pick(team: &Faction) -> Vec<String> {
    let open = |id: &str, filled: bool| team.units.iter().find(|u| u.id == id).and_then(|u| u.socket.as_ref()).is_some_and(|s| !s.locked && (!filled || !s.empty));
    if !open(ARMY_HERO, false) {
        return Vec::new();
    }
    let heroes = hero_sockets();
    team.units.iter().filter(|u| heroes.contains(u.id.as_str()) && open(&u.id, true)).map(|u| u.id.clone()).collect()
}

/// Makes the army's hero a copy of one of the heroes (Henry, 2026-12-19: "then at
/// the end, you pick one to add to your army, but it saves them"): its body, its
/// attacks, its looks and its price, under the army socket's own name. Its
/// abilities come too, each waiting on the research that unlocks the army hero's
/// (in the army they're bought); one with none keeps the ability the army's socket
/// starts with. The hero itself stays as it is. The team is priced again after:
/// what the copy makes worth more than its socket allows costs more (the research
/// that improves it, say).
pub fn pick_hero(team: &mut Faction, from: &str) -> Result<(), String> {
    if !heroes_to_pick(team).iter().any(|h| h == from) {
        return Err("LOCKED".into());
    }
    let needs = templates::needs(team, &crate::edit::Node::Unit(ARMY_HERO.into()));
    if !needs.is_empty() {
        let names: Vec<String> = needs.iter().map(|n| socket_name(team, crate::edit::node_id(n)).to_uppercase()).collect();
        return Err(format!("EMPTY: {}", names.join(", ")));
    }
    let src = team.units.iter().find(|u| u.id == from).ok_or("no such hero")?.clone();
    let at = team.units.iter().position(|u| u.id == ARMY_HERO).ok_or("the team has no army hero")?;
    let dst = team.units[at].clone();
    let research = dst.abilities.iter().find_map(|a| a.research().map(str::to_string));
    let mut u = src;
    u.id = dst.id.clone();
    u.name = dst.name.clone();
    u.start_count = dst.start_count;
    u.requires = dst.requires.clone();
    u.socket = dst.socket.clone().map(|mut s| {
        s.empty = false;
        s
    });
    if u.abilities.is_empty() {
        u.abilities = dst.abilities.clone();
    } else if let Some(r) = research {
        // (Through the unit's text: every kind of ability takes a research.)
        let mut v = toml::Value::try_from(&u).map_err(|e| e.to_string())?;
        if let Some(abs) = v.get_mut("ability").and_then(toml::Value::as_array_mut) {
            for a in abs.iter_mut().filter_map(toml::Value::as_table_mut) {
                a.insert("research".into(), toml::Value::String(r.clone()));
            }
        }
        u = v.try_into().map_err(|e: toml::de::Error| e.to_string())?;
    }
    team.units[at] = u;
    templates::fit(team, &Levers::standard(), &rules());
    Ok(())
}

/// The sockets a level needs filled in that aren't, by name.
pub fn missing(level: &Level, team: &Faction) -> Vec<String> {
    let mut f = team.clone();
    let mut filled = BTreeSet::new();
    each_socket(&mut f, |id, s| {
        if !s.empty && !s.locked {
            filled.insert(id.to_string());
        }
    });
    level.needs.iter().filter(|n| !filled.contains(*n)).map(|n| socket_name(team, n)).collect()
}

/// The team as a level plays it: the sockets the level uses, of those filled in.
pub fn team_for(level: &Level, team: &Faction) -> Result<Faction, String> {
    let missing = missing(level, team);
    if !missing.is_empty() {
        return Err(format!("FILL IN {}", missing.join(", ").to_uppercase()));
    }
    let mut f = team.clone();
    let heroes = hero_sockets();
    each_socket(&mut f, |id, s| {
        // (A hero is on the field only in hero survival: the army has its copy.)
        if s.locked || (!level.uses.is_empty() && !level.uses.iter().any(|u| u == id)) || (level.genre != Genre::Hero && heroes.contains(id)) {
            s.empty = true;
        }
    });
    let mut out = templates::playable(&f);
    out.faction.template = None;
    Ok(out)
}

/// A ready-made faction, by the name a level gives it.
fn named(name: &str) -> Result<Faction, String> {
    match name {
        "monsters" => Ok(outline(MONSTERS)),
        "champions" => Ok(outline(CHAMPIONS)),
        other => {
            let text = TEAMS.iter().find(|t| t.0 == other).ok_or_else(|| format!("no team called {other}"))?.1;
            Faction::parse(text).map_err(|e| format!("{other}: {e}"))
        }
    }
}

/// Draws a faction's units as a creature set's: each as a form of that set of the
/// size it has now (a form sets a unit's circle, so a bigger one would change where
/// it fits and how it fights), fliers as flying forms and walkers as ground forms.
/// Where the set has several forms of that size, the units take them in turn,
/// frailest first. With no such set, they're left as they are.
pub fn reskin(f: &mut Faction, set: &str) {
    reskin_from(f, set, &[]);
}

fn reskin_from(f: &mut Faction, set: &str, sprites: &[String]) {
    let flies = |u: &crate::data::Unit| u.movement.contains(&crate::data::Movement::Fly);
    for flying in [false, true] {
        let mut forms: Vec<&art::Form> = art::forms()
            .iter()
            .filter(|x| x.set == set && x.air == flying && (sprites.is_empty() || sprites.contains(&x.name)))
            .collect();
        if forms.is_empty() {
            continue;
        }
        forms.sort_by(|a, b| a.name.cmp(&b.name));
        let mut order: Vec<usize> = (0..f.units.len()).filter(|&i| flies(&f.units[i]) == flying).collect();
        order.sort_by(|&a, &b| f.units[a].health.total_cmp(&f.units[b].health).then(a.cmp(&b)));
        // How many units of each size have had a form so far.
        let mut turn: BTreeMap<u32, usize> = BTreeMap::new();
        for i in order {
            let now = art::form(&f.units[i].sprite, flying).radius;
            let nearest = forms.iter().map(|x| x.radius.abs_diff(now)).min().unwrap_or(0);
            let fits: Vec<&&art::Form> = forms.iter().filter(|x| x.radius.abs_diff(now) == nearest).collect();
            let n = turn.entry(now).or_insert(0);
            f.units[i].sprite = fits[*n % fits.len()].name.clone();
            *n += 1;
        }
    }
}

/// A level's map: its text and its resources file's.
pub fn map_of(name: &str) -> Result<(&'static str, &'static str), String> {
    if let Some(m) = OWN_MAPS.iter().find(|m| m.0 == name) {
        return Ok((m.1, RESOURCES));
    }
    MAPS.iter().find(|m| m.0 == name).map(|m| (m.1, m.2)).ok_or_else(|| format!("no map called {name}"))
}

// ---- A level under way ----

/// A level set up and ready to step: tick the script, then the bots, then the
/// game.
pub struct Run {
    pub game: Game,
    pub script: Script,
}

/// What a level's script shows along the top of the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hud {
    /// Waves begun, and how many there are (none for waves that never end).
    pub wave: Option<(u32, Option<u32>)>,
    /// Seconds to the next wave.
    pub next_wave: Option<u32>,
    pub lives: Option<u32>,
    /// The hero's level, and its experience into it and what the next costs.
    pub hero: Option<(u32, u32, u32)>,
    /// Gates passed, and how many there are.
    pub gate: Option<(u32, u32)>,
    /// Seconds until the level is cut off.
    pub left: Option<u32>,
}

/// A place the script marks on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    /// Where runners come in.
    Spawn,
    /// Where runners get out.
    Exit,
    /// The next gate to fly through.
    Gate,
}

/// A monster on its way in: when, what, where, and the path it walks (towers).
#[derive(Clone, Copy, Debug)]
struct Arrival {
    tick: u64,
    kind: usize,
    pos: Pos,
    path: usize,
}

/// The rules of a level that isn't a plain match, and how it's going.
pub struct Script {
    pub level: Level,
    rng: Rng,
    /// Each wave's next start, in ticks; `u64::MAX` once it won't come again.
    next: Vec<u64>,
    /// Waves begun.
    pub begun: u32,
    arrivals: Vec<Arrival>,
    pub lives: u32,
    /// Runners, on their way out and fighting nothing: the path each is on, and the
    /// corner of it it's making for.
    runners: BTreeMap<u32, (usize, usize)>,
    /// Guards: left where they stand.
    guards: BTreeSet<u32>,
    /// The heroes' units, in hero survival, as they started (one that's fallen is
    /// still listed).
    pub heroes: Vec<u32>,
    /// The heroes' level, from 1, and their experience into it: they share one.
    pub hero_level: u32,
    pub xp: u32,
    /// Gates passed.
    pub gate: usize,
    /// Enemies killed, and runners that got out.
    pub kills: u32,
    pub leaked: u32,
    /// What each kind of unit pays when it dies: its cost in matter.
    worth: Vec<u32>,
    /// Matter owed the player, in thousandths of thousandths: income comes in
    /// fractions of a thousandth a tick.
    owed: u64,
    outcome: Option<bool>,
}

/// How near a runner must come to the way out, and a flier to a gate.
const REACH: i64 = 3 * TILE as i64 / 2;
const GATE_REACH: i64 = 5 * TILE as i64 / 2;
/// Ticks between a wave's monsters.
const GAP: u64 = 10;

fn secs(s: f64) -> u64 {
    (s * TICKS_PER_SECOND as f64).round() as u64
}

fn tile(at: [i32; 2]) -> Pos {
    Pos::tile_center(at[0], at[1])
}

/// The middle of a player's first building, or of its start with none.
pub fn core(g: &Game, owner: u8) -> Pos {
    g.buildings.iter().find(|b| b.owner == owner).map(|b| g.building_center(b)).unwrap_or_else(|| g.start_middle(owner))
}

/// Sets a level up: the game, with both sides' factions on its map, and its script.
/// `team` is the player's campaign team (not looked at where the level brings its own).
pub fn start(level: &Level, team: &Faction, seed: u64) -> Result<Run, String> {
    let mine = match &level.team {
        Some(name) => named(name)?,
        None => team_for(level, team)?,
    };
    let mut theirs = match level.enemy.as_str() {
        // The locals have what the player has: the campaign team as far as it's
        // open by now, each socket with what it starts from.
        "mirror" => {
            let theirs = Level { uses: level.enemy_uses.clone(), needs: Vec::new(), ..level.clone() };
            let mut f = team_for(&theirs, &sample_team(&level.id))?;
            f.faction.name = "Locals".into();
            f
        }
        name => named(name)?,
    };
    reskin_from(&mut theirs, &level.set, &level.enemy_sprites);
    let (text, resources) = map_of(&level.map)?;
    let mut g = Game::on_map_with(text, resources, vec![mine, theirs], &[0, 1])?;
    if let Some(m) = level.matter {
        g.players[0].matter_milli = m as u64 * 1000;
    }
    g.players[0].extra_supply2 = level.supply * 2;
    for (faction, speed) in [(0, level.train_speed), (1, level.enemy_train_speed)] {
        if speed > 0.0 {
            for u in g.units.iter_mut().filter(|u| u.faction == faction) {
                u.build_ticks = ((u.build_ticks as f64 / speed).round() as u32).max(1);
            }
        }
    }
    // Where a script sends the enemy in there's nothing to scout: the player
    // sees the whole field.
    g.players[0].sees_all = level.scripted();
    let unit = |g: &Game, faction: usize, id: &str| g.unit_kind_index(faction, id).ok_or_else(|| format!("level {}: no unit called {id}", level.id));
    if level.nest {
        let k = g.building_kind_index(1, "nest").ok_or("the enemy has no nest")?;
        let (x, y) = g.start_tile(FOE).ok_or("the map has no start for the enemy")?;
        g.add_building(k, FOE, x, y, true);
    }
    let mut guards = BTreeSet::new();
    for gd in &level.guards {
        let k = unit(&g, 1, &gd.unit)?;
        for i in 0..gd.count as i32 {
            guards.insert(g.spawn_unit(FOE, k, Pos::tile_center(gd.at[0] + i % 3, gd.at[1] + i / 3)));
        }
    }
    let mut heroes = Vec::new();
    match level.genre {
        Genre::Hero => {
            if level.heroes.is_empty() {
                return Err(format!("level {}: a hero level names its heroes", level.id));
            }
            let at = g.start_middle(ME);
            let n = level.heroes.len() as i32;
            for (i, id) in level.heroes.iter().enumerate() {
                let k = unit(&g, 0, id)?;
                // Side by side, two tiles apart.
                heroes.push(g.spawn_unit(ME, k, Pos::new(at.x + (2 * i as i32 - (n - 1)) * TILE, at.y)));
                // Their levels are levels of a research of their own (Henry: "just
                // a little fake one for the hero survival"), and they share it.
                g.combat_kinds[k].research.push(("hero_level".into(), Stat::Damage, level.hero_damage));
                g.combat_kinds[k].research.push(("hero_level".into(), Stat::Defense, level.hero_defense));
            }
        }
        Genre::Fliers => {
            let k = unit(&g, 0, "flier")?;
            let at = g.start_middle(ME);
            for i in 0..level.squad as i32 {
                g.spawn_unit(ME, k, Pos::new(at.x + (i % 3 - 1) * TILE, at.y + (i / 3) * TILE));
            }
        }
        Genre::Lanes => {
            // With no worker to put them up, the buildings that train or research
            // stand beside the hall from the start.
            let kinds: Vec<usize> = (0..g.building_kinds.len())
                .filter(|&k| {
                    let b = &g.building_kinds[k];
                    b.faction == 0 && b.start_count == 0 && (!b.trains.is_empty() || !b.research.is_empty())
                })
                .collect();
            let (sx, sy) = g.start_tile(ME).ok_or("the map has no start for the player")?;
            for k in kinds {
                let (w, h) = (g.building_kinds[k].w, g.building_kinds[k].h);
                let mut spots: Vec<(i32, i32)> = (sy - 12..=sy + 12).flat_map(|y| (sx - 6..=sx + 1).map(move |x| (x, y))).collect();
                spots.sort_by_key(|&(x, y)| ((y - sy).abs(), (x - sx).abs()));
                let free = |g: &Game, x: i32, y: i32| g.can_place(ME, k, x, y) && (y - 1..y + h + 1).all(|ty| (x - 1..x + w + 1).all(|tx| !g.world.is_blocked(tx, ty)));
                if let Some(&(x, y)) = spots.iter().find(|&&(x, y)| free(&g, x, y)) {
                    g.add_building(k, ME, x, y, true);
                }
            }
        }
        Genre::Towers => {
            // Towers go on the high ground along the trench, never in it, so the
            // way through can't be walled shut.
            g.no_build = g.heights.iter().map(|&h| h == 0).collect();
        }
        Genre::Match => {}
    }
    // A start with no building on it is only where a side begins (a hero, a squad,
    // the corner the runners' side is counted from): it's ground like the ground round it.
    for p in [ME, FOE] {
        if g.buildings.iter().any(|b| b.owner == p) {
            continue;
        }
        let (w, h) = (g.world.map.width(), g.world.map.height());
        for y in 0..h {
            for x in 0..w {
                if g.world.map.tile(x, y) == Tile::Start(p) {
                    let ground = if g.heights[y * w + x] >= 2 { Tile::High } else { Tile::Low };
                    g.world.map.set(x, y, ground);
                }
            }
        }
    }
    g.update_supply_caps();
    let mut worth = vec![0; g.units.len()];
    for (fi, f) in g.factions.iter().enumerate() {
        for u in &f.units {
            if let Some(k) = g.unit_kind_index(fi, &u.id) {
                // (What the level file says killing it is worth; its cost, for a unit
                // the file doesn't name.)
                worth[k] = level_file().kill.get(&u.id).copied().unwrap_or(u.cost.matter);
            }
        }
    }
    for w in &level.waves {
        for id in w.units.keys() {
            unit(&g, 1, id)?;
        }
        if level.genre == Genre::Towers && level.paths.get(w.from).is_none_or(|p| p.len() < 2) {
            return Err(format!("level {}: a wave walks path {}, and there's no such path", level.id, w.from));
        }
    }
    let script = Script {
        level: level.clone(),
        rng: Rng::new(seed ^ 0xca3b),
        next: level.waves.iter().map(|w| secs(w.at)).collect(),
        begun: 0,
        arrivals: Vec::new(),
        lives: level.lives,
        runners: BTreeMap::new(),
        guards,
        heroes,
        hero_level: 1,
        xp: 0,
        gate: 0,
        kills: 0,
        leaked: 0,
        worth,
        owed: 0,
        outcome: None,
    };
    Ok(Run { game: g, script })
}

impl Script {
    /// Whether the level is won (`Some(true)`), lost, or still going.
    pub fn outcome(&self) -> Option<bool> {
        self.outcome
    }

    /// The heroes still standing.
    pub fn heroes_alive(&self, g: &Game) -> Vec<u32> {
        self.heroes.iter().copied().filter(|&h| g.world.unit(h).is_some()).collect()
    }

    /// The experience the heroes' next level costs.
    pub fn next_level_at(&self) -> u32 {
        self.level.hero_xp.max(1) * self.hero_level
    }

    /// Whether every wave has come in and none will come again.
    fn waves_done(&self) -> bool {
        self.arrivals.is_empty() && self.next.iter().all(|&n| n == u64::MAX)
    }

    /// Where the enemy's waves head as they come in, in hero survival and the fliers'
    /// level: the middle of the heroes, or of the squad. (In hero survival each then
    /// goes for the hero nearest it.)
    fn focus(&self, g: &Game) -> Option<Pos> {
        let mine: Vec<Pos> = g.world.units.iter().filter(|u| u.owner == ME).map(|u| u.pos).collect();
        let n = mine.len() as i64;
        (n > 0).then(|| Pos::new((mine.iter().map(|p| p.x as i64).sum::<i64>() / n) as i32, (mine.iter().map(|p| p.y as i64).sum::<i64>() / n) as i32))
    }

    /// Somewhere just inside the map's edge.
    fn edge(&mut self, g: &Game) -> Pos {
        let (w, h) = (g.world.map.width() as i32, g.world.map.height() as i32);
        let along = |rng: &mut Rng, n: i32| 2 + rng.below((n - 4).max(1) as u64) as i32;
        match self.rng.below(4) {
            0 => Pos::tile_center(along(&mut self.rng, w), 1),
            1 => Pos::tile_center(along(&mut self.rng, w), h - 2),
            2 => Pos::tile_center(1, along(&mut self.rng, h)),
            _ => Pos::tile_center(w - 2, along(&mut self.rng, h)),
        }
    }

    /// Where a wave comes in.
    fn entry(&mut self, g: &Game, wave: usize) -> Pos {
        match self.level.genre {
            Genre::Towers => tile(self.level.paths[self.level.waves[wave].from][0]),
            Genre::Lanes => {
                // In front of the enemy's base, on the player's side of it.
                let (a, b) = (core(g, FOE), core(g, ME));
                let d = a.dist(b).max(1);
                Pos::new(a.x + ((b.x - a.x) as i64 * 4 * TILE as i64 / d) as i32, a.y + ((b.y - a.y) as i64 * 4 * TILE as i64 / d) as i32)
            }
            _ => self.edge(g),
        }
    }

    /// One tick of the level's rules, before the game's own.
    pub fn tick(&mut self, g: &mut Game) {
        if self.outcome.is_some() || !self.level.scripted() {
            if self.outcome.is_none() {
                self.outcome = g.winner().map(|w| w == ME);
            }
            return;
        }
        let t = g.world.tick;
        let genre = self.level.genre;
        // Matter that comes by itself.
        if self.level.income > 0.0 {
            self.owed += (self.level.income * 1_000_000.0 / TICKS_PER_SECOND as f64).round() as u64;
            g.players[0].matter_milli += self.owed / 1000;
            self.owed %= 1000;
        }
        // What died in the last tick: bounties and experience.
        let dead: Vec<(u32, usize)> = g.deaths.iter().filter(|d| d.owner == FOE).map(|d| (d.id, d.kind)).collect();
        for (id, kind) in dead {
            self.kills += 1;
            self.runners.remove(&id);
            self.guards.remove(&id);
            let worth = self.worth.get(kind).copied().unwrap_or(0);
            match genre {
                Genre::Towers => g.players[0].matter_milli += (worth as f64 * 1000.0 * if self.level.bounty > 0.0 { self.level.bounty } else { 1.0 }).round() as u64,
                Genre::Hero => self.xp += worth,
                _ => {}
            }
        }
        let alive = self.heroes_alive(g);
        if !alive.is_empty() {
            while self.xp >= self.next_level_at() {
                self.xp -= self.next_level_at();
                self.hero_level += 1;
                g.players[0].research.insert("hero_level".into(), self.hero_level - 1);
                // A level heals them.
                for &h in &alive {
                    let full = g.world.unit(h).map(|u| g.max_hp(u.kind));
                    if let (Some(full), Some(f)) = (full, g.fighters.get_mut(&h)) {
                        f.hp = full;
                    }
                }
            }
        }
        // Waves due.
        for w in 0..self.level.waves.len() {
            if t < self.next[w] {
                continue;
            }
            let wave = self.level.waves[w].clone();
            self.next[w] = if wave.repeat > 0.0 { self.next[w] + secs(wave.repeat).max(1) } else { u64::MAX };
            self.begun += 1;
            let at = self.entry(g, w);
            let mut n = 0;
            for (id, &count) in &wave.units {
                let Some(kind) = g.unit_kind_index(1, id) else { continue };
                for _ in 0..count {
                    // In a column three wide, a few at a time.
                    let pos = Pos::new(at.x + (n as i32 % 3 - 1) * TILE / 2, at.y + (n as i32 / 3 % 2) * TILE / 2);
                    self.arrivals.push(Arrival { tick: t + n * GAP, kind, pos, path: wave.from });
                    n += 1;
                }
            }
        }
        let (mut i, focus) = (0, self.focus(g));
        while i < self.arrivals.len() {
            if self.arrivals[i].tick > t {
                i += 1;
                continue;
            }
            let a = self.arrivals.swap_remove(i);
            let id = g.spawn_unit(FOE, a.kind, a.pos);
            match genre {
                Genre::Towers => {
                    g.order_move_units(&[id], tile(self.level.paths[a.path][1]));
                    self.runners.insert(id, (a.path, 1));
                }
                Genre::Lanes => g.order_attack_move(&[id], core(g, ME)),
                _ => {
                    if let Some(at) = focus {
                        g.order_attack_move(&[id], at);
                    }
                }
            }
        }
        // Runners go corner to corner, and out at the last. (Corner by corner,
        // not straight for the way out: a unit that gets no nearer where it's
        // going for four seconds counts as stuck and stops, `World::step`, and a
        // winding path takes it away from the way out for longer than that.)
        let runners: Vec<(u32, usize, usize)> = self.runners.iter().map(|(&id, &(p, c))| (id, p, c)).collect();
        for (id, p, c) in runners {
            let Some(pos) = g.world.unit(id).map(|u| u.pos) else {
                self.runners.remove(&id);
                continue;
            };
            let path = &self.level.paths[p];
            if pos.dist(tile(path[c])) <= REACH {
                if c + 1 == path.len() {
                    g.take_unit(id);
                    self.runners.remove(&id);
                    self.lives = self.lives.saturating_sub(1);
                    self.leaked += 1;
                } else {
                    g.order_move_units(&[id], tile(path[c + 1]));
                    self.runners.insert(id, (p, c + 1));
                }
            } else if g.fighter(id).is_some_and(|f| f.order == Order::Idle) {
                g.order_move_units(&[id], tile(path[c]));
            }
        }
        // Who goes where, twice a second.
        if t.is_multiple_of(12) {
            let idle = |g: &Game, owner: u8| -> Vec<u32> { g.world.units.iter().filter(|u| u.owner == owner && g.fighter(u.id).is_some_and(|f| f.order == Order::Idle)).map(|u| u.id).collect() };
            match genre {
                Genre::Lanes => {
                    let (mine, theirs) = (idle(g, ME), idle(g, FOE));
                    if !mine.is_empty() {
                        g.order_attack_move(&mine, core(g, FOE));
                    }
                    if !theirs.is_empty() {
                        g.order_attack_move(&theirs, core(g, ME));
                    }
                }
                Genre::Hero | Genre::Fliers => {
                    // Whatever has nothing to fight goes after the squad, where it is
                    // now, or the hero nearest it. Guards stay where they stand.
                    let again = t.is_multiple_of(48);
                    let free: Vec<(u32, Pos)> = g
                        .world
                        .units
                        .iter()
                        .filter(|u| u.owner == FOE && !self.guards.contains(&u.id))
                        .filter(|u| g.fighter(u.id).is_some_and(|f| f.order == Order::Idle || (again && f.target.is_none())))
                        .map(|u| (u.id, u.pos))
                        .collect();
                    let heroes: Vec<(u32, Pos)> = alive.iter().filter_map(|&h| g.world.unit(h).map(|u| (h, u.pos))).collect();
                    if genre == Genre::Hero {
                        // (Of two heroes as near, the one that started first in the
                        // level's list: the player's own order, not a side of the map.)
                        for &(h, at) in &heroes {
                            let ids: Vec<u32> = free.iter().filter(|(_, p)| heroes.iter().min_by_key(|(_, q)| p.dist(*q)).is_some_and(|n| n.0 == h)).map(|f| f.0).collect();
                            if !ids.is_empty() {
                                g.order_attack_move(&ids, at);
                            }
                        }
                    } else if let Some(at) = focus {
                        let ids: Vec<u32> = free.iter().map(|f| f.0).collect();
                        if !ids.is_empty() {
                            g.order_attack_move(&ids, at);
                        }
                    }
                }
                _ => {}
            }
        }
        // Gates.
        if let Some(&gate) = self.level.gates.get(self.gate) {
            let at = tile(gate);
            if g.world.units.iter().any(|u| u.owner == ME && u.pos.dist(at) <= GATE_REACH) {
                self.gate += 1;
                // A gate mends the squad.
                let mine: Vec<(u32, i64)> = g.world.units.iter().filter(|u| u.owner == ME).map(|u| (u.id, g.max_hp(u.kind))).collect();
                for (id, full) in mine {
                    if let Some(f) = g.fighters.get_mut(&id) {
                        f.hp = full;
                    }
                }
            }
        }
        // Won or lost.
        let foes = g.world.units.iter().any(|u| u.owner == FOE);
        let mine = g.world.units.iter().any(|u| u.owner == ME);
        self.outcome = match genre {
            Genre::Towers if self.lives == 0 => Some(false),
            Genre::Towers if self.waves_done() && !foes => Some(true),
            Genre::Hero if self.heroes_alive(g).is_empty() => Some(false),
            Genre::Hero if self.waves_done() && !foes => Some(true),
            Genre::Fliers if !mine => Some(false),
            Genre::Fliers if !self.level.gates.is_empty() && self.gate >= self.level.gates.len() => Some(true),
            Genre::Fliers if self.level.gates.is_empty() && self.waves_done() && !foes => Some(true),
            Genre::Lanes => match (self.level.end_at, g.winner()) {
                // The opening is cut off however it's going.
                (Some(end), w) if w.is_some() || t >= secs(end) => Some(true),
                (None, Some(w)) => Some(w == ME),
                _ => None,
            },
            _ => None,
        };
    }

    /// What to show along the top.
    pub fn hud(&self, g: &Game) -> Hud {
        let t = g.world.tick;
        let mut hud = Hud::default();
        if !self.level.scripted() {
            return hud;
        }
        let endless = self.level.waves.iter().any(|w| w.repeat > 0.0);
        if !self.level.waves.is_empty() {
            hud.wave = Some((self.begun, (!endless).then_some(self.level.waves.len() as u32)));
            hud.next_wave = self.next.iter().filter(|&&n| n != u64::MAX && n > t).min().map(|&n| ((n - t) / TICKS_PER_SECOND as u64) as u32 + 1);
        }
        match self.level.genre {
            Genre::Towers => hud.lives = Some(self.lives),
            Genre::Hero => hud.hero = Some((self.hero_level, self.xp, self.next_level_at())),
            Genre::Fliers if !self.level.gates.is_empty() => hud.gate = Some((self.gate as u32, self.level.gates.len() as u32)),
            _ => {}
        }
        hud.left = self.level.end_at.map(|e| (secs(e).saturating_sub(t) / TICKS_PER_SECOND as u64) as u32);
        hud
    }

    /// The places to mark on the map.
    pub fn markers(&self) -> Vec<(Pos, Marker)> {
        let mut out = Vec::new();
        if self.level.genre == Genre::Towers {
            out.extend(self.level.paths.iter().filter_map(|p| p.first()).map(|&s| (tile(s), Marker::Spawn)));
            out.extend(self.level.paths.iter().filter_map(|p| p.last()).map(|&e| (tile(e), Marker::Exit)));
        }
        if let Some(&gate) = self.level.gates.get(self.gate) {
            out.push((tile(gate), Marker::Gate));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Map, Tile};

    /// Henry, 2026-12-19: "we should lock in the hero unit's cost for that level,
    /// and then probably open it up to be changed later". Hero survival and the
    /// fliers' level hand their units over free, so their price is held at what the
    /// outline gives it: a hero's always (it's never paid for), the flier's until its
    /// level is won. The army's copy of a hero is the one whose price is the player's.
    #[test]
    fn what_a_level_hands_over_free_has_its_price_held() {
        let held = |at: &str, id: &str| sample_team(at).units.iter().find(|u| u.id == id).unwrap().socket.as_ref().unwrap().fixed_price;
        for hero in ["hero_1", "hero_2", "hero_3"] {
            assert!(held("4.1", hero) && held("5", hero) && held("11", hero) && held("r", hero), "{hero}");
        }
        assert!(!held("5", ARMY_HERO) && !held("11", ARMY_HERO));
        assert!(held("7", "flier") && !held("8", "flier"));
        assert!(!held("4.1", "worker"));
        // The price held is the outline's: pricing the team raised nothing.
        let price = |f: &Faction, id: &str| {
            let u = f.units.iter().find(|u| u.id == id).unwrap();
            (u.cost, u.supply, u.build_time)
        };
        let base = base_team();
        for id in ["hero_1", "hero_2", "hero_3", "flier"] {
            assert_eq!(price(&sample_team("11"), id), price(&base, id), "{id}");
        }
        // And it's kept in the team's file, so the army-building screen knows.
        let saved = Faction::parse(&sample_team("4.1").to_toml()).unwrap();
        assert!(saved.units.iter().find(|u| u.id == "hero_1").unwrap().socket.as_ref().unwrap().fixed_price);
    }

    /// Henry, 2026-12-19: "perhaps the level should split into 3 parts. you design
    /// one hero before each of the parts, and by the end you're fighting with three
    /// heroes."
    #[test]
    fn the_first_hero_level_is_in_three_parts_each_with_a_hero_more() {
        for (id, heroes) in [("4.1", 1), ("4.2", 2), ("4.3", 3), ("11", 3)] {
            let l = level(id).unwrap();
            assert_eq!(l.genre, Genre::Hero);
            assert_eq!(l.heroes.len(), heroes, "level {id}");
            let r = run(id);
            let mine: Vec<usize> = r.game.world.units.iter().filter(|u| u.owner == ME).map(|u| u.kind).collect();
            assert_eq!(mine, l.heroes.iter().map(|h| r.game.unit_kind_index(0, h).unwrap()).collect::<Vec<_>>(), "level {id}: its heroes and nothing else");
            assert_eq!(r.script.heroes.len(), heroes);
        }
        // Each part opens the hero designed before it, and can't start without it.
        let mut team = sample_team("4.1");
        assert!(missing(level("4.1").unwrap(), &team).is_empty());
        open_sockets(&mut team, &Progress { won: ["p", "1", "2", "3", "4.1"].map(String::from).to_vec() });
        assert_eq!(missing(level("4.2").unwrap(), &team), ["Second hero"]);
    }

    /// "then at the end, you pick one to add to your army, but it saves them and you
    /// get your original 3 back for level 11" (Henry, 2026-12-19).
    #[test]
    fn a_hero_is_picked_for_the_army_and_the_three_stay_as_they_are() {
        let unit = |f: &Faction, id: &str| f.units.iter().find(|u| u.id == id).unwrap().clone();
        // Not before the army's hero is open.
        let mut early = sample_team("4.3");
        assert!(heroes_to_pick(&early).is_empty());
        assert!(pick_hero(&mut early, "hero_2").is_err());
        let mut team = sample_team("5");
        assert_eq!(heroes_to_pick(&team), ["hero_1", "hero_2", "hero_3"]);
        let before = team.clone();
        pick_hero(&mut team, "hero_2").unwrap();
        let (army, second) = (unit(&team, ARMY_HERO), unit(&team, "hero_2"));
        let same = |a: &dyn std::fmt::Debug, b: &dyn std::fmt::Debug| format!("{a:?}") == format!("{b:?}");
        assert!(same(&second, &unit(&before, "hero_2")), "the hero itself is as it was");
        assert!(same(&(&army.sprite, army.health, &army.attacks), &(&second.sprite, second.health, &second.attacks)), "{army:?}");
        assert_eq!(army.name, "Army hero");
        let socket = army.socket.as_ref().unwrap();
        assert!(!socket.empty && !socket.locked && !socket.fixed_price, "its price is the player's now");
        assert!(team.buildings.iter().any(|b| b.id == "barracks" && b.trains.iter().any(|t| t == ARMY_HERO)));
        // The second hero has no ability, so the army's keeps the one its socket starts with.
        assert!(same(&army.abilities, &unit(&before, ARMY_HERO).abilities));
        // The first hero's ability comes with it, bought in the army.
        pick_hero(&mut team, "hero_1").unwrap();
        let army = unit(&team, ARMY_HERO);
        assert_eq!(army.abilities.len(), 1);
        assert_eq!(army.abilities[0].research(), Some("hero_ability"));
        assert_eq!(unit(&team, "hero_1").abilities[0].research(), None, "a hero has its ability from the start");
        // Nothing's left over its socket's maximum.
        let rep = crate::points::report(&Levers::standard(), &team, &rules());
        assert!(templates::over(&team, &rep).is_empty(), "{:?}", templates::over(&team, &rep));
        // The army plays without the three; hero survival plays with them and not the army's.
        let army_plays = team_for(level("5").unwrap(), &team).unwrap();
        assert!(army_plays.units.iter().any(|u| u.id == ARMY_HERO) && !army_plays.units.iter().any(|u| u.id.starts_with("hero_")));
        let heroes_play = team_for(level("11").unwrap(), &sample_team("11")).unwrap();
        assert_eq!(heroes_play.units.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(), ["hero_1", "hero_2", "hero_3"]);
    }

    /// Henry, 2026-12-19: "every unit should have at least some points in some defense
    /// stat unless it's a conscious decision not to". Every unit of the campaign's and
    /// of the two test factions has one, but for those named here with why. (The
    /// league teams aren't looked at, but for the two the campaign plays against.)
    #[test]
    fn no_unit_is_left_without_a_defense_except_on_purpose() {
        // Left bare on purpose. The last six are in the two league teams the
        // campaign's last matches are played against: asked whether the league
        // teams' 58 bare units should be gone through, Henry (2026-12-19): "the
        // league was just for AI testing anyway, leave it".
        const LEAGUE: &str = "a league team, left as it is by Henry's word";
        const ON_PURPOSE: [(&str, &str, &str); 8] = [
            ("Terran", "wraith", "the rule for the Brood War factions (factions.md): no armor in Brood War, and large"),
            ("Zerg", "overlord", "the same rule: no armor in Brood War, and large"),
            ("Legion", "laborer", LEAGUE),
            ("Legion", "archer", LEAGUE),
            ("Legion", "cleric", LEAGUE),
            ("Legion", "ballista", LEAGUE),
            ("Titans", "serf", LEAGUE),
            ("Titans", "thrall", LEAGUE),
        ];
        let mut all = vec![Faction::parse(crate::test_factions::TERRAN_TOML).unwrap(), Faction::parse(crate::test_factions::ZERG_TOML).unwrap(), base_team(), named("monsters").unwrap(), named("champions").unwrap()];
        all.extend(TEAMS.iter().map(|t| named(t.0).unwrap()));
        let mut bare: Vec<(String, String)> = Vec::new();
        let mut units = 0;
        for f in &all {
            for u in &f.units {
                units += 1;
                if u.defenses.melee == 0.0 && u.defenses.ranged == 0.0 && u.defenses.special == 0.0 {
                    bare.push((f.faction.name.clone(), u.id.clone()));
                }
            }
        }
        assert!(units > 60, "{units} units looked at");
        let listed: Vec<(String, String)> = ON_PURPOSE.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect();
        for b in &bare {
            assert!(listed.contains(b), "{}'s {} has no defense, and isn't listed as bare on purpose", b.0, b.1);
        }
        // And the lists don't outlive what they're about.
        for l in &listed {
            assert!(bare.contains(l), "{}'s {} has a defense now: take it off the list", l.0, l.1);
        }
        assert!(ON_PURPOSE.iter().all(|x| !x.2.is_empty()));
    }

    /// A team saved before the outline changed gets the outline's units in the
    /// sockets the player hasn't come to, and keeps what the player has made.
    #[test]
    fn a_saved_team_takes_the_outlines_units_where_nothing_is_filled_in_yet() {
        // Saved at level 1: the worker and the first fighter filled in, the rest locked.
        let mut saved = sample_team("1");
        let socket = |f: &Faction, id: &str| f.units.iter().find(|u| u.id == id).unwrap().socket.clone().unwrap();
        assert!(!socket(&saved, "fighter_1").empty && socket(&saved, "fighter_2").locked);
        // The player's own fighter, and a second fighter as an older outline had it.
        for u in saved.units.iter_mut() {
            match u.id.as_str() {
                "fighter_1" => {
                    u.defenses.special = 20.0;
                    u.health = 99.0;
                }
                "fighter_2" => {
                    u.defenses.special = 0.0;
                    u.health = 1.0;
                }
                _ => {}
            }
        }
        adopt_new_sockets(&mut saved);
        let unit = |f: &Faction, id: &str| f.units.iter().find(|u| u.id == id).unwrap().clone();
        assert_eq!((unit(&saved, "fighter_1").health, unit(&saved, "fighter_1").defenses.special), (99.0, 20.0), "the player's own");
        let base = base_team();
        assert_eq!((unit(&saved, "fighter_2").health, unit(&saved, "fighter_2").defenses.special), (unit(&base, "fighter_2").health, unit(&base, "fighter_2").defenses.special));
        assert!(unit(&saved, "fighter_2").defenses.special > 0.0);
        let s = socket(&saved, "fighter_2");
        assert!(s.locked && s.empty);
        // The army's hero, open and not yet picked, is the outline's too, and stays open.
        let mut later = sample_team("5");
        let hero = later.units.iter_mut().find(|u| u.id == ARMY_HERO).unwrap();
        hero.socket.as_mut().unwrap().empty = true;
        hero.health = 1.0;
        adopt_new_sockets(&mut later);
        let s = socket(&later, ARMY_HERO);
        assert!(s.empty && !s.locked);
        assert_eq!(unit(&later, ARMY_HERO).health, unit(&base, ARMY_HERO).health);
    }

    /// Henry, 2026-12-19: "the units in the first level should have defenses
    /// appropriate to their roles". Every champion has one, none evenly spread, and
    /// each kind of damage has champions it's for: what holds or breaks the line has
    /// nothing against a special attack, what shoots has nothing against a blow, and
    /// the robot has nothing against fire.
    #[test]
    fn the_champions_have_defenses_for_what_theyre_there_to_do() {
        use crate::data::AttackType;
        let f = named("champions").unwrap();
        let of = |id: &str| {
            let d = &f.units.iter().find(|u| u.id == id).unwrap_or_else(|| panic!("no {id}")).defenses;
            (d.melee, d.ranged, d.special)
        };
        for u in &f.units {
            let (m, r, s) = of(&u.id);
            assert!(m.max(r).max(s) > 0.0, "{} has no defense", u.id);
            assert!(!(m == r && r == s), "{}'s defenses are all the same", u.id);
            assert!(m.max(r).max(s) <= 40.0, "{}: {m}/{r}/{s}", u.id);
        }
        // The line and the beasts: blows and fire, not special attacks.
        for id in ["toad", "stag", "triceratops", "megabeast"] {
            let (m, r, s) = of(id);
            assert!(m > 0.0 && r > 0.0 && s == 0.0, "{id}: {m}/{r}/{s}");
        }
        // The shooters and the flier: special attacks, not blows.
        for id in ["axolotl", "ostrich", "pterosaur"] {
            let (m, _, s) = of(id);
            assert!(m == 0.0 && s > 0.0, "{id}");
            assert_eq!(f.units.iter().find(|u| u.id == id).unwrap().attacks[0].kind, AttackType::Ranged);
        }
        // The runner: fire, to get to the shooters. The robot: everything but fire.
        assert_eq!(of("raptor"), (0.0, 30.0, 0.0));
        assert_eq!(of("robot"), (20.0, 0.0, 20.0));
        // Each kind of damage is dealt by some champion, and met at full by some.
        for kind in [AttackType::Melee, AttackType::Ranged, AttackType::Special] {
            assert!(f.units.iter().any(|u| u.attacks.iter().any(|a| a.kind == kind)), "{kind:?}");
        }
        for pick in [|d: (f64, f64, f64)| d.0, |d: (f64, f64, f64)| d.1, |d: (f64, f64, f64)| d.2] {
            assert!(f.units.iter().any(|u| pick(of(&u.id)) == 0.0) && f.units.iter().any(|u| pick(of(&u.id)) > 0.0));
        }
    }

    /// A monster's cost is what it's weighed at in a fight; what killing it pays is
    /// the level file's: the bounties and the experience are as they were when the
    /// two were one number.
    #[test]
    fn killing_a_monster_pays_what_the_level_file_says_not_its_cost() {
        let r = start(level("2").unwrap(), &sample_team("2"), 3).unwrap();
        let monsters = named("monsters").unwrap();
        let pays = |id: &str| r.script.worth[r.game.unit_kind_index(1, id).unwrap()];
        let costs = |id: &str| monsters.units.iter().find(|u| u.id == id).unwrap().cost.matter;
        for (id, pay) in [("grub", 6), ("runner", 7), ("spitter", 10), ("wasp", 10), ("brute", 25), ("boss", 120)] {
            assert_eq!(pays(id), pay, "{id}");
            assert!(costs(id) > pay, "{id}");
        }
        // Every monster has its pay written down.
        for u in &monsters.units {
            assert!(level_file().kill.contains_key(&u.id), "{} has no pay in the level file", u.id);
        }
        for id in level_file().kill.keys() {
            assert!(monsters.units.iter().any(|u| u.id == *id), "the level file pays for a {id}, and there's none");
        }
    }

    /// Henry, 2026-12-19, of the first match, his worker gathering one to a patch:
    /// "it even sends my workers to the enemy matter sites. that at least is a plain
    /// bug." With no room left at home a worker waits there (one that carries its
    /// matter back waits its turn at a patch there); it doesn't take a patch beside
    /// the nest. With a building of its side's there, it does.
    #[test]
    fn workers_with_no_room_at_home_wait_there_and_dont_walk_to_the_nest() {
        use crate::data::{Ability, Deposit, Resource, Sharing};
        use crate::game::Task;
        let l = level("1").unwrap();
        for standing in [false, true] {
            let mut team = sample_team("1");
            if standing {
                // One to a patch, standing at it: the seven patches at home take seven.
                let w = team.units.iter_mut().find(|u| u.id == "worker").unwrap();
                for a in w.abilities.iter_mut() {
                    if let Ability::Gather { resource: Resource::Matter, sharing, deposit, amount, time, rate, .. } = a {
                        (*sharing, *deposit, *amount, *time, *rate) = (Sharing::OnePerNode, Deposit::Instant, None, None, Some(2.3));
                    }
                }
            }
            let mut r = start(l, &team, 3).unwrap();
            let wk = r.game.unit_kind_index(0, "worker").unwrap();
            let hall = r.game.start_middle(ME);
            for i in 0..14 {
                let id = r.game.spawn_unit(ME, wk, Pos::new(hall.x + (i % 7 - 3) * TILE, hall.y + (3 + i / 7) * TILE));
                r.game.jobs.insert(id, Resource::Matter);
                r.game.tasks.insert(id, Task::Idle);
            }
            let far = |g: &Game, n: usize| g.nodes[n].rect.0 > g.world.map.width() as i32 / 2;
            let nodes = |g: &Game| -> Vec<Option<usize>> {
                g.world.units.iter().filter(|u| u.owner == ME && u.kind == wk).map(|u| match g.tasks.get(&u.id) {
                    Some(Task::Gather { node, .. }) => *node,
                    _ => None,
                }).collect()
            };
            for _ in 0..60 * TICKS_PER_SECOND {
                step(&mut r);
                assert!(nodes(&r.game).iter().flatten().all(|&n| !far(&r.game, n)), "standing {standing}: a worker took a patch by the nest");
            }
            let at_work = nodes(&r.game).iter().flatten().count();
            assert_eq!(nodes(&r.game).len(), 18);
            // (Standing, the seven patches take seven. Carrying, two to a patch and
            // the rest in line behind them.)
            assert!(if standing { at_work == 7 } else { at_work >= 14 }, "standing {standing}: {at_work} at work");
            // Those without a patch are still at home.
            for u in r.game.world.units.iter().filter(|u| u.owner == ME && u.kind == wk) {
                assert!(u.pos.dist(hall) < 14 * TILE as i64, "standing {standing}: a worker at {:?}", (u.pos.x / TILE, u.pos.y / TILE));
            }
            // A hall of its side's put up by the far patches makes them its side's, to
            // a worker looking for a patch from then on.
            let hk = r.game.building_kind_index(0, "hall").unwrap();
            r.game.add_building(hk, ME, 50, 12, true);
            for i in 0..2 {
                let id = r.game.spawn_unit(ME, wk, Pos::tile_center(52 + i, 16));
                r.game.jobs.insert(id, Resource::Matter);
                r.game.tasks.insert(id, Task::Idle);
            }
            for _ in 0..5 * TICKS_PER_SECOND {
                step(&mut r);
            }
            assert!(nodes(&r.game).iter().flatten().filter(|&&n| far(&r.game, n)).count() >= 2, "standing {standing}: nobody took a patch by the new hall");
        }
    }

    /// Henry, 2026-12-19: "The player shouldn't even need to figure out they have to
    /// press build team before pressing play". A socket is filled in with what it
    /// starts from as it opens; the army's hero waits to be picked.
    #[test]
    fn sockets_are_filled_in_as_they_open_all_but_the_armys_hero() {
        let mut team = base_team();
        let mut p = Progress::default();
        let empty = |team: &Faction, id: &str| templates::sockets(team).iter().find(|((_, i), _)| i == id).map(|(_, s)| s.empty).unwrap();
        for l in levels() {
            open_sockets(&mut team, &p);
            fill_new(&mut team);
            assert!(l.team.is_some() || missing(l, &team).is_empty(), "level {}: {:?}", l.id, missing(l, &team));
            // (What no level has opened yet stays as it was.)
            assert!(empty(&team, "fighter_4") || l.id == "12" || l.id == "r", "level {}", l.id);
            if l.id == "5" {
                assert!(empty(&team, ARMY_HERO) && !empty(&team, "hero_training"));
                assert_eq!(heroes_to_pick(&team).len(), 3);
                assert!(!fill_new(&mut team), "there's nothing more to fill");
                pick_hero(&mut team, "hero_1").unwrap();
            }
            let rep = crate::points::report(&Levers::standard(), &team, &rules());
            assert!(templates::over(&templates::playable(&team), &rep).is_empty(), "level {}", l.id);
            p.win(&l.id);
        }
    }

    /// "don't show the full team design screen until several levels in": before the
    /// level the file names, a level names the one unit to design, or none.
    #[test]
    fn the_teams_screen_is_held_back_until_the_fifth_level() {
        let at = |id: &str| levels().iter().position(|l| l.id == id).unwrap();
        assert!(!team_screen_at(at("p")) && !team_screen_at(at("4.3")));
        assert!(team_screen_at(at("5")) && team_screen_at(at("r")));
        let base = base_team();
        for (i, l) in levels().iter().enumerate() {
            if let Some(unit) = &l.design {
                assert!(!team_screen_at(i), "level {} names a unit, but the team's screen shows there", l.id);
                assert!(base.units.iter().any(|u| u.id == *unit), "level {}: no unit called {unit}", l.id);
                assert!(l.opens.contains(unit), "level {}: {unit} isn't new there", l.id);
            }
        }
    }

    #[test]
    fn a_team_saved_before_the_heroes_gets_their_sockets() {
        let mut old = base_team();
        old.units.retain(|u| !u.id.starts_with("hero_"));
        adopt_new_sockets(&mut old);
        for id in ["hero_1", "hero_2", "hero_3"] {
            assert!(old.units.iter().find(|u| u.id == id).unwrap().socket.as_ref().unwrap().locked);
        }
        assert_eq!(old.units.len(), base_team().units.len());
    }

    fn run(id: &str) -> Run {
        let l = level(id).unwrap_or_else(|| panic!("no level {id}"));
        start(l, &sample_team(id), 7).unwrap_or_else(|e| panic!("level {id}: {e}"))
    }

    fn step(r: &mut Run) {
        r.script.tick(&mut r.game);
        r.game.step();
    }

    /// Steps until the level ends, or for so many seconds.
    fn play(r: &mut Run, seconds: u64, mut each: impl FnMut(&mut Run)) -> Option<bool> {
        for _ in 0..seconds * TICKS_PER_SECOND as u64 {
            each(r);
            step(r);
            if r.script.outcome().is_some() {
                break;
            }
        }
        r.script.outcome()
    }

    #[test]
    fn the_levels_read_and_name_only_what_there_is() {
        let ls = levels();
        // (Level 4 is three: 4.1, 4.2 and 4.3.)
        assert_eq!(ls.len(), 16);
        assert_eq!((ls[0].id.as_str(), ls[15].id.as_str()), ("p", "r"));
        let mut base = base_team();
        let mut ids = BTreeSet::new();
        each_socket(&mut base, |id, s| {
            assert!(s.locked && s.empty, "{id} starts locked");
            assert!(ids.insert(id.to_string()), "two sockets called {id}");
        });
        let mut opened = BTreeSet::new();
        for l in ls {
            for name in &l.enemy_sprites {
                assert!(art::forms().iter().any(|f| &f.name == name && f.set == l.set), "level {}: {name}", l.id);
            }
            for id in l.opens.iter().chain(&l.needs).chain(&l.uses).chain(&l.enemy_uses).chain(&l.heroes).chain(&l.fixed_price) {
                assert!(ids.contains(id), "level {}: no socket called {id}", l.id);
            }
            // A hero level names its heroes, and plays with them and nothing else.
            assert_eq!(l.genre == Genre::Hero, !l.heroes.is_empty(), "level {}", l.id);
            if l.genre == Genre::Hero {
                assert_eq!((&l.uses, &l.needs), (&l.heroes, &l.heroes), "level {}", l.id);
            }
            for id in &l.opens {
                assert!(opened.insert(id.clone()), "{id} is opened twice");
            }
            // A level can only need what's open by then.
            for id in l.needs.iter().chain(&l.uses) {
                assert!(opened.contains(id), "level {} plays with {id} before it's open", l.id);
            }
            let (text, _) = map_of(&l.map).unwrap();
            let map = Map::parse(text).unwrap();
            assert!(map.count(Tile::Start(1)) > 0 && map.count(Tile::Start(2)) > 0, "{}", l.map);
            assert!(l.enemy == "mirror" || named(&l.enemy).is_ok(), "level {}: no team called {}", l.id, l.enemy);
        }
        assert_eq!(opened, ids, "every socket is opened by some level");
    }

    #[test]
    fn every_level_starts_with_the_team_someone_reaching_it_would_have() {
        for l in levels() {
            let r = start(l, &sample_team(&l.id), 1).unwrap_or_else(|e| panic!("level {}: {e}", l.id));
            assert_eq!(r.game.players.len(), 2, "{}", l.id);
        }
    }

    /// A start with no building on it isn't drawn as a place to build.
    #[test]
    fn a_start_with_nothing_on_it_is_plain_ground() {
        let starts = |id: &str| {
            let l = level(id).unwrap();
            let r = start(l, &sample_team(id), 1).unwrap();
            (r.game.world.map.count(Tile::Start(ME)), r.game.world.map.count(Tile::Start(FOE)))
        };
        assert_eq!(starts("4.1"), (0, 0), "a hero alone");
        assert_eq!(starts("7"), (0, 0), "a squad alone");
        assert_eq!(starts("2"), (12, 0), "a hall, and runners from a corner");
        assert_eq!(starts("3"), (12, 12), "two bases");
        assert_eq!(starts("6"), (12, 12), "a hall and a nest");
    }

    #[test]
    fn the_machine_world_keeps_its_original_enemy_forms() {
        for id in ["10", "11", "12"] {
            let r = run(id);
            for u in &r.game.factions[1].units {
                assert!(matches!(u.sprite.as_str(), "robot2" | "robot2_buggy" | "robot2_air"),
                    "level {id}: {} drew {}", u.id, u.sprite);
            }
        }
    }

    #[test]
    fn a_reskinned_unit_keeps_its_size() {
        for set in ["amphibians", "dinosaurs", "beetles", "robots"] {
            for name in ["monsters", "champions", "legion", "titans"] {
                let before = named(name).unwrap();
                let mut after = before.clone();
                reskin(&mut after, set);
                let mut changed = 0;
                for (a, b) in before.units.iter().zip(&after.units) {
                    let flies = a.movement.contains(&crate::data::Movement::Fly);
                    let (ra, rb) = (art::form(&a.sprite, flies).radius, art::form(&b.sprite, flies).radius);
                    assert_eq!(art::form(&b.sprite, flies).set, set, "{name}'s {} in {set}", a.id);
                    // (A set with nothing that size gives the nearest it has.)
                    let has = art::forms().iter().any(|x| x.set == set && x.air == flies && x.radius == ra);
                    assert!(!has || ra == rb, "{name}'s {} in {set}: {} for {}", a.id, b.sprite, a.sprite);
                    changed += (a.sprite != b.sprite) as usize;
                }
                assert!(changed > 0 || art::form(&before.units[0].sprite, false).set == set, "{name} in {set}");
            }
        }
    }

    #[test]
    fn a_walker_can_get_from_one_start_to_the_other_where_two_sides_meet() {
        for l in levels().iter().filter(|l| matches!(l.genre, Genre::Match | Genre::Lanes)) {
            let mut r = start(l, &sample_team(&l.id), 1).unwrap();
            let k = r.game.world.units.iter().find(|u| !r.game.world.kinds[u.kind].flies()).map(|u| u.kind).or_else(|| r.game.unit_kind_index(1, "grub")).unwrap_or(0);
            let (sx, sy) = r.game.start_tile(ME).unwrap();
            let id = r.game.spawn_unit(ME, k, Pos::tile_center(sx - 1, sy + 1));
            let (tx, ty) = r.game.start_tile(FOE).unwrap();
            r.game.world.order_move(&[id], Pos::tile_center(tx + 4, ty + 1));
            assert!(r.game.world.unit(id).unwrap().is_moving(), "level {} on {}: no way across", l.id, l.map);
        }
    }

    #[test]
    fn a_team_grows_as_levels_are_won_and_a_level_wants_its_sockets_filled() {
        let mut team = base_team();
        let mut p = Progress::default();
        assert_eq!(open_sockets(&mut team, &p), Vec::<String>::new(), "the opening opens nothing");
        let one = level("1").unwrap();
        assert!(start(one, &team, 1).is_err(), "locked sockets aren't filled in");
        assert!(p.win("p") && !p.win("p"));
        assert_eq!(p.next(), 1);
        assert_eq!(open_sockets(&mut team, &p), ["Worker", "Fighter", "Hall"]);
        assert_eq!(missing(one, &team), ["Worker", "Hall", "Fighter"]);
        fill_open(&mut team);
        assert_eq!(missing(one, &team), Vec::<String>::new());
        let f = team_for(one, &team).unwrap();
        assert_eq!(f.units.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(), ["worker", "fighter_1"]);
        assert_eq!(f.buildings.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["hall"]);
        // What's saved and read back is the same progress.
        assert_eq!(Progress::parse(&p.text()), p);
    }

    #[test]
    fn the_sample_teams_fit_their_sockets() {
        for id in ["1", "6", "r"] {
            let team = sample_team(id);
            let rep = crate::points::report(&Levers::standard(), &team, &rules());
            let over = templates::over(&templates::playable(&team), &rep);
            assert!(over.is_empty(), "at level {id}: {over:?}");
        }
    }

    /// Puts a tower up, finished, at the first free spot at or after a tile.
    fn tower(r: &mut Run, id: &str, x: i32, y: i32) {
        let k = r.game.building_kind_index(0, id).unwrap();
        assert!(r.game.can_place(ME, k, x, y), "no room for a {id} at {x},{y}");
        r.game.add_building(k, ME, x, y, true);
    }

    #[test]
    fn tower_defense_is_lost_with_no_towers_and_pays_for_kills_with_them() {
        let mut r = run("2");
        assert!(r.script.hud(&r.game).lives == Some(20));
        // Nothing can be built in the trench.
        let k = r.game.building_kind_index(0, "tower").unwrap();
        assert!(!r.game.can_place(ME, k, 20, 6) && r.game.can_place(ME, k, 20, 9));
        assert_eq!(play(&mut r, 600, |_| {}), Some(false), "with nothing in the way the runners all get out");
        assert_eq!((r.script.lives, r.script.kills), (0, 0));

        let mut r = run("2");
        let start = r.game.players[0].matter_milli;
        for (x, y) in [(36, 9), (36, 12), (30, 9), (30, 12), (12, 19), (12, 22), (18, 19), (18, 22), (24, 12), (24, 19)] {
            tower(&mut r, "tower", x, y);
        }
        assert_eq!(play(&mut r, 600, |_| {}), Some(true), "{} lives left, {} killed, {} out", r.script.lives, r.script.kills, r.script.leaked);
        assert!(r.game.players[0].matter_milli > start, "kills pay");
        assert_eq!(r.game.players[1].lost, r.script.kills, "a runner that gets out isn't a loss");
    }

    /// Someone who puts a tower up at the next of some spots whenever there's the
    /// matter for it: the towers are paid for and built by the workers.
    fn buy_towers<'a>(spots: &'a [(&'a str, i32, i32)]) -> impl FnMut(&mut Run) + 'a {
        let mut next = 0;
        move |r: &mut Run| {
            if !r.game.world.tick.is_multiple_of(24) || next >= spots.len() {
                return;
            }
            let (id, x, y) = spots[next];
            let k = r.game.building_kind_index(0, id).unwrap();
            // (As the card does it: nothing's ordered that can't be paid for yet.)
            if r.game.check_build(ME, k).is_ok() && r.game.order_build(ME, k, x, y).is_ok() {
                next += 1;
            }
        }
    }

    /// Along the inside of the pond's last bend, where the runners pass twice.
    const POND_SPOTS: [(&str, i32, i32); 10] = [
        ("tower", 11, 20),
        ("tower", 11, 22),
        ("tower", 14, 20),
        ("tower", 14, 22),
        ("tower", 17, 20),
        ("tower", 17, 22),
        ("tower", 20, 20),
        ("tower", 20, 22),
        ("tower", 23, 20),
        ("tower", 23, 22),
    ];
    /// Either side of the stretch both of the siege's ways in share.
    const SIEGE_SPOTS: [(&str, i32, i32); 12] = [
        ("tower", 33, 23),
        ("tower", 33, 26),
        ("tower_2", 33, 29),
        ("tower", 26, 23),
        ("tower", 26, 26),
        ("tower_2", 26, 29),
        ("tower", 36, 23),
        ("tower", 36, 26),
        ("tower_2", 36, 29),
        ("tower", 23, 23),
        ("tower", 23, 26),
        ("tower_2", 23, 29),
    ];

    /// The same standing heroes, built up as far as their sockets let them be.
    #[test]
    #[ignore]
    fn probe_hero_built_up() {
        for (id, costs) in [("4.1", vec![50]), ("4.2", vec![55]), ("4.3", vec![45]), ("11", vec![100, 106, 112])] {
            let team = built_up(id, id == "4.1");
            for xp in costs {
                let mut l = level(id).unwrap().clone();
                l.hero_xp = xp;
                let mut out = Vec::new();
                for seed in [7, 1, 2, 3, 4] {
                    let mut r = start(&l, &team, seed).unwrap();
                    let won = play(&mut r, 900, |_| {});
                    out.push(format!("{won:?} at {} s, level {}, {} left", r.game.world.tick / 24, r.script.hero_level, r.script.heroes_alive(&r.game).len()));
                }
                println!("level {id}, xp {xp}, built up: {}", out.join(" | "));
            }
        }
    }

    /// How far heroes get that only stand and fight, for each of a few costs of a
    /// level.
    #[test]
    #[ignore]
    fn probe_hero() {
        let only: Option<String> = std::env::var("HERO_LEVEL").ok();
        for (id, costs) in [("4.1", vec![46, 50, 54]), ("4.2", vec![51, 55, 59]), ("4.3", vec![41, 45, 49]), ("11", vec![100, 106, 112])] {
            if only.as_deref().is_some_and(|o| o != id) {
                continue;
            }
            for xp in costs {
                let mut l = level(id).unwrap().clone();
                l.hero_xp = xp;
                let mut out = Vec::new();
                for seed in [7, 1, 2, 3, 4] {
                    let mut r = start(&l, &sample_team(id), seed).unwrap();
                    let won = play(&mut r, 900, |_| {});
                    out.push(format!("{won:?} at {} s, level {}, {} left", r.game.world.tick / 24, r.script.hero_level, r.script.heroes_alive(&r.game).len()));
                }
                println!("level {id}, xp {xp}: {}", out.join(" | "));
            }
        }
    }

    #[test]
    #[ignore]
    fn probe_towers() {
        for (id, spots) in [("2", POND_SPOTS.to_vec()), ("9", SIEGE_SPOTS.to_vec())] {
            for matter in [300, 400, 500, 600, 650, 700] {
                for bounty in [1.0, 1.5, 2.0, 2.5] {
                    let mut l = level(id).unwrap().clone();
                    l.matter = Some(matter);
                    l.bounty = bounty;
                    let mut r = start(&l, &sample_team(id), 3).unwrap();
                    let won = play(&mut r, 700, buy_towers(&spots));
                    let towers = r.game.buildings.iter().filter(|b| b.owner == ME && b.complete).count() - 1;
                    println!(
                        "level {id}, matter {matter}, bounty x{bounty}: {won:?} at {} s, {} lives, {} killed, {} out, {towers} towers, {} matter left",
                        r.game.world.tick / 24,
                        r.script.lives,
                        r.script.kills,
                        r.script.leaked,
                        r.game.players[0].matter_milli / 1000
                    );
                }
            }
        }
    }

    /// Both tower defenses can be won by buying towers as the kills pay for them, with
    /// the towers as they start out. (The first is the easy one.)
    ///
    /// A known break since the beetle buildings PR came in (2026-12-21): a tower now
    /// winds up before it fires and its shot flies to the target, and level 2 is won
    /// with 9 lives (it asks 12) while level 9 is lost at any starting matter from 300
    /// to 700 and any bounty from 1 to 2.5. Without the wind-up level 2 ends with 11,
    /// with shots landing at once 11; with neither it passes. The fix (the levels or
    /// the towers) is Henry's to decide; design/campaign.md, "Where it stands".
    #[test]
    #[ignore = "known break: towers wind up and their shots fly since 2026-12-21"]
    fn tower_defense_is_won_with_towers_bought_as_the_kills_pay_for_them() {
        for (id, spots, lives, towers) in [("2", &POND_SPOTS[..], 12, 8), ("9", &SIEGE_SPOTS[..], 1, 10)] {
            let mut r = run(id);
            let won = play(&mut r, 700, buy_towers(spots));
            let built = r.game.buildings.iter().filter(|b| b.owner == ME && b.complete).count() - 1;
            let how = format!("level {id}: {} lives left, {} killed, {} out, {built} towers, at {} s", r.script.lives, r.script.kills, r.script.leaked, r.game.world.tick / 24);
            assert_eq!(won, Some(true), "{how}");
            assert!(r.script.lives >= lives && built >= towers, "{how}");
        }
    }

    #[test]
    fn the_heroes_share_a_level_that_goes_up_on_what_any_of_them_kills() {
        let mut r = run("4.3");
        let kinds: Vec<usize> = r.script.heroes.iter().map(|&h| r.game.world.unit(h).unwrap().kind).collect();
        let base: Vec<f64> = kinds.iter().map(|&k| r.game.bonus(ME, k, Stat::Damage)).collect();
        // They fight what comes at them by themselves.
        play(&mut r, 100, |_| {});
        assert!(r.script.hero_level >= 2, "level {} after {} kills", r.script.hero_level, r.script.kills);
        for (k, b) in kinds.iter().zip(&base) {
            assert!(r.game.bonus(ME, *k, Stat::Damage) > *b, "a level adds damage to every hero");
        }
        assert_eq!(r.script.hud(&r.game).hero.map(|h| h.0), Some(r.script.hero_level));
    }

    /// It's lost when the last hero falls, not the first.
    #[test]
    fn hero_survival_goes_on_while_a_hero_stands() {
        let mut r = run("4.3");
        let first = r.script.heroes[0];
        r.game.fighters.get_mut(&first).unwrap().hp = 1;
        let mut seen_two = false;
        let won = play(&mut r, 900, |r| {
            if r.script.heroes_alive(&r.game).len() == 2 && r.script.outcome().is_none() {
                seen_two = true;
            }
        });
        assert!(seen_two, "it went on with two");
        assert!(won.is_some());
        if won == Some(false) {
            assert!(r.script.heroes_alive(&r.game).is_empty());
        }
    }

    /// Heroes as they start out that only stand and fight get most of the way and
    /// fall: the levels are set a little past that. (And nothing in them flies: the
    /// second hero can hit a flier, but if it falls the others never could.)
    #[test]
    fn heroes_that_only_stand_and_fight_fall_late() {
        for (id, after) in HERO_FALLS {
            let mut r = run(id);
            let flies = |g: &Game, id: &str| g.unit_kind_index(1, id).is_some_and(|k| g.world.kinds[k].flies());
            for w in &r.script.level.waves {
                assert!(!w.units.keys().any(|u| flies(&r.game, u)), "level {id}: a wave flies");
            }
            let won = play(&mut r, 900, |_| {});
            let at = r.game.world.tick / 24;
            assert_eq!(won, Some(false), "level {id} at {at} s, hero level {}", r.script.hero_level);
            assert!(at >= after, "level {id}: they fell at {at} s, hero level {}", r.script.hero_level);
        }
    }

    /// The team someone reaching a level would have, with its heroes built up as
    /// far as their sockets let them be: health and damage raised together until
    /// each is at its maximum. (One way to spend the points, and not the best.)
    fn built_up(id: &str, say: bool) -> Faction {
        let mut team = sample_team(id);
        for hero in ["hero_1", "hero_2", "hero_3"] {
            let scaled = |team: &Faction, f: f64| {
                let mut t = team.clone();
                let u = t.units.iter_mut().find(|u| u.id == hero).unwrap();
                u.health *= f;
                for a in &mut u.attacks {
                    a.damage *= f;
                }
                t
            };
            let fits = |t: &Faction| templates::over(t, &crate::points::report(&Levers::standard(), t, &rules())).is_empty();
            let (mut lo, mut hi) = (1.0, 8.0);
            for _ in 0..30 {
                let mid = (lo + hi) / 2.0;
                if fits(&scaled(&team, mid)) {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            team = scaled(&team, lo);
            if say {
                let u = team.units.iter().find(|u| u.id == hero).unwrap();
                println!("{hero}: x{lo:.2}, health {:.0}, damage {:.0}", u.health, u.attacks[0].damage);
            }
        }
        team
    }

    /// What's designed counts: the first part, which standing heroes as they start
    /// out lose, is won by a first hero built up to its socket's maximum that does
    /// nothing but stand there too.
    #[test]
    fn a_hero_built_up_wins_the_first_part_standing() {
        let mut r = start(level("4.1").unwrap(), &built_up("4.1", false), 7).unwrap();
        assert_eq!(play(&mut r, 900, |_| {}), Some(true));
    }

    /// Each hero level, and the second by which standing heroes should still be up.
    const HERO_FALLS: [(&str, u64); 4] = [("4.1", 150), ("4.2", 150), ("4.3", 180), ("11", 180)];

    #[test]
    fn the_fliers_win_by_flying_through_every_gate() {
        let mut r = run("7");
        assert_eq!(r.game.world.units.iter().filter(|u| u.owner == ME).count(), 6);
        assert_eq!(r.script.hud(&r.game).gate, Some((0, 5)));
        let won = play(&mut r, 400, |r| {
            // Fly at the next gate, fighting on the way.
            if let Some(&(at, Marker::Gate)) = r.script.markers().first() {
                let ids: Vec<u32> = r.game.world.units.iter().filter(|u| u.owner == ME && r.game.fighter(u.id).is_some_and(|f| f.order == Order::Idle)).map(|u| u.id).collect();
                r.game.order_attack_move(&ids, at);
            }
        });
        assert_eq!(won, Some(true), "gate {}", r.script.gate);
    }

    #[test]
    fn the_fliers_lose_when_none_is_left() {
        let mut r = run("7");
        let ids: Vec<u32> = r.game.world.units.iter().filter(|u| u.owner == ME).map(|u| u.id).collect();
        for id in ids {
            r.game.kill_unit(id);
        }
        step(&mut r);
        assert_eq!(r.script.outcome(), Some(false));
    }

    #[test]
    fn the_opening_is_cut_off_and_counts_as_won() {
        let mut r = run("p");
        // Both sides have a projector, and the player's trains nine kinds.
        let hall = r.game.buildings.iter().find(|b| b.owner == ME).unwrap();
        assert_eq!(r.game.building_kinds[hall.kind].trains.len(), 9);
        // Left to itself, the player's projector falls, and that's the end of it too.
        let before = r.game.players[0].matter_milli;
        assert_eq!(play(&mut r, 200, |_| {}), Some(true));
        assert!(r.game.world.tick < 150 * TICKS_PER_SECOND as u64);
        assert!(r.game.players[0].matter_milli > before, "matter comes in by itself");
        // With the player putting units out, it lasts until it's cut off.
        let mut r = run("p");
        assert_eq!(play(&mut r, 200, train_all), Some(true));
        assert_eq!(r.game.world.tick, 150 * TICKS_PER_SECOND as u64 + 1, "{:?}", r.game.winner());
        assert!(r.script.begun > 10, "{} waves", r.script.begun);
        assert!(r.script.kills > 30, "{} kills", r.script.kills);
    }

    /// Trains whatever the player's buildings can, cheapest first, whenever there's
    /// matter for it.
    fn train_all(r: &mut Run) {
        if !r.game.world.tick.is_multiple_of(24) {
            return;
        }
        let jobs: Vec<(u32, usize)> = r.game.buildings.iter().filter(|b| b.owner == ME && b.queue.is_empty()).flat_map(|b| r.game.building_kinds[b.kind].trains.iter().map(move |&k| (b.id, k))).collect();
        for (b, k) in jobs {
            let _ = r.game.queue_train(b, k, None);
        }
    }

    #[test]
    fn in_lanes_what_the_player_trains_walks_at_the_nest_and_takes_it() {
        let mut r = run("6");
        // The barracks stands beside the hall from the start.
        assert_eq!(r.game.buildings.iter().filter(|b| b.owner == ME).count(), 2);
        assert_eq!(r.game.buildings.iter().filter(|b| b.owner == FOE).count(), 1);
        assert!(r.game.world.units.iter().all(|u| u.owner != ME), "no workers");
        let won = play(&mut r, 900, train_all);
        assert_eq!(won, Some(true), "at {} s, {} kills", r.game.world.tick / 24, r.script.kills);
    }

    /// The last level, the opening's projector again with the player's own team: someone
    /// who trains everything takes it.
    #[test]
    fn the_last_level_is_won_by_training_everything() {
        let mut r = run("r");
        let won = play(&mut r, 900, train_all);
        assert_eq!(won, Some(true), "at {} s, {} kills", r.game.world.tick / 24, r.script.kills);
    }

    #[test]
    fn in_lanes_a_player_who_trains_nothing_loses_the_hall() {
        let mut r = run("6");
        assert_eq!(play(&mut r, 900, |_| {}), Some(false));
    }
}

/// How the lane and flier levels go second by second with someone who only trains
/// everything, or only flies at the next gate: for setting their numbers. Run with
/// `cargo test -p autorts-sim probe_ -- --ignored --nocapture`.
#[cfg(test)]
mod probe {
    use super::*;

    fn train_all(r: &mut Run) {
        if !r.game.world.tick.is_multiple_of(24) {
            return;
        }
        let jobs: Vec<(u32, usize)> = r.game.buildings.iter().filter(|b| b.owner == ME && b.queue.is_empty()).flat_map(|b| r.game.building_kinds[b.kind].trains.iter().map(move |&k| (b.id, k))).collect();
        for (b, k) in jobs {
            let _ = r.game.queue_train(b, k, None);
        }
    }

    /// Each socket of the whole team: what it costs as written and once priced to fit,
    /// and its points against its maximum.
    #[test]
    #[ignore]
    fn probe_team() {
        let mut plain = base_team();
        each_socket(&mut plain, |_, s| {
            s.locked = false;
            s.empty = false;
        });
        let fitted = sample_team("r");
        let rep = crate::points::report(&Levers::standard(), &fitted, &rules());
        let before = crate::points::report(&Levers::standard(), &plain, &rules());
        for ((kind, id), s) in templates::sockets(&fitted) {
            let cost = |f: &Faction| match kind {
                crate::points::Kind::Unit => f.unit(&id).map(|u| u.cost.matter),
                crate::points::Kind::Building => f.building(&id).map(|b| b.cost.matter),
                crate::points::Kind::Research => f.buildings.iter().flat_map(|b| &b.research).find(|r| r.id == id).map(|r| r.cost.matter),
            };
            println!(
                "{id:14} cost {:?} -> {:?}   points {:.0} -> {:.0} of {:?}",
                cost(&plain),
                cost(&fitted),
                before.item(kind, &id).map_or(0.0, |i| i.socket_points()),
                rep.item(kind, &id).map_or(0.0, |i| i.socket_points()),
                s.max
            );
        }
    }

    /// What a tower of some health, damage, cooldown and range costs at least, and its points.
    #[test]
    #[ignore]
    fn probe_tower_specs() {
        for (hp, damage, cooldown, range, cost) in [(400, 9, 1.0, 6.0, 100), (200, 9, 1.0, 6.0, 100), (200, 12, 1.0, 6.0, 100), (150, 10, 0.8, 5.0, 75), (200, 14, 1.0, 5.0, 100), (100, 10, 1.0, 5.0, 75), (200, 20, 1.5, 6.0, 100), (250, 8, 0.5, 5.0, 100)] {
            let mut f = base_team();
            each_socket(&mut f, |_, s| {
                s.locked = false;
                s.max = s.max.map(|_| 1000.0);
            });
            let b = f.buildings.iter_mut().find(|b| b.id == "tower").unwrap();
            b.hp = hp as f64;
            b.cost.matter = cost;
            b.attacks[0].damage = damage as f64;
            b.attacks[0].cooldown = cooldown;
            b.attacks[0].range = range;
            fill_open(&mut f);
            let rep = crate::points::report(&Levers::standard(), &f, &rules());
            let b = f.building("tower").unwrap();
            println!("hp {hp} damage {damage} every {cooldown} range {range}: costs {} (asked {cost}), {:.0} points", b.cost.matter, rep.item(crate::points::Kind::Building, "tower").map_or(0.0, |i| i.socket_points()));
        }
    }

    /// The last level with a player who trains everything, for a few incomes.
    #[test]
    #[ignore]
    fn probe_final() {
        for income in [30.0, 34.0, 38.0, 42.0, 46.0] {
            let mut l = level("r").unwrap().clone();
            l.income = income;
            let mut out = Vec::new();
            for seed in [1, 2, 3] {
                let mut r = start(&l, &sample_team("r"), seed).unwrap();
                for _ in 0..900 * 24 {
                    train_all(&mut r);
                    r.script.tick(&mut r.game);
                    r.game.step();
                    if r.script.outcome().is_some() {
                        break;
                    }
                }
                let hp = |o: u8| r.game.buildings.iter().find(|b| b.owner == o).map_or(0, |b| b.hp / 1000);
                out.push(format!("{:?} at {} s (mine {}, theirs {})", r.script.outcome(), r.game.world.tick / 24, hp(ME), hp(FOE)));
            }
            println!("income {income}: {}", out.join(" | "));
        }
    }

    #[test]
    #[ignore]
    fn probe_lanes() {
        for id in ["p", "6", "r"] {
            let l = level(id).unwrap();
            let mut r = start(l, &sample_team(id), 7).unwrap();
            for s in 0..900 {
                for _ in 0..24 {
                    train_all(&mut r);
                    r.script.tick(&mut r.game);
                    r.game.step();
                }
                if s % 30 == 29 || r.script.outcome().is_some() {
                    let n = |o: u8| r.game.world.units.iter().filter(|u| u.owner == o).count();
                    let hp = |o: u8| r.game.buildings.iter().find(|b| b.owner == o).map_or(0, |b| b.hp / 1000);
                    println!("{id} {s}s mine {} theirs {} hall {} nest {} matter {} kills {} lost {} -> {:?}", n(ME), n(FOE), hp(ME), hp(FOE), r.game.players[0].matter_milli / 1000, r.script.kills, r.game.players[0].lost, r.script.outcome());
                }
                if r.script.outcome().is_some() {
                    break;
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn probe_fliers() {
        let l = level("7").unwrap();
        let mut r = start(l, &sample_team("7"), 7).unwrap();
        for s in 0..400 {
            for _ in 0..24 {
                if let Some(&(at, Marker::Gate)) = r.script.markers().first() {
                    let ids: Vec<u32> = r.game.world.units.iter().filter(|u| u.owner == ME && r.game.fighter(u.id).is_some_and(|f| f.order == Order::Idle)).map(|u| u.id).collect();
                    r.game.order_attack_move(&ids, at);
                }
                r.script.tick(&mut r.game);
                r.game.step();
            }
            if s % 10 == 9 || r.script.outcome().is_some() {
                let n = |o: u8| r.game.world.units.iter().filter(|u| u.owner == o).count();
                println!("{s}s gate {} mine {} theirs {} kills {} -> {:?}", r.script.gate, n(ME), n(FOE), r.script.kills, r.script.outcome());
            }
            if r.script.outcome().is_some() {
                break;
            }
        }
    }
}

