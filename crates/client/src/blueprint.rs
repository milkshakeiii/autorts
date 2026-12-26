//! The army-building screen: a team's units and buildings as rectangles on a
//! canvas, wired together, with the selected one's fields in a side panel and
//! the points updating as it changes (Henry, 2026-12-06).
//!
//! **Three modes use it, and it's always in one of them** (`Editor::mode`, `mode::Mode`):
//!
//! - **Sockets**: a template is filled in. Its rectangles, wires and start counts stay as they
//!   are, and what's in each socket is worth at most its maximum. OPEN lists the templates,
//!   their examples, and the teams saved in this mode.
//! - **Free design**: rectangles are added, removed and wired as the player likes, and what
//!   counts is the team cost. OPEN lists a new team, copies of the test factions, and the teams
//!   saved in this mode.
//! - **Campaign**: the place to design before a level. The campaign's one team is a template
//!   with sockets, some of them locked still, so it works as in the socket mode; but there's no
//!   OPEN, and PLAY is the level.
//!
//! Which mode a team belongs to is in the team itself: it's a template's or it isn't
//! (`Editor::sockets`). The first two save in one folder.
//!
//! - Rectangles stay small: a name and points. Clicking one opens all its fields
//!   in the side panel.
//! - A number changes by pressing on it and dragging left or right; a click
//!   without dragging types an exact value.
//! - Dragging from a rectangle's dot (or with the right button from anywhere on
//!   it) to another makes a wire, and what it means comes from what's at each end.
//! - Costs never go below their minimums: dragging or typing one lower stops at
//!   the minimum, and a change that raises a minimum raises the cost with it
//!   (Henry, 2026-12-07). A building's build time comes from its HP, so it has
//!   a minimum HP instead. Too many special abilities for the depth can't snap,
//!   and is marked red.
//! - PLAY, in the socket mode and free design, starts a match with the team against a test
//!   faction; when it ends, the screen comes back. In the campaign it starts the level.
//! - A unit's own stats and looks are on its own screen, OPEN UNIT (`unit_screen`; Henry,
//!   2026-12-18); SHOW ALL STATS shows its stats here too.

use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;

use autorts_bot::matches::{Setup, Team};
use autorts_sim::check::{Kind as ProblemKind, check_faction};
use autorts_sim::data::{Faction, RULES_TOML, Rules};
use autorts_sim::test_factions::TestFaction;
use autorts_sim::edit::{self, Node, Wire, WireKind};
use autorts_sim::points::{Flag, Item, Kind, Levers, Report, report, snap_costs};
use autorts_sim::rng::Rng;
use autorts_sim::templates;
use toml::Value;

use crate::colors;
use crate::fields::{self, Act, Context, Field, ItemKind, Path, Row, Seg, Spec};
use crate::font::{ADVANCE, text, text_scaled, text_width};
use crate::mode::Mode;
use crate::palette::{self, Index, Palette};
use crate::play::{Key, BOT, Play};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::screens::clock_seed;
use crate::sprites::SpriteSet;
use crate::unit_art::{Colours, Shown, buildings, skins_of};

mod unit_screen;

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;
/// The bar along the top, and the one under it.
const TOP_H: i32 = 18;
/// The button for the test faction to play against.
const ENEMY_W: i32 = 96;
const TOOL_H: i32 = 16;
const CANVAS_Y: i32 = TOP_H + TOOL_H;
/// The line along the bottom of the canvas, for messages and what's under the pointer.
const STATUS_Y: i32 = H - 12;
pub const PANEL_X: i32 = 700;
const PANEL_W: i32 = W - PANEL_X;
/// A rectangle: its width, its title's height, and a research line's height.
pub const RECT_W: i32 = 120;
const HEAD_H: i32 = 16;
const LINE_H: i32 = 10;

/// A building's rectangle: its head, then a line per research, with a little
/// room under the last so the outline doesn't touch it.
fn building_h(research: usize) -> i32 {
    if research == 0 { HEAD_H } else { HEAD_H + LINE_H * research as i32 + 2 }
}
/// The panel's rows.
const ROW_H: i32 = 11;
/// Where a row's value starts, from the panel's left.
const VALUE_X: i32 = 150;
const VALUE_W: i32 = PANEL_W - VALUE_X - 8;
/// Where the team colors start, in the bar under the top.
const TEAM_X: i32 = PANEL_X - 8 * 14 - 4;
/// The preview of a unit or building at the top of the panel.
const PREVIEW: i32 = 52;

/// The sprite whose icon shows a unit: its own (`Unit::sprite`), on the ground or in the
/// air as it moves.
fn icon_form(sprite: &str, flies: bool) -> (&'static str, bool) {
    let f = autorts_sim::art::form(sprite, flies);
    (f.name.trim_end_matches("_air"), f.air)
}
/// Pixels of dragging per step of a number.
const PX_PER_STEP: i32 = 3;

type Rect = (i32, i32, i32, i32);

/// Ids with their names.
type Names = Vec<(String, String)>;

fn inside((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

/// What's selected.
#[derive(Debug, Clone, PartialEq)]
pub enum Sel {
    None,
    Node(Node),
    Wire(Wire),
}

#[derive(Debug, Clone, PartialEq)]
enum Drag {
    None,
    /// A rectangle being moved, held at this offset from its corner.
    Move { node: Node, grab: (i32, i32) },
    /// A wire being drawn from here.
    Wire { from: Node },
    /// The canvas being moved.
    Pan { start: (i32, i32), pan0: (i32, i32) },
    /// A number being dragged.
    Scrub { node: Node, path: Path, spec: Spec, x0: i32, v0: f64, moved: bool },
}

/// Why a change wasn't made.
#[derive(Debug, Clone, PartialEq)]
enum Refused {
    /// The data can't take it.
    Data(String),
    /// It would change a template's wires, start counts or sockets.
    Fixed,
    /// It would take an item over its socket's maximum.
    Over { name: String, max: f64 },
    /// It would make something that starts in play fight more than allowed.
    Fights { name: String, most: f64 },
    /// It would change a price that's held as it is (`Socket::fixed_price`), or
    /// make the item worth more than that price can be the minimum for.
    Price,
}

impl Refused {
    fn text(&self) -> String {
        match self {
            Refused::Data(s) => s.clone(),
            Refused::Fixed => "A TEMPLATE'S WIRES AND START COUNTS STAY AS THEY ARE".into(),
            Refused::Over { name, max } => format!("THAT WOULD TAKE {name} OVER ITS SOCKET'S MAXIMUM, {max:.0} POINTS"),
            Refused::Fights { name, most } => format!("{name} STARTS IN PLAY, SO IT CAN'T FIGHT MUCH: AT MOST {most:.0} COMBAT POINTS"),
            Refused::Price => "PRICE LOCKED".into(),
        }
    }
}

/// What a typed text goes to.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    FactionName,
    Field { node: Node, path: Path, number: Option<Spec> },
}

#[derive(Debug, Clone, PartialEq)]
struct TextEdit {
    target: Target,
    text: String,
}

/// A team to open.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Sockets: a base, every socket empty, to fill in (Henry, 2026-12-08: "I
    /// want the default to be an empty slate").
    Base(usize),
    /// Sockets: a real team in a base's shape, every socket filled, as an example.
    Example(usize),
    /// Free design: a main building and a worker.
    New,
    /// Free design: a copy of one of the test factions, to change.
    CopyOf(TestFaction),
    /// A team saved in either mode, which the file itself says.
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
enum Popup {
    None,
    Open(Vec<(String, Source)>),
    Ability(String),
}

/// A button along the top.
#[derive(Debug, Clone, PartialEq)]
pub enum Top {
    Open,
    Save,
    Name,
    Enemy,
    Play,
    Back,
    AddUnit,
    AddBuilding,
    /// One of the team colors.
    Team(usize),
}

pub struct Editor {
    pub faction: Faction,
    /// The file it's saved in, once it has been.
    pub file: Option<PathBuf>,
    /// Where factions are saved.
    pub dir: PathBuf,
    /// Where replays go, for matches played from here.
    pub replays: PathBuf,
    levers: Levers,
    rules: Rules,
    pub report: Report,
    pub problems: Vec<String>,
    wires: Vec<Wire>,
    pan: (i32, i32),
    pub sel: Sel,
    pointer: Option<(i32, i32)>,
    /// Where the pointer was last seen in the window, for a button let go
    /// outside it.
    last_pointer: (i32, i32),
    drag: Drag,
    edit: Option<TextEdit>,
    scroll: i32,
    popup: Popup,
    /// The test faction a team from the socket mode or free design plays against.
    pub enemy: TestFaction,
    message: Option<(String, u32)>,
    shift: bool,
    ctrl: bool,
    /// Set by PLAY: the match to start, and the player's number.
    pub start: Option<(Setup, u8)>,
    /// Set by BACK: back to the start screen.
    pub back: bool,
    ticks: u32,
    dirty: bool,
    /// The faction as it was when the click or key now under way began.
    gesture: Option<Faction>,
    /// For undo and redo: the faction before each change, and after each undo.
    history: Vec<Faction>,
    future: Vec<Faction>,
    /// Whether a unit's stats show here as well as on its own screen (Henry, 2026-12-18: "keep
    /// an option to splay out all those unit stats on the right in the army building screen,
    /// but hide it behind a "show all stats" checkbox").
    pub all_stats: bool,
    /// A unit's own screen, while it's open.
    unit: Option<Box<unit_screen::UnitScreen>>,
    /// The campaign, while this is its team: the place to design before a level. PLAY
    /// goes on to the level and MENU leaves; there's no other team to open, and the
    /// sockets no level has opened yet stay locked.
    pub campaign: Option<Box<crate::campaign_screen::Campaign>>,
    /// Set by PLAY in the campaign: on to the level.
    pub go: bool,
    /// The units whose own screens are all there is to see, while the campaign holds the
    /// team's screen back (Henry, 2026-12-19: "The player should design a unit in the
    /// single unit design screen, but not need to check the full team design screen at
    /// first"): a tab each along the top. Empty: the team's screen is there.
    pub only_units: Vec<String>,
}

/// The folder factions are saved in: `factions`, beside the replays folder.
pub fn factions_dir(replays: &FsPath) -> PathBuf {
    replays.parent().map_or_else(|| PathBuf::from("factions"), |p| p.join("factions"))
}

/// A file name from a faction's name: lower case, letters and digits.
fn file_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "faction".into() } else { s }
}

fn node_kind(n: &Node) -> Kind {
    match n {
        Node::Unit(_) => Kind::Unit,
        Node::Building(_) => Kind::Building,
        Node::Research(_) => Kind::Research,
    }
}

impl Editor {
    /// The screen in the socket mode or for free design, with the team last saved in that mode,
    /// or a new one.
    pub fn open_last(replays: &FsPath, mode: Mode) -> Editor {
        let dir = factions_dir(replays);
        // With nothing saved yet: the first template, empty, or the least team there can be.
        let first = Some(mode).filter(|m| *m == Mode::Sockets).and_then(|_| templates::base(0)).unwrap_or_else(edit::minimal_kit);
        let mut e = Editor::with(first, None, dir.clone(), replays.to_path_buf());
        // (Past any that can't be read. OPEN lists those too, and says why.)
        for (_, saved) in e.saved() {
            e.open(&saved);
            e.message = None;
            if e.file.is_some() {
                break;
            }
        }
        e
    }

    /// The campaign's team, as the place to design before the level it's at: the
    /// one unit's own screen while the team's is held back, or the team's. It's saved
    /// in the campaign's own file (a level being tried from the command line saves
    /// nothing).
    pub fn campaign(c: Box<crate::campaign_screen::Campaign>) -> Editor {
        use crate::campaign_screen::Design;
        let file = (!c.trial).then(|| crate::campaign_screen::team_file(&c.dir));
        let mut e = Editor::with(c.team.clone(), file, factions_dir(&c.dir), c.dir.clone());
        let (design, units) = (c.design(), c.design_units());
        // (Before a unit's screen is opened: its yard is told which mode it's part of.)
        e.campaign = Some(c);
        if let Some(Design::Unit(id)) = design {
            e.only_units = units;
            if !e.only_units.contains(&id) {
                e.only_units.push(id.clone());
            }
            e.open_unit(&id);
        }
        e
    }

    /// PLAY, in the campaign: on to the level, if what it needs is filled in.
    fn campaign_play(&mut self) {
        let Some(c) = self.campaign.as_deref() else { return };
        let missing = autorts_sim::campaign::missing(c.level(), &self.faction);
        if !missing.is_empty() {
            self.say(format!("EMPTY: {}", missing.join(", ").to_uppercase()));
            return;
        }
        if self.dirty {
            self.save();
        }
        self.go = true;
    }

    /// Whether a socket is one no level of the campaign has opened yet.
    fn locked(&self, n: &Node) -> bool {
        self.socket(n).is_some_and(|s| s.locked)
    }

    /// Whether a row is part of a price that's held as it is: matter, energy,
    /// supply and build time, where a campaign level hands the item over free
    /// until it's won.
    fn price_held(&self, n: &Node, path: &[Seg]) -> bool {
        self.socket(n).is_some_and(|s| s.fixed_price)
            && match path {
                [Seg::Key(a), Seg::Key(_)] => a == "cost" || a == "cost_per_level",
                [Seg::Key(a)] => matches!(a.as_str(), "supply" | "build_time" | "time"),
                _ => false,
            }
    }

    /// Whether an empty socket can be filled in now: what it needs is filled, and it
    /// isn't locked.
    fn fillable(&self, n: &Node) -> bool {
        self.is_empty(n) && !self.locked(n) && templates::needs(&self.faction, n).is_empty()
    }

    pub fn with(faction: Faction, file: Option<PathBuf>, dir: PathBuf, replays: PathBuf) -> Editor {
        let levers = Levers::standard();
        let rules = Rules::parse(RULES_TOML).expect("rules");
        let report = report(&levers, &faction, &rules);
        let mut e = Editor {
            faction,
            file,
            dir,
            replays,
            levers,
            rules,
            report,
            problems: Vec::new(),
            wires: Vec::new(),
            pan: (0, 0),
            sel: Sel::None,
            pointer: None,
            last_pointer: (0, 0),
            drag: Drag::None,
            edit: None,
            scroll: 0,
            popup: Popup::None,
            enemy: TestFaction::Zerg,
            message: None,
            shift: false,
            ctrl: false,
            start: None,
            back: false,
            ticks: 0,
            dirty: false,
            gesture: None,
            history: Vec::new(),
            future: Vec::new(),
            all_stats: false,
            unit: None,
            campaign: None,
            go: false,
            only_units: Vec::new(),
        };
        e.place_missing();
        // A file saved before melee range was fixed gets it (Henry, 2026-12-09).
        let melee = edit::fix_melee_ranges(&mut e.faction);
        // Costs under their minimums (Terran's and Zerg's, or a file saved
        // before costs snapped) rise as it opens.
        let raised = e.changed();
        e.dirty = raised > 0 || melee > 0;
        e.message = None;
        let mut said = Vec::new();
        if raised > 0 {
            said.push(if raised == 1 { "1 COST RAISED TO ITS MINIMUM".to_string() } else { format!("{raised} COSTS RAISED TO THEIR MINIMUMS") });
        }
        if melee > 0 {
            said.push(format!("MELEE RANGE SET TO {} ON {melee} ATTACK{}", autorts_sim::data::MELEE_RANGE, if melee == 1 { "" } else { "S" }));
        }
        if !said.is_empty() {
            e.say(said.join(". "));
        }
        e
    }

    fn place_missing(&mut self) {
        let heights: std::collections::BTreeMap<String, i32> = self.faction.buildings.iter().map(|b| (b.id.clone(), building_h(b.research.len()))).collect();
        edit::place_missing(&mut self.faction, RECT_W + 24, |n| match n {
            Node::Building(id) => heights.get(id).copied().unwrap_or(HEAD_H),
            _ => HEAD_H,
        });
    }

    /// Everything that follows a change: costs up to their minimums (Henry,
    /// 2026-12-07), the points, the problems, the wires. Returns the costs that
    /// rose.
    fn changed(&mut self) -> usize {
        edit::tidy_upgrades(&mut self.faction);
        let raised = snap_costs(&self.levers, &mut self.faction, &self.rules);
        if let Some(first) = raised.first() {
            let more = if raised.len() > 1 { format!(" (AND {} MORE)", raised.len() - 1) } else { String::new() };
            self.say(format!("UP TO ITS MINIMUM: {first}{more}"));
        }
        // Points are measured as if every socket were filled (an empty one's
        // contents are what comes back when it's filled), so filling or
        // emptying a socket never takes another past its maximum: a Worker's
        // energy gathering counts before its Node building is filled (Henry,
        // 2026-12-09: "how did my worker get over the maximum?"). Problems
        // are the team's: the filled sockets.
        let team = templates::playable(&self.faction);
        self.report = report(&self.levers, &self.faction, &self.rules);
        self.problems = check_faction(&team, &self.rules).into_iter().filter(|p| p.kind != ProblemKind::CostRule).map(|p| p.message).collect();
        // Nothing that fights much starts in play (Henry, 2026-12-09).
        for (kind, id, name, combat, most) in templates::fights_at_start(&self.report) {
            if !self.is_empty(&node_of(kind, &id)) {
                self.problems.push(format!("{name} starts in play with {combat:.0} combat points; at most {most:.0} may"));
            }
        }
        self.wires = edit::wires(&self.faction);
        self.dirty = true;
        // A selection that's gone is cleared.
        let gone = match &self.sel {
            Sel::Node(n) => !self.exists(n),
            Sel::Wire(w) => !self.wires.contains(w),
            Sel::None => false,
        };
        if gone {
            self.sel = Sel::None;
        }
        raised.len()
    }

    /// The mode this is part of: the campaign's place to design, the socket mode, or free
    /// design.
    pub fn mode(&self) -> Mode {
        if self.campaign.is_some() {
            Mode::Campaign
        } else if self.sockets() {
            Mode::Sockets
        } else {
            Mode::FreeDesign
        }
    }

    /// Whether this is a template's sockets being filled in (Henry, 2026-12-08):
    /// the rectangles, wires and start counts stay, and each item's points stay
    /// within its socket's maximum. So it is in the socket mode, and in the campaign.
    pub fn sockets(&self) -> bool {
        self.faction.faction.template.is_some()
    }

    fn socket(&self, n: &Node) -> Option<&autorts_sim::data::Socket> {
        templates::socket(&self.faction, n)
    }

    /// Whether a socket is empty (and so out of the team).
    fn is_empty(&self, n: &Node) -> bool {
        templates::is_empty(&self.faction, n)
    }

    /// Fills a socket, if what it needs is filled, or empties it, if nothing
    /// filled needs it; or says why not.
    fn set_filled(&mut self, n: &Node, fill: bool) {
        let names = |e: &Editor, ns: &[Node]| ns.iter().map(|m| e.name(m)).collect::<Vec<_>>().join(", ");
        if self.locked(n) {
            self.say("LOCKED");
            return;
        }
        if fill {
            let needs = templates::needs(&self.faction, n);
            if !needs.is_empty() {
                self.say(format!("FILL IN {} FIRST", names(self, &needs)));
                return;
            }
            templates::set_empty(&mut self.faction, n, false);
            self.changed();
            self.say(format!("{} FILLED IN: NOW MAKE IT WHAT YOU WANT, UP TO ITS MAXIMUM", self.name(n)));
        } else {
            let by = templates::needed_by(&self.faction, n);
            if !by.is_empty() {
                self.say(format!("{} NEEDS IT: EMPTY THAT FIRST", names(self, &by)));
                return;
            }
            templates::set_empty(&mut self.faction, n, true);
            self.changed();
            self.say(format!("{} EMPTIED: IT'S OUT OF THE TEAM", self.name(n)));
        }
    }

    /// The button that fills or empties the selected socket.
    fn fill_rect(&self) -> Rect {
        if self.sockets() && matches!(self.sel, Sel::Node(_)) { (W - 70, TOP_H + 4, 64, 12) } else { (0, 0, 0, 0) }
    }

    fn exists(&self, n: &Node) -> bool {
        match n {
            Node::Unit(id) => self.faction.unit(id).is_some(),
            Node::Building(id) => self.faction.building(id).is_some(),
            Node::Research(id) => self.research_building(id).is_some(),
        }
    }

    fn research_building(&self, rid: &str) -> Option<&autorts_sim::data::Building> {
        self.faction.buildings.iter().find(|b| b.research.iter().any(|r| r.id == rid))
    }

    /// Selects a unit, building or research by id.
    pub fn select(&mut self, id: &str) {
        let n = if self.faction.unit(id).is_some() {
            Node::Unit(id.into())
        } else if self.faction.building(id).is_some() {
            Node::Building(id.into())
        } else if self.research_building(id).is_some() {
            Node::Research(id.into())
        } else {
            return;
        };
        self.sel = Sel::Node(n);
        self.scroll = 0;
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.message = Some((s.into().to_uppercase(), 24 * 6));
    }

    // ---- Files ----

    /// The teams saved in this mode, newest first. (A file that can't be read is listed in both,
    /// by its name: opening it says what's wrong with it.)
    fn saved(&self) -> Vec<(String, Source)> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        files
            .into_iter()
            .filter_map(|(_, p)| {
                let team = std::fs::read_to_string(&p).ok().and_then(|t| Faction::parse(&t).ok());
                if team.as_ref().is_some_and(|f| f.faction.template.is_some() != self.sockets()) {
                    return None;
                }
                let name = team.map_or_else(|| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), |f| f.faction.name);
                Some((name.to_uppercase(), Source::File(p)))
            })
            .collect()
    }

    /// What OPEN lists: only this mode's teams.
    fn open_list(&self) -> Vec<(String, Source)> {
        let mut v: Vec<(String, Source)> = Vec::new();
        if self.sockets() {
            // The bases, the small ones first, saying how many sockets each has.
            v.extend((0..templates::BASES.len()).filter_map(|i| templates::base(i).map(|b| (format!("NEW: {} ({} EMPTY SOCKETS)", b.faction.name.to_uppercase(), templates::sockets(&b).len()), Source::Base(i)))));
            v.extend(templates::example_names().into_iter().enumerate().map(|(i, n)| (format!("EXAMPLE: {} (FILLED IN)", n.to_uppercase()), Source::Example(i))));
        } else {
            v.push(("NEW: A MAIN BUILDING AND A WORKER".to_string(), Source::New));
            v.extend(TestFaction::ALL.map(|f| (format!("COPY OF {} (TEST FACTION)", f.name().to_uppercase()), Source::CopyOf(f))));
        }
        v.extend(self.saved());
        v
    }

    pub fn open(&mut self, src: &Source) {
        if self.dirty {
            self.save();
        }
        let (faction, file) = match src {
            Source::New => (edit::minimal_kit(), None),
            Source::Base(i) | Source::Example(i) => match if matches!(src, Source::Base(_)) { templates::base(*i) } else { templates::example(*i) } {
                Some(f) => (f, None),
                None => {
                    self.say("THAT TEMPLATE IS BROKEN");
                    return;
                }
            },
            Source::CopyOf(test) => {
                let mut f = test.load();
                f.faction.name = format!("{} copy", f.faction.name);
                f.faction.modeled_on = None;
                (f, None)
            }
            Source::File(p) => match std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|t| Faction::parse(&t).map_err(|e| e.to_string())) {
                Ok(f) => (f, Some(p.clone())),
                Err(e) => {
                    self.say(format!("CAN'T OPEN {}: {e}", p.display()));
                    return;
                }
            },
        };
        let name = faction.faction.name.clone();
        // Saved before every unit had to walk or fly (Henry, 2026-12-18): brought into it,
        // and so not saved.
        let mut faction = faction;
        let moved = faction.keep_units_moving();
        // SHOW ALL STATS stays as it was.
        let all_stats = self.all_stats;
        *self = Editor::with(faction, file, self.dir.clone(), self.replays.clone());
        self.all_stats = all_stats;
        self.dirty |= moved;
        let raised = self.message.take().map(|(m, _)| format!(". {m}")).unwrap_or_default();
        self.say(format!("OPENED {name}{raised}"));
    }

    /// Saves to its file, choosing one from its name the first time.
    pub fn save(&mut self) -> bool {
        // (A campaign level being tried from the command line keeps nothing.)
        if self.campaign.as_ref().is_some_and(|c| c.trial) {
            self.dirty = false;
            return true;
        }
        if let Some(Err(e)) = self.file.as_ref().and_then(|f| f.parent()).map(std::fs::create_dir_all) {
            self.say(format!("CAN'T SAVE: {e}"));
            return false;
        }
        if let Err(e) = std::fs::create_dir_all(&self.dir) {
            self.say(format!("CAN'T SAVE: {e}"));
            return false;
        }
        let path = match &self.file {
            Some(p) => p.clone(),
            None => {
                let stem = file_stem(&self.faction.faction.name);
                let mut p = self.dir.join(format!("{stem}.toml"));
                let mut n = 2;
                while p.exists() {
                    p = self.dir.join(format!("{stem}_{n}.toml"));
                    n += 1;
                }
                p
            }
        };
        match std::fs::write(&path, self.faction.to_toml()) {
            Ok(()) => {
                self.say(format!("SAVED IN {}", crate::files::shown(&path)));
                self.file = Some(path);
                self.dirty = false;
                true
            }
            Err(e) => {
                self.say(format!("CAN'T SAVE: {e}"));
                false
            }
        }
    }

    /// Saves, and sets up a match with the faction against the bot.
    pub fn play(&mut self) {
        if self.campaign.is_some() {
            self.campaign_play();
            return;
        }
        // The team: the filled sockets.
        let team = templates::playable(&self.faction);
        let fatal = check_faction(&team, &self.rules).iter().any(|p| matches!(p.kind, ProblemKind::Duplicate | ProblemKind::BrokenWire));
        if fatal {
            self.say("FIX THE BROKEN WIRES FIRST (SEE THE PROBLEMS)");
            return;
        }
        if !team.units.iter().any(|u| u.start_count > 0) || !team.buildings.iter().any(|b| b.start_count > 0) {
            // Name the empty sockets that start in play.
            let start: Vec<String> = self
                .faction
                .buildings
                .iter()
                .filter(|b| b.start_count > 0)
                .map(|b| (Node::Building(b.id.clone()), b.name.clone()))
                .chain(self.faction.units.iter().filter(|u| u.start_count > 0).map(|u| (Node::Unit(u.id.clone()), u.name.clone())))
                .filter(|(n, _)| self.is_empty(n))
                .map(|(_, name)| name.to_uppercase())
                .collect();
            if start.is_empty() {
                self.say("A TEAM NEEDS A BUILDING AND A UNIT THAT START IN PLAY");
            } else {
                self.say(format!("FILL IN WHAT STARTS IN PLAY FIRST: {}", start.join(" AND ")));
            }
            return;
        }
        self.save();
        let seed = clock_seed();
        let me = 1 + Rng::new(seed).below(2) as u8;
        self.start = Some((Play::setup(Team::Own(team.to_toml()), me, Team::Test(self.enemy), BOT, seed), me));
    }

    // ---- The canvas ----

    fn rect_of(&self, n: &Node) -> Option<Rect> {
        let id = edit::node_id(n);
        let h = match n {
            Node::Building(b) => building_h(self.faction.building(b)?.research.len()),
            Node::Unit(_) => HEAD_H,
            Node::Research(rid) => {
                let b = self.research_building(rid)?;
                let i = b.research.iter().position(|r| r.id == *rid)? as i32;
                let (x, y, _, _) = self.rect_of(&Node::Building(b.id.clone()))?;
                return Some((x, y + HEAD_H + i * LINE_H, RECT_W, LINE_H));
            }
        };
        let &[x, y] = self.faction.faction.layout.get(id)?;
        Some((x - self.pan.0, y - self.pan.1 + CANVAS_Y, RECT_W, h))
    }

    /// Every rectangle, buildings first.
    fn nodes(&self) -> Vec<Node> {
        self.faction.buildings.iter().map(|b| Node::Building(b.id.clone())).chain(self.faction.units.iter().map(|u| Node::Unit(u.id.clone()))).collect()
    }

    /// What's under a point on the canvas: a research line before its building.
    fn node_at(&self, p: (i32, i32)) -> Option<Node> {
        for n in self.nodes().into_iter().rev() {
            let Some(r) = self.rect_of(&n) else { continue };
            if !inside(r, p) {
                continue;
            }
            if let Node::Building(b) = &n
                && let Some(b) = self.faction.building(b)
            {
                for res in &b.research {
                    let rn = Node::Research(res.id.clone());
                    if self.rect_of(&rn).is_some_and(|rr| inside(rr, p)) {
                        return Some(rn);
                    }
                }
            }
            return Some(n);
        }
        None
    }

    /// A wire's dot: the right end of a rectangle's title or of a research line.
    fn port(&self, n: &Node) -> Option<(i32, i32)> {
        let (x, y, w, h) = self.rect_of(n)?;
        let h = if matches!(n, Node::Research(_)) { h } else { HEAD_H };
        Some((x + w, y + h / 2))
    }

    fn port_at(&self, p: (i32, i32)) -> Option<Node> {
        let mut all = self.nodes();
        for b in &self.faction.buildings {
            all.extend(b.research.iter().map(|r| Node::Research(r.id.clone())));
        }
        all.into_iter().find(|n| self.port(n).is_some_and(|(x, y)| (p.0 - x).abs() <= 4 && (p.1 - y).abs() <= 4))
    }

    /// A wire's line, as points: out of its start, across, and into its end. A
    /// wire going back to the left goes round underneath both rectangles.
    fn wire_points(&self, w: &Wire) -> Option<Vec<(i32, i32)>> {
        let (x1, y1) = self.port(&w.from)?;
        let (tx, ty, _, th) = self.rect_of(&w.to)?;
        let ty = ty + if matches!(w.to, Node::Research(_)) { th } else { HEAD_H } / 2;
        if tx - 7 >= x1 + 6 {
            return Some(vec![(x1, y1), (x1 + 6, y1), (tx - 7, ty), (tx - 1, ty)]);
        }
        let body = |n: &Node| match n {
            Node::Research(rid) => self.research_building(rid).map(|b| Node::Building(b.id.clone())).unwrap_or(n.clone()),
            _ => n.clone(),
        };
        let bottom = |n: &Node| self.rect_of(&body(n)).map_or(0, |(_, y, _, h)| y + h);
        let under = bottom(&w.from).max(bottom(&w.to)) + 4;
        Some(vec![(x1, y1), (x1 + 6, y1), (x1 + 6, under), (tx - 7, under), (tx - 7, ty), (tx - 1, ty)])
    }

    /// Whether a wire is drawn: a worker's wires to everything it builds only
    /// when one of its ends is selected or under the pointer.
    fn shown(&self, w: &Wire) -> bool {
        if w.kind != WireKind::Builds {
            return true;
        }
        let hot = |n: &Node| self.sel == Sel::Node(n.clone()) || self.pointer.filter(|p| p.0 < PANEL_X && p.1 >= CANVAS_Y).and_then(|p| self.node_at(p)).as_ref() == Some(n);
        hot(&w.from) || hot(&w.to) || self.sel == Sel::Wire(w.clone())
    }

    fn wire_at(&self, p: (i32, i32)) -> Option<Wire> {
        let near = |a: (i32, i32), b: (i32, i32)| {
            let (ax, ay, bx, by, px, py) = (a.0 as f64, a.1 as f64, b.0 as f64, b.1 as f64, p.0 as f64, p.1 as f64);
            let (dx, dy) = (bx - ax, by - ay);
            let len2 = dx * dx + dy * dy;
            let t = if len2 == 0.0 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) };
            let (cx, cy) = (ax + t * dx, ay + t * dy);
            ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() <= 3.0
        };
        self.wires.iter().filter(|w| self.shown(w)).find(|w| self.wire_points(w).is_some_and(|pts| pts.windows(2).any(|s| near(s[0], s[1])))).cloned()
    }

    /// The sockets past their maximum: (name, points, maximum).
    #[cfg(test)]
    fn sockets_over(&self) -> Vec<(String, f64, f64)> {
        templates::over(&self.faction, &self.report).into_iter().map(|(_, _, n, p, m)| (n, p, m)).collect()
    }

        /// Its points, unless it's an empty socket.
    fn item(&self, n: &Node) -> Option<&Item> {
        if self.is_empty(n) {
            return None;
        }
        self.report.item(node_kind(n), edit::node_id(n))
    }

    fn name(&self, n: &Node) -> String {
        match n {
            Node::Unit(id) => self.faction.unit(id).map_or(id.clone(), |u| u.name.clone()),
            Node::Building(id) => self.faction.building(id).map_or(id.clone(), |b| b.name.clone()),
            Node::Research(id) => self.research_building(id).and_then(|b| b.research.iter().find(|r| r.id == *id)).map_or(id.clone(), |r| r.name.clone()),
        }
        .to_uppercase()
    }

    fn wire_text(&self, w: &Wire) -> String {
        format!("{} {} {}", self.name(&w.from), w.kind.label(), self.name(&w.to))
    }

    // ---- The side panel's item ----

    fn value_of(&self, n: &Node) -> Option<(Value, ItemKind)> {
        let v = match n {
            Node::Unit(id) => (Value::try_from(self.faction.unit(id)?).ok()?, ItemKind::Unit),
            Node::Building(id) => (Value::try_from(self.faction.building(id)?).ok()?, ItemKind::Building),
            Node::Research(id) => (Value::try_from(self.research_building(id)?.research.iter().find(|r| r.id == *id)?).ok()?, ItemKind::Research),
        };
        Some((fields::with_defaults(v.0, v.1), v.1))
    }

    /// Changes the item through its value. A change the data can't take is
    /// refused, and said why.
    fn change(&mut self, n: &Node, f: impl FnOnce(&mut Value)) {
        if let Err(e) = self.try_change(n, f) {
            self.say(e.text());
        }
    }

    /// Sets a number. In a template, one that would take an item over its
    /// socket's maximum stops at the last step that doesn't.
    fn set_number(&mut self, n: &Node, path: &Path, spec: Spec, x: f64) {
        match self.try_change(n, |v| fields::set_number(v, path, spec, x)) {
            Ok(()) => {}
            Err(limit @ (Refused::Over { .. } | Refused::Fights { .. } | Refused::Price)) => {
                let now = self.value_of(n).and_then(|(v, _)| fields::get(&v, path).and_then(|x| x.as_float().or(x.as_integer().map(|i| i as f64))));
                let Some(now) = now else { return };
                let step = spec.step.max(1e-6);
                let steps = ((x - now) / step).round() as i64;
                // The furthest step towards it that's allowed.
                let (mut good, mut bad) = (0i64, steps);
                while (bad - good).abs() > 1 {
                    let mid = good + (bad - good) / 2;
                    let ok = self.would_take(n, |v| fields::set_number(v, path, spec, now + mid as f64 * step));
                    if ok { good = mid } else { bad = mid }
                }
                if good != 0 {
                    let _ = self.try_change(n, |v| fields::set_number(v, path, spec, now + good as f64 * step));
                }
                // What stops the next step (a drag far past may break both).
                let limit = if bad == steps { limit } else { self.trial(n, |v| fields::set_number(v, path, spec, now + bad as f64 * step)).err().unwrap_or(limit) };
                self.say(match limit {
                    Refused::Over { name, max } => format!("{name} IS AT ITS SOCKET'S MAXIMUM, {max:.0} POINTS"),
                    other => other.text(),
                });
            }
            Err(e) => self.say(e.text()),
        }
    }

    /// Whether a change would be taken, leaving everything as it is.
    fn would_take(&mut self, n: &Node, f: impl FnOnce(&mut Value)) -> bool {
        self.trial(n, f).is_ok()
    }

    /// A change tried and undone: whether it would be taken, or why not.
    fn trial(&mut self, n: &Node, f: impl FnOnce(&mut Value)) -> Result<(), Refused> {
        let (faction, report, problems, wires, dirty, message) = (self.faction.clone(), self.report.clone(), self.problems.clone(), self.wires.clone(), self.dirty, self.message.clone());
        let r = self.try_change(n, f);
        (self.faction, self.report, self.problems, self.wires, self.dirty, self.message) = (faction, report, problems, wires, dirty, message);
        r
    }

    /// A change, or why not. In a template it mustn't change a wire, a start
    /// count or a socket, nor a price that's held (by hand, or by making the
    /// item worth more than its price can be the minimum for), nor take
    /// anything over its socket's maximum, nor make what starts in play fight
    /// more than allowed; if it would, everything's left as it was. (Something
    /// already past a limit can be changed, as long as it gets no further past.)
    fn try_change(&mut self, n: &Node, f: impl FnOnce(&mut Value)) -> Result<(), Refused> {
        let before = self.sockets().then(|| {
            (self.faction.clone(), templates::fixed(&self.faction), templates::fixed_prices(&self.faction), templates::over(&self.faction, &self.report), templates::fights_at_start(&self.report))
        });
        self.apply(n, f).map_err(Refused::Data)?;
        let Some((faction, fixed, prices, over, fights)) = before else { return Ok(()) };
        type Past = (Kind, String, String, f64, f64);
        let worse = |was: &[Past], now: &Past| !was.iter().any(|w| w.0 == now.0 && w.1 == now.1 && now.3 <= w.3 + 0.01);
        let refused = if templates::fixed(&self.faction) != fixed {
            Some(Refused::Fixed)
        } else if templates::fixed_prices(&self.faction) != prices {
            Some(Refused::Price)
        } else if let Some((_, _, name, _, max)) = templates::over(&self.faction, &self.report).into_iter().find(|x| worse(&over, x)) {
            Some(Refused::Over { name: name.to_uppercase(), max })
        } else {
            templates::fights_at_start(&self.report).into_iter().find(|x| worse(&fights, x)).map(|(_, _, name, _, most)| Refused::Fights { name: name.to_uppercase(), most })
        };
        match refused {
            Some(r) => {
                self.faction = faction;
                let message = self.message.clone();
                self.changed();
                self.message = message;
                Err(r)
            }
            None => Ok(()),
        }
    }

    fn apply(&mut self, n: &Node, f: impl FnOnce(&mut Value)) -> Result<(), String> {
        let Some((mut v, kind)) = self.value_of(n) else { return Ok(()) };
        let before = v.clone();
        f(&mut v);
        // What depends on what changed follows it, so the item stays valid.
        let still = matches!(n, Node::Unit(id) if self.faction.may_stand_still(id));
        fields::normalize(&before, &mut v, kind, still);
        let v = fields::without_sentinels(v);
        let ok = match n {
            Node::Unit(id) => v.try_into().map(|u| {
                if let Some(slot) = self.faction.units.iter_mut().find(|x| x.id == *id) {
                    *slot = u;
                }
            }),
            Node::Building(id) => v.try_into().map(|b| {
                if let Some(slot) = self.faction.buildings.iter_mut().find(|x| x.id == *id) {
                    *slot = b;
                }
            }),
            Node::Research(id) => v.try_into().map(|r| {
                if let Some(slot) = self.faction.buildings.iter_mut().flat_map(|b| b.research.iter_mut()).find(|x| x.id == *id) {
                    *slot = r;
                }
            }),
        };
        match ok {
            Ok(()) => {
                self.changed();
                Ok(())
            }
            Err(e) => Err(format!("THAT CAN'T BE: {e}")),
        }
    }

    /// Gives a unit a new ability of a kind, through the same checks as any
    /// change (a spell gets the mana it needs).
    pub fn add_ability(&mut self, unit: &str, kind: &str) {
        let Some(a) = edit::default_ability(kind).and_then(|a| Value::try_from(a).ok()) else { return };
        self.change(&Node::Unit(unit.to_string()), |v| fields::push(v, &[fields::key("ability")], a));
    }

    fn context_lists(&self) -> (Names, Names, Names) {
        let research = self.faction.buildings.iter().flat_map(|b| b.research.iter().map(|r| (r.id.clone(), r.name.clone()))).collect();
        let buildings = self.faction.buildings.iter().map(|b| (b.id.clone(), b.name.clone())).collect();
        let units = self.faction.units.iter().map(|u| (u.id.clone(), u.name.clone())).collect();
        (research, buildings, units)
    }

    fn rows(&self) -> Vec<Row> {
        let Sel::Node(n) = &self.sel else { return Vec::new() };
        let Some((v, kind)) = self.value_of(n) else { return Vec::new() };
        let (r, b, u) = self.context_lists();
        let mut out = self.link_rows(n);
        // An empty socket has only its wires to show.
        if self.is_empty(n) {
            return out;
        }
        let upgraded_from = match n {
            Node::Building(id) => edit::upgraded_from(&self.faction, id).map(|p| {
                let line = edit::upgrade_line(&self.faction, id);
                let trains = line.iter().skip(1).any(|a| self.faction.building(a).is_some_and(|b| !b.trains.is_empty()));
                (self.faction.building(p).map_or(p.to_string(), |b| b.name.clone()), trains)
            }),
            _ => None,
        };
        let mut rows = fields::rows(&v, kind, &Context { research_ids: &r, building_ids: &b, unit_ids: &u, upgraded_from, sockets: self.sockets() });
        // Each ability's own points, on its title (the titles come in the
        // abilities' order).
        if let Node::Unit(id) = n
            && let Some(unit) = self.faction.unit(id)
        {
            let combat = self.item(n).map_or(0.0, |i| i.combat);
            let mut next = 0;
            for row in &mut rows {
                let Some(a) = unit.abilities.get(next) else { break };
                let title = v.get("ability").and_then(|x| x.get(next)).and_then(|x| x.get("kind")).and_then(Value::as_str).unwrap_or("").replace('_', " ").to_uppercase();
                if matches!(row.field, Field::Header { .. }) && row.indent == 0 && row.label == title {
                    let (r, b) = autorts_sim::points::ability_part(&self.levers, unit, a, combat);
                    row.label = if a.research().is_some() { format!("{}: {:.0} (IN ITS RESEARCH)", row.label, r + b) } else { format!("{}: {:.0}", row.label, r + b) };
                    next += 1;
                }
            }
        }
        // A unit's own stats are on its screen (Henry, 2026-12-18): here only its name, with
        // SHOW ALL STATS everything. Its screen shows its wires on the left, and its sprite.
        if matches!(n, Node::Unit(_)) {
            if self.unit.is_some() {
                out.clear();
                rows.retain(|r| r.label != "SPRITE" && !r.label.starts_with("RADIUS:"));
            } else if !self.all_stats {
                rows.retain(|r| r.label == "NAME" || r.label.starts_with("IN PLAY AT START"));
            }
        }
        out.extend(rows);
        out
    }

    /// What it's wired to, said from its side (Henry, 2026-12-07: a building's
    /// details should say it trains workers), and a building's research lines.
    fn link_rows(&self, n: &Node) -> Vec<Row> {
        let mut out = Vec::new();
        let mine: Vec<&Wire> = self.wires.iter().filter(|w| w.from == *n || w.to == *n).collect();
        let research: Vec<Node> = match n {
            Node::Building(b) => self.faction.building(b).map(|b| b.research.iter().map(|r| Node::Research(r.id.clone())).collect()).unwrap_or_default(),
            _ => Vec::new(),
        };
        if mine.is_empty() && research.is_empty() {
            return out;
        }
        out.push(Row { indent: 0, label: "WIRED TO".into(), field: Field::Header { remove: None } });
        for w in mine {
            let (other, rel) = if w.from == *n { (&w.to, outward(w.kind)) } else { (&w.from, inward(w.kind)) };
            // (A template's wires can't be cut.)
            let wire = (!self.sockets()).then(|| w.clone());
            out.push(Row { indent: 0, label: rel.into(), field: Field::Link { node: other.clone(), wire } });
        }
        for r in research {
            out.push(Row { indent: 0, label: "RESEARCH HERE".into(), field: Field::Link { node: r, wire: None } });
        }
        // What an upgrade keeps from the buildings it's upgraded from.
        if let Node::Building(id) = n {
            for a in edit::upgrade_line(&self.faction, id).into_iter().skip(1) {
                let Some(b) = self.faction.building(a) else { continue };
                for u in &b.trains {
                    out.push(Row { indent: 0, label: format!("TRAINS (AS {})", b.name.to_uppercase()), field: Field::Link { node: Node::Unit(u.clone()), wire: None } });
                }
                for r in &b.research {
                    out.push(Row { indent: 0, label: format!("RESEARCH (AS {})", b.name.to_uppercase()), field: Field::Link { node: Node::Research(r.id.clone()), wire: None } });
                }
            }
        }
        // A bar before its own fields.
        out.push(Row { indent: 0, label: String::new(), field: Field::Header { remove: None } });
        out
    }

    /// The panel's fixed top, above the rows.
    fn panel_head_h(&self) -> i32 {
        match &self.sel {
            Sel::Node(n) if self.unit.is_some() => unit_screen::HEAD_H + 10 * self.item_lines(n).len() as i32,
            Sel::Node(n) => 12 + Self::top_block_h(n) + 10 * self.head_lines(n).len() as i32 + 6,
            _ => 0,
        }
    }

    /// A unit or building has a preview at the top of the panel (with its skin
    /// beside it, for a unit); a research line, just its points.
    fn top_block_h(n: &Node) -> i32 {
        if matches!(n, Node::Research(_)) { 18 } else { PREVIEW + 6 }
    }

    /// The lines under the points: an empty socket's needs, then the item's. No sentences
    /// (Henry, 2026-12-18: "most game developers just use icons and numbers, or at most a couple
    /// words"; "Cut them there too, yes"): the template's about line and where the points come
    /// from are gone.
    fn head_lines(&self, n: &Node) -> Vec<(String, Index)> {
        let mut out = Vec::new();
        if let Some(s) = self.socket(n)
            && s.empty
        {
            let needs = templates::needs(&self.faction, n);
            if !needs.is_empty() {
                let line = format!("NEEDS {}", needs.iter().map(|m| self.name(m)).collect::<Vec<_>>().join(", "));
                out.extend(wrap(&line, (PANEL_W - 12) / ADVANCE).into_iter().map(|l| (l, palette::BAR_BUILD)));
            }
        }
        out.extend(self.item_lines(n));
        out
    }

    /// Whether the panel shows a unit that's filled in: one with a screen of its own.
    fn unit_shown(&self) -> Option<&str> {
        match &self.sel {
            Sel::Node(n @ Node::Unit(id)) if !self.is_empty(n) => Some(id),
            _ => None,
        }
    }

    /// OPEN UNIT, beside a unit's preview, where its colors were (they're on its screen now).
    fn open_rect(&self) -> Rect {
        if self.unit_shown().is_none() { (0, 0, 0, 0) } else { (PANEL_X + 6 + PREVIEW + 8, TOP_H + 6 + 12 + 32, 70, 14) }
    }

    /// SHOW ALL STATS: its box and its label.
    fn stats_rect(&self) -> Rect {
        if self.unit_shown().is_none() { (0, 0, 0, 0) } else { (PANEL_X + 6 + PREVIEW + 8 + 78, TOP_H + 6 + 12 + 34, 12 + 4 + text_width("SHOW ALL STATS"), 10) }
    }

    /// A unit's color: main color 1 (`part` 0) or 2 (1), a skin by its place in
    /// `colors::SKINS`; the chosen one again goes back to as drawn.
    fn set_skin(&mut self, id: &str, part: usize, i: usize) {
        let name = colors::SKINS[i].0;
        let Some(u) = self.faction.units.iter_mut().find(|u| u.id == id) else { return };
        let slot = if part == 0 { &mut u.skin } else { &mut u.skin2 };
        *slot = if slot.as_deref() == Some(name) { None } else { Some(name.to_string()) };
        let now = slot.as_deref().map_or("AS DRAWN".to_string(), |s| s.to_uppercase());
        self.dirty = true;
        self.say(format!("COLOR {}: {now}", part + 1));
    }

    /// The palette: the debug colors, and the sprites' own, the preview's in the team color and
    /// the selected unit's skins (a color not chosen, as drawn).
    pub fn palette(&self) -> Palette {
        // The unit screen's: its yard's.
        if let Some(p) = self.unit_palette() {
            return p;
        }
        self.colours().screen(colors::team_of(self.faction.faction.team_color.as_deref()))
    }

    /// The colours for the unit or building selected, and the sprites to choose from.
    fn colours(&self) -> Arc<Colours> {
        let mut shown = Shown::default();
        match &self.sel {
            Sel::Node(Node::Unit(id)) => {
                if let Some(u) = self.faction.unit(id) {
                    shown.form(&u.sprite, skins_of(u.skin.as_deref(), u.skin2.as_deref()));
                }
            }
            Sel::Node(Node::Building(id)) => {
                if let Some(b) = self.faction.building(id) {
                    buildings::show(&mut shown, b);
                }
            }
            _ => {}
        }
        self.show_picker(&mut shown);
        Colours::of(&shown)
    }

    /// The lines under an item's points: what breaks a rule.
    fn item_lines(&self, n: &Node) -> Vec<(String, Index)> {
        if self.is_empty(n) {
            return Vec::new();
        }
        // A form or a summoned unit.
        let Some(it) = self.item(n) else {
            return vec![("NO POINTS".into(), palette::TEXT_DIM)];
        };
        let chars = (PANEL_W - 12) / ADVANCE;
        let mut out = Vec::new();
        for f in it.flags.iter().filter(|f| f.breaks_rule()) {
            out.extend(wrap(&flag_text(f), chars).into_iter().map(|l| (l, palette::HP_LOW)));
        }
        out
    }

    fn rows_top(&self) -> i32 {
        TOP_H + 4 + self.panel_head_h()
    }

    /// Each row and where it is.
    fn row_rects(&self) -> Vec<(Row, Rect)> {
        let top = self.rows_top() - self.scroll;
        self.rows().into_iter().enumerate().map(|(i, r)| (r, (PANEL_X, top + i as i32 * ROW_H, PANEL_W, ROW_H))).collect()
    }

    /// Where a row's value sits.
    fn value_rect(r: &Row, (x, y, _, h): Rect) -> Rect {
        match &r.field {
            Field::Button(a) => (x + 6 + r.indent * 8, y + 1, text_width(&fields::act_label(a)) + 8, h - 1),
            Field::Header { remove: Some(_) } => (x + PANEL_W - 20, y + 1, 12, h - 2),
            Field::Link { wire: Some(_), .. } => (x + VALUE_X, y + 1, VALUE_W - 16, h - 2),
            _ => (x + VALUE_X, y + 1, VALUE_W, h - 2),
        }
    }

    /// The X that cuts a wire from the panel.
    fn cut_rect((x, y, _, h): Rect) -> Rect {
        (x + PANEL_W - 20, y + 1, 12, h - 2)
    }

    /// The DELETE button (none for a template's rectangles and wires).
    fn delete_rect(&self) -> Rect {
        if self.sockets() { (0, 0, 0, 0) } else { (W - 58, TOP_H + 4, 52, 12) }
    }

    // ---- Buttons along the top ----

    pub fn top_buttons(&self) -> Vec<(Top, Rect, String)> {
        let mut v = vec![(Top::Save, (72, 2, 44, 14), "SAVE".to_string())];
        // The campaign's team is the only one there: PLAY is the level it's at, and the
        // way out is the start screen.
        if self.campaign.is_some() {
            v.push((Top::Back, (4, 2, 64, 14), "MENU".to_string()));
            v.push((Top::Play, (W - 60, 2, 56, 14), "PLAY".into()));
        } else {
            v.push((Top::Open, (4, 2, 64, 14), "OPEN...".to_string()));
            v.push((Top::Name, (124, 2, 200, 14), self.faction.faction.name.to_uppercase()));
            v.push((Top::Enemy, (W - 124 - ENEMY_W, 2, ENEMY_W, 14), format!("VS TEST {}", self.enemy.name().to_uppercase())));
            v.push((Top::Play, (W - 120, 2, 56, 14), "PLAY".into()));
            v.push((Top::Back, (W - 60, 2, 56, 14), "BACK".into()));
        }
        if !self.sockets() {
            v.push((Top::AddUnit, (4, TOP_H, 64, 14), "+ UNIT".into()));
            v.push((Top::AddBuilding, (72, TOP_H, 88, 14), "+ BUILDING".into()));
        }
        // The team colors, at the right of the bar under the top.
        for i in 0..colors::TEAM.len() {
            v.push((Top::Team(i), (TEAM_X + i as i32 * 14, TOP_H + 2, 12, 12), String::new()));
        }
        v
    }

    pub fn top(&mut self, t: &Top) {
        match t {
            Top::Open => self.popup = Popup::Open(self.open_list()),
            Top::Save => {
                self.save();
            }
            Top::Name => self.edit = Some(TextEdit { target: Target::FactionName, text: self.faction.faction.name.clone() }),
            Top::Enemy => self.enemy = self.enemy.other(),
            Top::Play => self.play(),
            Top::Back => {
                if self.dirty {
                    self.save();
                }
                self.back = true;
            }
            Top::AddUnit => {
                let id = edit::new_unit(&mut self.faction);
                self.put_in_view(&id);
                self.sel = Sel::Node(Node::Unit(id));
                self.scroll = 0;
                self.changed();
            }
            Top::Team(i) => {
                let name = colors::TEAM[*i].0;
                self.faction.faction.team_color = Some(name.to_string());
                self.dirty = true;
                self.say(format!("TEAM COLOR: {}", name.to_uppercase()));
            }
            Top::AddBuilding => {
                let id = edit::new_building(&mut self.faction);
                self.put_in_view(&id);
                self.sel = Sel::Node(Node::Building(id));
                self.scroll = 0;
                self.changed();
            }
        }
    }

    /// A new rectangle goes where it can be seen, below whatever's there.
    fn put_in_view(&mut self, id: &str) {
        let x = self.pan.0 + 16;
        let mut y = self.pan.1 + 16;
        let taken = |e: &Editor, y: i32| e.nodes().iter().any(|n| e.rect_of(n).is_some_and(|(rx, ry, rw, rh)| rx < x - e.pan.0 + RECT_W && rx + rw > x - e.pan.0 && ry < y - e.pan.1 + CANVAS_Y + HEAD_H + 4 && ry + rh + 4 > y - e.pan.1 + CANVAS_Y));
        while taken(self, y) && y < self.pan.1 + 2000 {
            y += HEAD_H + 6;
        }
        self.faction.faction.layout.insert(id.to_string(), [x, y]);
    }

    // ---- Input ----

    pub fn set_modifiers(&mut self, shift: bool, ctrl: bool) {
        self.shift = shift;
        self.ctrl = ctrl;
    }

    /// Whether typed keys go to a text being edited.
    pub fn typing(&self) -> bool {
        self.edit.is_some()
    }

    /// Where the pointer was last seen in the window.
    pub fn last_pointer(&self) -> (i32, i32) {
        self.last_pointer
    }

    pub fn hover(&mut self, p: Option<(i32, i32)>) {
        self.pointer = p;
        if let Some(p) = p {
            self.last_pointer = p;
        }
        self.ticks = self.ticks.wrapping_add(1);
        if let Some((_, t)) = &mut self.message {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.message = None;
            }
        }
        if self.unit.is_some() {
            self.unit_hover(p);
        }
        let Some(p) = p else { return };
        match self.drag.clone() {
            Drag::Move { node, grab } => {
                let id = edit::node_id(&node).to_string();
                let at = [p.0 - grab.0 + self.pan.0, p.1 - grab.1 + self.pan.1 - CANVAS_Y];
                if self.faction.faction.layout.get(&id) != Some(&at) {
                    self.faction.faction.layout.insert(id, at);
                    self.dirty = true;
                }
            }
            Drag::Pan { start, pan0 } => self.pan = (pan0.0 - (p.0 - start.0), pan0.1 - (p.1 - start.1)),
            Drag::Scrub { node, path, spec, x0, v0, moved } => {
                let dx = p.0 - x0;
                if !moved && dx.abs() <= 2 {
                    return;
                }
                let step = if self.shift { spec.step / 10.0 } else { spec.step };
                let x = v0 + (dx / PX_PER_STEP) as f64 * step;
                self.drag = Drag::Scrub { node: node.clone(), path: path.clone(), spec, x0, v0, moved: true };
                let current = self.value_of(&node).and_then(|(v, _)| fields::get(&v, &path).and_then(|x| x.as_float().or(x.as_integer().map(|i| i as f64))));
                if current != Some(x.clamp(spec.min, spec.max)) {
                    self.set_number(&node, &path, spec, x);
                }
            }
            _ => {}
        }
    }

    /// Arrow keys (or W A S D) move the canvas.
    pub fn pan_by(&mut self, dx: i32, dy: i32) {
        // (On the unit screen they move the yard.)
        if self.unit.is_some() {
            self.unit_pan(dx, dy);
            return;
        }
        self.pan.0 += dx;
        self.pan.1 += dy;
    }

    /// The mouse wheel: the panel scrolls, or the canvas moves.
    pub fn wheel(&mut self, lines: f64) {
        if self.unit.is_some() && self.unit_wheel(lines) {
            return;
        }
        let over_panel = self.pointer.is_some_and(|p| p.0 >= PANEL_X);
        let px = (lines * 3.0 * ROW_H as f64).round() as i32;
        if over_panel {
            let rows = self.rows().len() as i32;
            let room = H - self.rows_top() - 8;
            let most = (rows * ROW_H - room).max(0);
            self.scroll = (self.scroll - px).clamp(0, most);
        } else if self.shift {
            self.pan.0 -= px;
        } else {
            self.pan.1 -= px;
        }
    }

    fn commit_edit(&mut self) {
        let Some(e) = self.edit.take() else { return };
        let text = e.text.trim().to_string();
        match e.target {
            Target::FactionName => {
                if !text.is_empty() {
                    self.faction.faction.name = text;
                    self.dirty = true;
                }
            }
            Target::Field { node, path, number: Some(spec) } => match text.parse::<f64>() {
                Ok(x) => self.set_number(&node, &path, spec, x),
                Err(_) => self.say(format!("{text} ISN'T A NUMBER")),
            },
            Target::Field { node, path, number: None } => {
                if !text.is_empty() {
                    self.change(&node, |v| fields::set(v, &path, Value::String(text)));
                }
            }
        }
    }

    pub fn type_text(&mut self, s: &str) {
        let Some(e) = &mut self.edit else { return };
        for c in s.chars() {
            let ok = match e.target {
                Target::Field { number: Some(_), .. } => c.is_ascii_digit() || c == '.' || c == '-',
                _ => !c.is_control() && c.is_ascii(),
            };
            if ok && e.text.chars().count() < 28 {
                e.text.push(c);
            }
        }
    }

    /// A click or key begins: the faction as it is, to undo back to.
    fn begin(&mut self) {
        if self.gesture.is_none() {
            self.gesture = Some(self.faction.clone());
        }
    }

    /// It ends: if it changed anything, that's one step to undo.
    fn end(&mut self) {
        let Some(before) = self.gesture.take() else { return };
        if before.to_toml() != self.faction.to_toml() {
            self.history.push(before);
            if self.history.len() > 200 {
                self.history.remove(0);
            }
            self.future.clear();
        }
    }

    pub fn undo(&mut self) {
        let Some(f) = self.history.pop() else {
            self.say("NOTHING TO UNDO");
            return;
        };
        self.future.push(std::mem::replace(&mut self.faction, f));
        // (Not a change to undo in its turn.)
        self.gesture = None;
        self.changed();
        self.say("UNDONE");
    }

    pub fn redo(&mut self) {
        let Some(f) = self.future.pop() else {
            self.say("NOTHING TO REDO");
            return;
        };
        self.history.push(std::mem::replace(&mut self.faction, f));
        self.gesture = None;
        self.changed();
        self.say("REDONE");
    }

    pub fn key(&mut self, k: Key) -> bool {
        self.begin();
        let used = self.key_inner(k);
        self.end();
        used
    }

    fn key_inner(&mut self, k: Key) -> bool {
        if let Some(e) = &mut self.edit {
            match k {
                Key::Backspace => {
                    e.text.pop();
                }
                Key::Enter => self.commit_edit(),
                Key::Cancel => self.edit = None,
                _ => {}
            }
            return true;
        }
        if self.unit.is_some() && !self.ctrl && self.popup == Popup::None {
            return self.unit_key(k);
        }
        match k {
            Key::Cancel => {
                if self.popup != Popup::None {
                    self.popup = Popup::None;
                } else if self.sel != Sel::None {
                    self.sel = Sel::None;
                } else {
                    self.top(&Top::Back);
                }
                true
            }
            Key::Delete if self.unit.is_none() => {
                self.delete_selected();
                true
            }
            Key::Letter('S') if self.ctrl => {
                self.save();
                true
            }
            Key::Letter('Z') if self.ctrl && self.shift => {
                self.redo();
                true
            }
            Key::Letter('Z') if self.ctrl => {
                self.undo();
                true
            }
            Key::Letter('Y') if self.ctrl => {
                self.redo();
                true
            }
            _ => false,
        }
    }

    pub fn delete_selected(&mut self) {
        if self.sockets() {
            // In a template, deleting empties the socket.
            match self.sel.clone() {
                Sel::Node(n) if !self.is_empty(&n) => self.set_filled(&n, false),
                Sel::None => {}
                _ => self.say("A TEMPLATE'S RECTANGLES AND WIRES STAY"),
            }
            return;
        }
        match self.sel.clone() {
            Sel::Node(n) => {
                let name = self.name(&n);
                edit::remove(&mut self.faction, &n);
                self.sel = Sel::None;
                self.changed();
                self.say(format!("{name} REMOVED"));
            }
            Sel::Wire(w) => {
                let t = self.wire_text(&w);
                edit::disconnect(&mut self.faction, &w);
                self.sel = Sel::None;
                self.changed();
                self.say(format!("NO LONGER: {t}"));
            }
            Sel::None => {}
        }
    }

    pub fn left_down(&mut self, p: (i32, i32)) {
        self.begin();
        self.left_down_inner(p);
        // A drag ends when the button's let go.
        if self.drag == Drag::None {
            self.end();
        }
    }

    fn left_down_inner(&mut self, p: (i32, i32)) {
        if self.edit.is_some() {
            self.commit_edit();
        }
        // A list that's open takes the click, or closes.
        match std::mem::replace(&mut self.popup, Popup::None) {
            Popup::None => {}
            pop => {
                for (i, (_, r)) in self.popup_items(&pop).into_iter().enumerate() {
                    if inside(r, p) {
                        match &pop {
                            Popup::Open(list) => {
                                let src = list[i].1.clone();
                                self.open(&src);
                            }
                            Popup::Ability(unit) => {
                                let kind = edit::ABILITY_KINDS[i].0;
                                let unit = unit.clone();
                                self.add_ability(&unit, kind);
                            }
                            Popup::None => {}
                        }
                        return;
                    }
                }
                return;
            }
        }
        if self.unit.is_some() {
            self.unit_left_down(p);
            return;
        }
        if let Some((t, ..)) = self.top_buttons().into_iter().find(|b| inside(b.1, p)) {
            self.top(&t);
            return;
        }
        if p.1 < CANVAS_Y && p.0 < PANEL_X {
            return;
        }
        if p.0 >= PANEL_X {
            self.panel_down(p);
            return;
        }
        // The canvas.
        if let Some(n) = self.port_at(p).filter(|_| !self.sockets()) {
            self.drag = Drag::Wire { from: n };
            return;
        }
        if let Some(n) = self.node_at(p) {
            let body = match &n {
                Node::Research(rid) => self.research_building(rid).map(|b| Node::Building(b.id.clone())).unwrap_or(n.clone()),
                _ => n.clone(),
            };
            if self.sel != Sel::Node(n.clone()) {
                self.scroll = 0;
            }
            self.sel = Sel::Node(n);
            if let Some((x, y, ..)) = self.rect_of(&body) {
                self.drag = Drag::Move { node: body, grab: (p.0 - x, p.1 - y) };
            }
            return;
        }
        if let Some(w) = self.wire_at(p) {
            if self.sockets() {
                self.say(self.wire_text(&w));
                self.sel = Sel::Wire(w);
            } else if self.sel == Sel::Wire(w.clone()) {
                if let Some(k) = edit::switch(&mut self.faction, &w) {
                    let nw = Wire { kind: k, ..w };
                    self.changed();
                    self.say(self.wire_text(&nw));
                    self.sel = Sel::Wire(nw);
                }
            } else {
                self.say(format!("{}{}", self.wire_text(&w), if edit::switch(&mut self.faction.clone(), &w).is_some() { ". CLICK AGAIN TO SWITCH" } else { "" }));
                self.sel = Sel::Wire(w);
            }
            return;
        }
        self.sel = Sel::None;
        self.drag = Drag::Pan { start: p, pan0: self.pan };
    }

    pub fn left_up(&mut self, p: (i32, i32)) {
        self.left_up_inner(p);
        if self.drag == Drag::None {
            self.end();
        }
    }

    fn left_up_inner(&mut self, p: (i32, i32)) {
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Wire { from } => self.finish_wire(&from, p),
            Drag::Scrub { node, path, spec, moved: false, .. } => {
                let text = self.value_of(&node).and_then(|(v, _)| fields::get(&v, &path).cloned()).map_or(String::new(), |v| match v {
                    Value::Integer(i) => i.to_string(),
                    Value::Float(f) => fields::show_number(f, Spec { optional: false, ..spec }),
                    _ => String::new(),
                });
                self.edit = Some(TextEdit { target: Target::Field { node, path, number: Some(spec) }, text });
            }
            _ => {}
        }
        if self.unit.is_some() {
            self.unit_left_up(p);
        }
    }

    pub fn right_down(&mut self, p: (i32, i32)) {
        self.begin();
        if self.unit.is_some() {
            self.unit_right_down(p);
            return;
        }
        if self.sockets() {
            if p.0 < PANEL_X && p.1 >= CANVAS_Y && self.node_at(p).is_some() {
                self.say(Refused::Fixed.text());
            }
            return;
        }
        if p.0 < PANEL_X
            && p.1 >= CANVAS_Y
            && let Some(n) = self.node_at(p)
        {
            self.drag = Drag::Wire { from: n };
        }
    }

    pub fn right_up(&mut self, p: (i32, i32)) {
        if let Drag::Wire { from } = std::mem::replace(&mut self.drag, Drag::None) {
            self.finish_wire(&from, p);
        }
        self.end();
    }

    fn finish_wire(&mut self, from: &Node, p: (i32, i32)) {
        let Some(to) = self.node_at(p).filter(|_| p.0 < PANEL_X) else { return };
        if to == *from {
            return;
        }
        match edit::connect(&mut self.faction, from, &to) {
            Ok(kind) => {
                let w = Wire { kind, from: from.clone(), to };
                self.changed();
                self.say(self.wire_text(&w));
                self.sel = Sel::Wire(w);
            }
            Err(e) => self.say(e),
        }
    }

    fn panel_down(&mut self, p: (i32, i32)) {
        let Sel::Node(n) = self.sel.clone() else {
            if let Sel::Wire(_) = self.sel
                && inside(self.delete_rect(), p)
            {
                self.delete_selected();
            }
            return;
        };
        // (The unit screen's stats have no buttons above their rows.)
        if self.unit.is_none() {
            if inside(self.delete_rect(), p) {
                self.delete_selected();
                return;
            }
            if inside(self.fill_rect(), p) {
                let fill = self.is_empty(&n);
                self.set_filled(&n, fill);
                return;
            }
            if let Some(id) = self.unit_shown().map(str::to_string) {
                if inside(self.open_rect(), p) {
                    self.open_unit(&id);
                    return;
                }
                if inside(self.stats_rect(), p) {
                    self.all_stats = !self.all_stats;
                    self.scroll = 0;
                    return;
                }
            }
        }
        if p.1 < self.rows_top() {
            return;
        }
        let Some((row, rect)) = self.row_rects().into_iter().find(|(_, r)| inside(*r, p)) else { return };
        let vr = Self::value_rect(&row, rect);
        match row.field {
            Field::Header { remove: Some(path) } if inside(vr, p) => self.change(&n, |v| fields::remove(v, &path)),
            Field::Number { path, .. } if inside(vr, p) && self.price_held(&n, &path) => self.say(Refused::Price.text()),
            Field::Number { path, spec, value } if inside(vr, p) => {
                self.drag = Drag::Scrub { node: n, path, spec, x0: p.0, v0: value, moved: false };
            }
            Field::Text { path, value } if inside(vr, p) => self.edit = Some(TextEdit { target: Target::Field { node: n, path, number: None }, text: value }),
            Field::Choice { path, options, current } if inside(vr, p) => {
                let next = if self.shift { (current + options.len() - 1) % options.len() } else { (current + 1) % options.len() };
                let o = options[next].clone();
                self.change(&n, |v| {
                    if o == "none" {
                        fields::remove(v, &path);
                    } else {
                        fields::set(v, &path, Value::String(o));
                    }
                });
            }
            Field::Toggle { path, on } if inside(vr, p) => self.change(&n, |v| fields::set(v, &path, Value::Boolean(!on))),
            Field::Member { path, member, .. } if inside(vr, p) => self.change(&n, |v| fields::toggle_member(v, &path, &member)),
            Field::Link { wire: Some(w), .. } if inside(Self::cut_rect(rect), p) => {
                let t = self.wire_text(&w);
                edit::disconnect(&mut self.faction, &w);
                self.changed();
                self.say(format!("NO LONGER: {t}"));
            }
            Field::Link { node, .. } if inside(vr, p) => {
                self.sel = Sel::Node(node);
                self.scroll = 0;
            }
            Field::Button(a) if inside(vr, p) => match a {
                Act::Push(path, x) => self.change(&n, |v| fields::push(v, &path, x)),
                Act::Put(path, x) => self.change(&n, |v| fields::set(v, &path, x)),
                Act::Remove(path) => self.change(&n, |v| fields::remove(v, &path)),
                Act::ChooseAbility => self.popup = Popup::Ability(edit::node_id(&n).to_string()),
                Act::AddResearch => {
                    if let Some(rid) = edit::new_research(&mut self.faction, edit::node_id(&n)) {
                        self.changed();
                        self.sel = Sel::Node(Node::Research(rid));
                        self.scroll = 0;
                    }
                }
                Act::AddUpgrade => {
                    if let Some(id) = edit::add_upgrade(&mut self.faction, edit::node_id(&n)) {
                        self.put_in_view(&id);
                        self.changed();
                        self.say(format!("{} UPGRADES INTO {}: IT KEEPS WHAT {} TRAINS AND RESEARCHES", self.name(&n), self.name(&Node::Building(id.clone())), self.name(&n)));
                        self.sel = Sel::Node(Node::Building(id));
                        self.scroll = 0;
                    }
                }
            },
            _ => {}
        }
    }

    fn popup_items(&self, pop: &Popup) -> Vec<(String, Rect)> {
        match pop {
            Popup::None => Vec::new(),
            Popup::Open(list) => list.iter().enumerate().map(|(i, (l, _))| (l.clone(), (4, TOP_H + i as i32 * 12, 330, 12))).collect(),
            Popup::Ability(_) => {
                let y0 = (H - 12 * edit::ABILITY_KINDS.len() as i32) / 2;
                edit::ABILITY_KINDS.iter().enumerate().map(|(i, (_, l))| (l.to_string(), (PANEL_X - 170, y0 + i as i32 * 12, 160, 12))).collect()
            }
        }
    }

    // ---- Drawing ----

    pub fn draw(&self, fb: &mut Framebuffer) {
        if self.unit.is_some() {
            self.unit_draw(fb);
            return;
        }
        fb.fill_rect(0, 0, W, H, palette::ED_CANVAS);
        self.draw_wires(fb);
        for n in self.nodes() {
            self.draw_rect(fb, &n);
        }
        // A wire being drawn.
        if let (Drag::Wire { from }, Some(p)) = (&self.drag, self.pointer)
            && let Some(a) = self.port(from)
        {
            line(fb, a, p, palette::WHITE);
        }
        self.draw_legend(fb);
        self.draw_top(fb);
        self.draw_panel(fb);
        self.draw_status(fb);
        self.draw_popup(fb);
    }

    fn wire_color(k: WireKind) -> Index {
        match k {
            WireKind::Trains => palette::BAR_WORK,
            WireKind::Requires => palette::TEXT_DIM,
            WireKind::Builds => palette::BAR_BUILD,
            WireKind::TurnsInto | WireKind::Summons => palette::MANA,
            WireKind::Improves | WireKind::Unlocks => palette::MATTER,
            WireKind::UpgradesInto => palette::WHITE,
        }
    }

    fn draw_wires(&self, fb: &mut Framebuffer) {
        let hover = self.pointer.filter(|p| p.0 < PANEL_X && p.1 >= CANVAS_Y && self.drag == Drag::None).and_then(|p| self.wire_at(p));
        for w in self.wires.iter().filter(|w| self.shown(w)) {
            let Some(pts) = self.wire_points(w) else { continue };
            let chosen = self.sel == Sel::Wire(w.clone()) || hover.as_ref() == Some(w);
            // (A wire to or from an empty socket is faint: it's not in the team.)
            let faint = self.is_empty(&w.from) || self.is_empty(&w.to);
            let c = if chosen {
                palette::WHITE
            } else if faint {
                palette::ED_RESEARCH
            } else {
                Self::wire_color(w.kind)
            };
            for s in pts.windows(2) {
                line(fb, s[0], s[1], c);
                if chosen {
                    line(fb, (s[0].0, s[0].1 + 1), (s[1].0, s[1].1 + 1), c);
                }
            }
            // The arrowhead.
            let (x, y) = pts[pts.len() - 1];
            for i in 0..4 {
                fb.fill_rect(x - 4 + i, y - (3 - i), 1, 2 * (3 - i) + 1, c);
            }
        }
    }

    fn draw_rect(&self, fb: &mut Framebuffer, n: &Node) {
        let Some((x, y, w, h)) = self.rect_of(n) else { return };
        if x > PANEL_X || y > H || x + w < 0 || y + h < CANVAS_Y {
            return;
        }
        let item = self.item(n);
        let broken = item.is_some_and(Item::breaks_rules);
        // An empty socket is a dark outline, with a + if it can be filled now.
        let empty = self.is_empty(n);
        let head = if empty {
            palette::PANEL_DARK
        } else if matches!(n, Node::Unit(_)) {
            palette::ED_UNIT
        } else {
            palette::ED_BUILDING
        };
        fb.fill_rect(x, y, w, h, if empty { palette::PANEL_DARK } else { palette::ED_RESEARCH });
        fb.fill_rect(x, y, w, HEAD_H, head);
        let max = self.socket(n).and_then(|s| s.max);
        // An empty socket that can be filled now shows "+/max": the + in green.
        let fillable = self.fillable(n);
        let pts = match (item, max) {
            _ if self.locked(n) => "LOCKED".to_string(),
            (Some(i), Some(m)) => format!("{:.0}/{m:.0}", i.socket_points()),
            (Some(i), None) => format!("{:.0}", i.points),
            (None, Some(m)) => format!("{}/{m:.0}", if fillable { "+" } else { "-" }),
            (None, None) => (if fillable { "+" } else { "-" }).to_string(),
        };
        let pw = text_width(&pts);
        text(fb, x + 4, y + 5, &clip(&self.name(n), (w - pw - 12) / ADVANCE), if empty { palette::TEXT_DIM } else { palette::WHITE });
        text(fb, x + w - pw - 5, y + 5, &pts, if broken { palette::HP_LOW } else if empty { palette::TEXT_DIM } else { palette::BAR_BUILD });
        if fillable {
            text(fb, x + w - pw - 5, y + 5, "+", palette::BAR_WORK);
        }
        // How full its socket is.
        if let (Some(i), Some(m)) = (item, max) {
            socket_bar(fb, x + 1, y + HEAD_H - 3, w - 2, 2, i.socket_points(), m);
        }
        // Research lines.
        if let Node::Building(bid) = n
            && let Some(b) = self.faction.building(bid)
        {
            for (i, r) in b.research.iter().enumerate() {
                let ly = y + HEAD_H + i as i32 * LINE_H;
                let rn = Node::Research(r.id.clone());
                let ri = self.item(&rn);
                let rp = match (ri, r.socket.as_ref().and_then(|s| s.max)) {
                    (Some(i), Some(m)) => format!("{:.0}/{m:.0}", i.socket_points()),
                    (Some(i), None) => format!("{:.0}", i.points),
                    (None, _) => "-".to_string(),
                };
                let rbroken = ri.is_some_and(Item::breaks_rules);
                if self.sel == Sel::Node(rn.clone()) {
                    fb.fill_rect(x + 1, ly, w - 2, LINE_H, palette::PANEL_LIGHT);
                }
                let rempty = self.is_empty(&rn);
                let rfill = self.fillable(&rn);
                let mark = if rfill { "+" } else { "-" };
                let rp = if self.locked(&rn) {
                    "LOCKED".to_string()
                } else if rempty {
                    r.socket.as_ref().and_then(|s| s.max).map_or(mark.into(), |m| format!("{mark}/{m:.0}"))
                } else {
                    rp
                };
                text(fb, x + 8, ly + 2, &clip(&r.name.to_uppercase(), (w - text_width(&rp) - 16) / ADVANCE), palette::TEXT_DIM);
                text(fb, x + w - text_width(&rp) - 5, ly + 2, &rp, if rbroken { palette::HP_LOW } else { palette::TEXT_DIM });
                if rfill {
                    text(fb, x + w - text_width(&rp) - 5, ly + 2, "+", palette::BAR_WORK);
                }
                fb.fill_rect(x + w, ly + LINE_H / 2 - 1, 3, 3, palette::MATTER);
            }
        }
        let outline = if self.sel == Sel::Node(n.clone()) {
            palette::WHITE
        } else if broken {
            palette::HP_LOW
        } else {
            palette::BLACK
        };
        fb.rect_outline(x, y, w, h, outline);
        if self.sel == Sel::Node(n.clone()) || broken {
            fb.rect_outline(x - 1, y - 1, w + 2, h + 2, outline);
        }
        // The wire dot.
        let hot = self.pointer.is_some_and(|p| self.port(n).is_some_and(|(px, py)| (p.0 - px).abs() <= 4 && (p.1 - py).abs() <= 4));
        fb.fill_rect(x + w - 1, y + HEAD_H / 2 - 2, 4, 5, if hot { palette::WHITE } else { palette::BAR_WORK });
    }

    fn draw_legend(&self, fb: &mut Framebuffer) {
        let kinds = [WireKind::Trains, WireKind::Requires, WireKind::Builds, WireKind::TurnsInto, WireKind::Improves, WireKind::UpgradesInto];
        let mut x = 6;
        let y = STATUS_Y - 12;
        for k in kinds {
            fb.fill_rect(x, y + 3, 10, 2, Self::wire_color(k));
            x += 14;
            x += text(fb, x, y, k.label(), Self::wire_color(k)) + 12;
        }
    }

    fn draw_top(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, TOP_H, palette::PANEL);
        fb.fill_rect(0, TOP_H, PANEL_X, TOOL_H, palette::PANEL_DARK);
        for (t, r, label) in self.top_buttons() {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            let (x, y, w, h) = r;
            if let Top::Team(i) = t {
                let chosen = colors::team_of(self.faction.faction.team_color.as_deref()) == i && self.faction.faction.team_color.is_some();
                fb.fill_rect(x, y, w, h, colors::team_index(i));
                fb.rect_outline(x - 1, y - 1, w + 2, h + 2, if chosen { palette::WHITE } else if hover { palette::TEXT_DIM } else { palette::BLACK });
                continue;
            }
            let editing_name = t == Top::Name && matches!(self.edit, Some(TextEdit { target: Target::FactionName, .. }));
            fb.fill_rect(x, y, w, h, if editing_name { palette::BLACK } else if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
            fb.rect_outline(x, y, w, h, if t == Top::Play { palette::BAR_WORK } else { palette::TEXT_DIM });
            let shown = if editing_name { self.edit_text() } else { label };
            text(fb, x + 4, y + 4, &clip(&shown, (w - 8) / ADVANCE), palette::WHITE);
        }
        // The team cost is free design's budget; in socket mode the sockets'
        // maximums are the limit, so it isn't shown (Henry, 2026-12-09:
        // "there's no need for TEAM COST X to display in the socket mode").
        let tx = 340;
        let px = if self.sockets() {
            tx
        } else {
            let team = format!("TEAM COST {:.0}", self.report.team.round() + 0.0);
            text_scaled(fb, tx, 2, &team, palette::BAR_BUILD, 2);
            tx + text_width(&team) * 2 + 12
        };
        if !self.problems.is_empty() {
            let s = format!("{} PROBLEM{}", self.problems.len(), if self.problems.len() == 1 { "" } else { "S" });
            text(fb, px, 6, &s, palette::HP_LOW);
        }
        let saved = if self.dirty { "NOT SAVED" } else { "SAVED" };
        text(fb, W - 124 - ENEMY_W - text_width(saved) - 8, 6, saved, palette::TEXT_DIM);
        // The mode, on the bar under the top: after the buttons there, where there are any.
        text(fb, if self.sockets() { 6 } else { 170 }, TOP_H + 4, self.mode().title(), palette::BAR_BUILD);
        text(fb, TEAM_X - text_width("TEAM COLOR") - 6, TOP_H + 4, "TEAM COLOR", palette::TEXT_DIM);
    }

    fn edit_text(&self) -> String {
        let Some(e) = &self.edit else { return String::new() };
        let cursor = if (self.ticks / 12).is_multiple_of(2) { "_" } else { " " };
        format!("{}{cursor}", e.text.to_uppercase())
    }

    fn draw_status(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, STATUS_Y, PANEL_X, H - STATUS_Y, palette::PANEL_DARK);
        let hover = self.pointer.filter(|p| p.0 < PANEL_X && p.1 >= CANVAS_Y && p.1 < STATUS_Y);
        let (s, c) = if let Some((m, _)) = &self.message {
            (m.clone(), palette::BAR_BUILD)
        } else if let Some(w) = hover.filter(|_| self.drag == Drag::None).and_then(|p| self.wire_at(p)) {
            (self.wire_text(&w), palette::WHITE)
        } else if let Drag::Wire { from } = &self.drag {
            (format!("WIRE FROM {}", self.name(from)), palette::WHITE)
        } else {
            // Keys and what they do, no sentences (Henry, 2026-12-18: "this should just say "CTRL+Z:
            // UNDO, CTRL+S: SAVE"").
            let s = if self.sockets() { "CTRL+Z: UNDO, CTRL+S: SAVE" } else { "DELETE: REMOVE, CTRL+Z: UNDO, CTRL+S: SAVE" };
            (s.into(), palette::TEXT_DIM)
        };
        text(fb, 6, STATUS_Y + 3, &clip(&s, (PANEL_X - 12) / ADVANCE), c);
    }

    fn draw_panel(&self, fb: &mut Framebuffer) {
        fb.fill_rect(PANEL_X, TOP_H, PANEL_W, H - TOP_H, palette::PANEL);
        fb.fill_rect(PANEL_X, TOP_H, 1, H - TOP_H, palette::BLACK);
        let x = PANEL_X + 6;
        match &self.sel {
            Sel::None => self.draw_overview(fb),
            Sel::Wire(w) => {
                let mut y = TOP_H + 6;
                text(fb, x, y, "WIRE", palette::TEXT_DIM);
                self.button(fb, self.delete_rect(), "DELETE");
                y += 16;
                for l in wrap(&self.wire_text(w), (PANEL_W - 12) / ADVANCE) {
                    text(fb, x, y, &l, Self::wire_color(w.kind));
                    y += 10;
                }
                let hint = match (&w.from, &w.to, w.kind) {
                    _ if self.sockets() => Some("A TEMPLATE'S WIRES STAY AS THEY ARE."),
                    (Node::Building(_), Node::Unit(_), WireKind::Trains | WireKind::Requires) => Some("CLICK THE WIRE AGAIN TO SWITCH IT BETWEEN TRAINS AND REQUIRED FIRST."),
                    (Node::Building(_), Node::Building(_), WireKind::Requires | WireKind::UpgradesInto) if edit::switch(&mut self.faction.clone(), w).is_some() => {
                        Some("CLICK THE WIRE AGAIN TO SWITCH IT BETWEEN REQUIRED FIRST AND UPGRADES INTO. AN UPGRADE KEEPS WHAT IT'S UPGRADED FROM TRAINS AND RESEARCHES, AND HAS ITS SIZE.")
                    }
                    _ => None,
                };
                if let Some(hint) = hint {
                    y += 6;
                    for l in wrap(hint, (PANEL_W - 12) / ADVANCE) {
                        text(fb, x, y, &l, palette::TEXT_DIM);
                        y += 10;
                    }
                }
            }
            Sel::Node(n) => self.draw_item(fb, n),
        }
    }

    fn button(&self, fb: &mut Framebuffer, r: Rect, label: &str) {
        let hover = self.pointer.is_some_and(|p| inside(r, p));
        let (x, y, w, h) = r;
        fb.fill_rect(x, y, w, h, if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
        fb.rect_outline(x, y, w, h, palette::TEXT_DIM);
        text(fb, x + (w - text_width(label)) / 2, y + (h - 7) / 2, label, palette::WHITE);
    }

    /// The preview (Henry, 2026-12-08: "leave a spot for unit sprite previews"): a unit's
    /// icon, its sprite's (`icon_form`), in the team color and its skins (`palette`);
    /// a building, its chosen art or the team-coloured footprint for automatic selection.
    fn draw_preview(&self, fb: &mut Framebuffer, n: &Node, x: i32, y: i32) {
        fb.fill_rect(x, y, PREVIEW, PREVIEW, palette::PANEL_DARK);
        fb.rect_outline(x, y, PREVIEW, PREVIEW, palette::TEXT_DIM);
        let team = colors::team_index(colors::team_of(self.faction.faction.team_color.as_deref()));
        let (cx, cy) = (x + PREVIEW / 2, y + PREVIEW / 2 - 3);
        match n {
            Node::Unit(id) => {
                let Some(u) = self.faction.unit(id) else { return };
                let set = SpriteSet::shared();
                let (name, air) = icon_form(&u.sprite, u.movement.contains(&autorts_sim::data::Movement::Fly));
                if let Some(f) = set.icon(name, air) {
                    let table = self.colours().form(name, skins_of(u.skin.as_deref(), u.skin2.as_deref()));
                    set.draw(fb, f, (x + (PREVIEW - f.w as i32) / 2, y + (PREVIEW - f.h as i32) / 2), H, &table);
                    return;
                }
            }
            Node::Building(id) => {
                let Some(b) = self.faction.building(id) else { return };
                let colours = self.colours();
                if buildings::preview(fb, &colours, b, x, y, PREVIEW) {
                    // Keep the full-size art visible while cycling through sprites or colours.
                    if self.pointer.is_some_and(|p| {
                        inside((x, y, PREVIEW, PREVIEW), p) || self.row_rects().iter().any(|(row, r)| {
                            matches!(row.label.as_str(), "SPRITE" | "COLOR 1" | "COLOR 2") && inside(*r, p)
                        })
                    }) {
                        let side = 156;
                        let left = PANEL_X - side - 4;
                        fb.fill_rect(left, y, side, side, palette::PANEL_DARK);
                        fb.rect_outline(left, y, side, side, palette::TEXT_DIM);
                        buildings::preview(fb, &colours, b, left, y, side);
                    }
                    return;
                }
                let (w, h) = (b.size[0].max(1) as i32, b.size[1].max(1) as i32);
                let t = (40 / w.max(h)).min(10);
                let (bw, bh) = (w * t, h * t);
                fb.fill_rect(cx - bw / 2, cy - bh / 2, bw, bh, team);
                fb.rect_outline(cx - bw / 2, cy - bh / 2, bw, bh, palette::BLACK);
            }
            Node::Research(_) => {}
        }
        text(fb, x + 3, y + PREVIEW - 9, "PREVIEW", palette::TEXT_DIM);
    }

    fn draw_overview(&self, fb: &mut Framebuffer) {
        if self.sockets() {
            self.draw_socket_overview(fb);
            return;
        }
        let x = PANEL_X + 6;
        let mut y = TOP_H + 6;
        text(fb, x, y, &self.faction.faction.name.to_uppercase(), palette::WHITE);
        y += 12;
        text_scaled(fb, x, y, &format!("TEAM COST {:.0}", self.report.team.round() + 0.0), palette::BAR_BUILD, 2);
        y += 20;
        let ranked = self.report.ranked(&self.levers);
        let show = if self.problems.is_empty() { 22 } else { 12 };
        for (it, weight) in ranked.iter().take(show) {
            let c = if it.breaks_rules() { palette::HP_LOW } else { palette::WHITE };
            text(fb, x, y, &clip(&it.name.to_uppercase(), 22), c);
            let s = format!("{:.0} X{:.2}", it.points, weight);
            text(fb, PANEL_X + PANEL_W - 8 - text_width(&s), y, &s, c);
            y += 10;
        }
        if ranked.len() > show {
            text(fb, x, y, &format!("AND {} MORE", ranked.len() - show), palette::TEXT_DIM);
            y += 10;
        }
        if !self.problems.is_empty() {
            y += 6;
            text(fb, x, y, "PROBLEMS", palette::HP_LOW);
            y += 12;
            for p in &self.problems {
                for l in wrap(&p.to_uppercase(), (PANEL_W - 12) / ADVANCE) {
                    if y > H - 12 {
                        return;
                    }
                    text(fb, x, y, &l, palette::HP_LOW);
                    y += 10;
                }
            }
        }
    }

    /// With nothing selected, a template's faction: its name, and how full each socket is. No
    /// sentences (Henry, 2026-12-18, of the template's description: "Cut it too").
    fn draw_socket_overview(&self, fb: &mut Framebuffer) {
        let x = PANEL_X + 6;
        let mut y = TOP_H + 6;
        let chars = (PANEL_W - 12) / ADVANCE;
        text(fb, x, y, &clip(&self.faction.faction.name.to_uppercase(), chars), palette::WHITE);
        y += 12;
        let template = self.faction.faction.template.clone().unwrap_or_default();
        if template != self.faction.faction.name {
            text(fb, x, y, &clip(&format!("IN THE SHAPE OF {}", template.to_uppercase()), chars), palette::TEXT_DIM);
            y += 12;
        }
        let all = templates::sockets(&self.faction);
        let (mut used, mut room, mut filled, mut locked) = (0.0, 0.0, 0, 0);
        // (name, points or None if empty, maximum, can be filled now)
        let mut rows: Vec<(String, Option<f64>, f64, bool)> = Vec::new();
        for ((kind, id), s) in &all {
            let Some(max) = s.max else { continue };
            room += max;
            let name = self.report.item(*kind, id).map(|i| i.name.clone()).unwrap_or_else(|| self.name(&node_of(*kind, id)));
            let pts = (!s.empty).then(|| self.report.item(*kind, id).map_or(0.0, Item::socket_points));
            if let Some(p) = pts {
                used += p;
                filled += 1;
            }
            // (What the campaign hasn't opened yet isn't counted: it isn't there to fill.)
            if s.locked {
                room -= max;
                locked += 1;
                continue;
            }
            let fillable = self.fillable(&node_of(*kind, id));
            rows.push((name.to_uppercase(), pts, max, fillable));
        }
        text_scaled(fb, x, y, &format!("{filled} OF {}", all.len() - locked), palette::BAR_BUILD, 2);
        y += 16;
        text(fb, x, y, "SOCKETS", palette::TEXT_DIM);
        y += 10;
        text(fb, x, y, &format!("{used:.0} OF {room:.0} POINTS"), palette::TEXT_DIM);
        y += 10;
        socket_bar(fb, x, y, PANEL_W - 14, 4, used, room);
        y += 14;
        // The filled ones, biggest first, then the empty ones that can be
        // filled now, then the rest.
        rows.sort_by(|a, b| b.1.is_some().cmp(&a.1.is_some()).then(b.3.cmp(&a.3)).then(b.2.total_cmp(&a.2)).then(a.0.cmp(&b.0)));
        for (name, pts, max, fillable) in rows {
            if y > H - 20 {
                text(fb, x, y, "...", palette::TEXT_DIM);
                break;
            }
            text(fb, x, y, &clip(&name, 22), if pts.is_some() { palette::WHITE } else { palette::TEXT_DIM });
            let s = pts.map_or(format!("{}/{max:.0}", if fillable { "+" } else { "-" }), |p| format!("{p:.0}/{max:.0}"));
            let sx = PANEL_X + PANEL_W - 70 - text_width(&s);
            text(fb, sx, y, &s, if pts.is_some() { palette::BAR_BUILD } else { palette::TEXT_DIM });
            if fillable {
                text(fb, sx, y, "+", palette::BAR_WORK);
            }
            socket_bar(fb, PANEL_X + PANEL_W - 64, y + 2, 56, 3, pts.unwrap_or(0.0), max);
            y += 10;
        }
        if !self.problems.is_empty() && y < H - 20 {
            text(fb, x, y + 4, &format!("{} PROBLEMS", self.problems.len()), palette::HP_LOW);
        }
    }

    fn draw_item(&self, fb: &mut Framebuffer, n: &Node) {
        let x = PANEL_X + 6;
        let mut y = TOP_H + 6;
        let kind = match n {
            Node::Unit(_) => "UNIT".to_string(),
            Node::Building(_) => "BUILDING".to_string(),
            Node::Research(rid) => format!("RESEARCH AT {}", self.research_building(rid).map_or(String::new(), |b| b.name.to_uppercase())),
        };
        let empty = self.is_empty(n);
        let kind = match self.socket(n) {
            Some(s) if s.locked => format!("{kind}: LOCKED"),
            Some(_) if empty => format!("{kind}: AN EMPTY SOCKET"),
            Some(_) => format!("{kind}: A SOCKET"),
            None => kind,
        };
        text(fb, x, y, &kind, palette::TEXT_DIM);
        if !self.sockets() {
            self.button(fb, self.delete_rect(), "DELETE");
        } else if !self.locked(n) {
            self.button(fb, self.fill_rect(), if empty { "FILL IN" } else { "EMPTY IT" });
        }
        y += 12;
        let px = if matches!(n, Node::Research(_)) {
            x
        } else if empty {
            fb.fill_rect(x, y, PREVIEW, PREVIEW, palette::PANEL_DARK);
            fb.rect_outline(x, y, PREVIEW, PREVIEW, palette::ED_RESEARCH);
            text(fb, x + (PREVIEW - text_width("EMPTY")) / 2, y + PREVIEW / 2 - 3, "EMPTY", palette::TEXT_DIM);
            x + PREVIEW + 8
        } else {
            self.draw_preview(fb, n, x, y);
            x + PREVIEW + 8
        };
        if empty && let Some(max) = self.socket(n).and_then(|s| s.max) {
            text(fb, px, y + 4, &format!("UP TO {max:.0} POINTS"), palette::TEXT_DIM);
        }
        if let Some(it) = self.item(n) {
            let broken = it.breaks_rules();
            let max = self.socket(n).and_then(|s| s.max);
            let pts = format!("{:.0}", if max.is_some() { it.socket_points() } else { it.points });
            text_scaled(fb, px, y, &pts, if broken { palette::HP_LOW } else { palette::BAR_BUILD }, 2);
            let after = px + text_width(&pts) * 2 + 8;
            match max {
                Some(max) => {
                    text(fb, after, y + 4, &format!("OF {max:.0} POINTS"), palette::TEXT_DIM);
                    socket_bar(fb, px, y + 18, (PANEL_X + PANEL_W - 10 - px).min(160), 4, it.socket_points(), max);
                }
                None => {
                    let rank = self.report.ranked(&self.levers).iter().position(|(i, _)| i.kind == it.kind && i.id == it.id).unwrap_or(0);
                    let weight = self.levers.team_ratio.powi(rank as i32);
                    text(fb, after, y + 4, "POINTS", palette::TEXT_DIM);
                    text(fb, px, y + 18, &format!("NO. {} IN THE TEAM: X{weight:.2}", rank + 1), palette::TEXT_DIM);
                }
            }
        }
        // A unit's own screen, and whether its stats show here too.
        if self.unit_shown().is_some() {
            self.button(fb, self.open_rect(), "OPEN UNIT");
            let (cx, cy, cw, ch) = self.stats_rect();
            let hover = self.pointer.is_some_and(|p| inside((cx, cy, cw, ch), p));
            fb.fill_rect(cx, cy, 10, 10, palette::PANEL_DARK);
            fb.rect_outline(cx, cy, 10, 10, if hover { palette::WHITE } else { palette::TEXT_DIM });
            if self.all_stats {
                fb.fill_rect(cx + 3, cy + 3, 4, 4, palette::BAR_WORK);
            }
            text(fb, cx + 16, cy + 2, "SHOW ALL STATS", palette::TEXT_DIM);
        }
        y += Self::top_block_h(n);
        for (l, c) in self.head_lines(n) {
            text(fb, x, y, &l, c);
            y += 10;
        }
        self.draw_rows(fb, n);
    }

    /// The panel's rows for an item, from `rows_top` down, as far as they're scrolled.
    fn draw_rows(&self, fb: &mut Framebuffer, n: &Node) {
        let top = self.rows_top();
        fb.fill_rect(PANEL_X + 1, top - 3, PANEL_W - 1, 1, palette::PANEL_DARK);
        let flags = self.item(n).map(|i| i.flags.clone()).unwrap_or_default();
        for (row, rect) in self.row_rects() {
            if rect.1 < top || rect.1 + ROW_H > H {
                continue;
            }
            self.draw_row(fb, n, &row, rect, &flags);
        }
        // More below, or above.
        let rows = self.rows().len() as i32;
        if self.scroll > 0 {
            text(fb, W - 14, top, "^", palette::WHITE);
        }
        if top - self.scroll + rows * ROW_H > H {
            text(fb, W - 14, H - 9, "V", palette::WHITE);
        }
    }

    fn draw_row(&self, fb: &mut Framebuffer, n: &Node, row: &Row, rect: Rect, flags: &[Flag]) {
        let (x, y, ..) = rect;
        let lx = x + 6 + row.indent * 8;
        let vr = Self::value_rect(row, rect);
        let hover = self.pointer.is_some_and(|p| inside(vr, p));
        // A field that breaks a rule is red.
        let red = |path: &[Seg]| {
            let k = path.iter().rev().find_map(|s| match s {
                Seg::Key(k) => Some(k.as_str()),
                _ => None,
            });
            let parent = if path.len() >= 2 {
                match &path[path.len() - 2] {
                    Seg::Key(k) => k.as_str(),
                    _ => "",
                }
            } else {
                ""
            };
            flags.iter().any(|f| match f {
                Flag::Matter { .. } => k == Some("matter") && parent == "cost",
                Flag::Energy { .. } => k == Some("energy") && parent == "cost",
                Flag::Supply { .. } => k == Some("supply"),
                Flag::Time { .. } => k == Some("build_time") || k == Some("time"),
                Flag::Hp { .. } => k == Some("hp"),
                _ => false,
            })
        };
        let editing = |path: &Path| matches!(&self.edit, Some(TextEdit { target: Target::Field { node, path: p, .. }, .. }) if node == n && p == path);
        let box_ = |fb: &mut Framebuffer, s: &str, c: Index, on: bool| {
            let (bx, by, bw, bh) = vr;
            fb.fill_rect(bx, by, bw, bh, if on { palette::BLACK } else if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
            text(fb, bx + 3, by + 2, &clip(s, (bw - 6) / ADVANCE), c);
        };
        match &row.field {
            Field::Header { remove } => {
                fb.fill_rect(x + 1, y, PANEL_W - 1, ROW_H - 1, palette::PANEL_DARK);
                let c = if row.label == "ABILITY" || flags.iter().any(|f| matches!(f, Flag::Abilities { .. })) && remove.as_ref().is_some_and(|p| matches!(p.first(), Some(Seg::Key(k)) if k == "ability")) {
                    palette::HP_LOW
                } else {
                    palette::WHITE
                };
                text(fb, lx, y + 2, &row.label, c);
                if remove.is_some() {
                    let (bx, by, bw, bh) = vr;
                    fb.fill_rect(bx, by, bw, bh, if hover { palette::HP_LOW } else { palette::PANEL });
                    text(fb, bx + 4, by + 1, "X", palette::WHITE);
                }
                return;
            }
            Field::Button(a) => {
                let (bx, by, bw, bh) = vr;
                fb.fill_rect(bx, by, bw, bh, if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
                fb.rect_outline(bx, by, bw, bh, palette::TEXT_DIM);
                text(fb, bx + 4, by + 2, &fields::act_label(a), palette::WHITE);
                return;
            }
            Field::Link { node, wire } => {
                let c = wire.as_ref().map_or(palette::TEXT_DIM, |w| Self::wire_color(w.kind));
                text(fb, lx, y + 2, &clip(&row.label, (VALUE_X - 8) / ADVANCE), c);
                let (bx, by, bw, bh) = vr;
                fb.fill_rect(bx, by, bw, bh, if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
                text(fb, bx + 3, by + 2, &clip(&self.name(node), (bw - 6) / ADVANCE), palette::WHITE);
                if wire.is_some() {
                    let (cx, cy, cw, ch) = Self::cut_rect(rect);
                    let hot = self.pointer.is_some_and(|p| inside((cx, cy, cw, ch), p));
                    fb.fill_rect(cx, cy, cw, ch, if hot { palette::HP_LOW } else { palette::PANEL });
                    text(fb, cx + 4, cy + 1, "X", palette::WHITE);
                }
                return;
            }
            _ => {}
        }
        let label_c = match &row.field {
            Field::Number { path, .. } if red(path) => palette::HP_LOW,
            _ => palette::TEXT_DIM,
        };
        // A note has no value, so it can use the whole width.
        let room = if row.field == Field::Note { PANEL_W - 12 - row.indent * 8 } else { VALUE_X - 8 - row.indent * 8 };
        text(fb, lx, y + 2, &clip(&row.label, room / ADVANCE), label_c);
        let (r, b, u) = self.context_lists();
        let names: Names = r.into_iter().chain(b).chain(u).collect();
        match &row.field {
            Field::Number { path, spec, value } => {
                let held = self.price_held(n, path);
                let s = if editing(path) { self.edit_text() } else { fields::show_number(*value, *spec) };
                box_(fb, &s, if red(path) { palette::HP_LOW } else if held { palette::TEXT_DIM } else { palette::WHITE }, editing(path));
                let (bx, by, bw, _) = vr;
                if held {
                    // A price that's held: no dragging it.
                    text(fb, bx + bw - 6 * ADVANCE - 2, by + 2, "LOCKED", palette::TEXT_DIM);
                } else if !editing(path) {
                    // Dragging marks.
                    text(fb, bx + bw - 11, by + 2, "<>", palette::TEXT_DIM);
                }
            }
            Field::Text { path, value } => {
                let s = if editing(path) { self.edit_text() } else { value.to_uppercase() };
                box_(fb, &s, palette::WHITE, editing(path));
            }
            Field::Choice { path, options, current } => {
                box_(fb, &fields::choice_label(path, options, *current, &names), palette::MATTER, false)
            }
            Field::Toggle { on, .. } | Field::Member { on, .. } => box_(fb, if *on { "YES" } else { "NO" }, if *on { palette::BAR_WORK } else { palette::TEXT_DIM }, false),
            _ => {}
        }
    }

    fn draw_popup(&self, fb: &mut Framebuffer) {
        let items = self.popup_items(&self.popup);
        if items.is_empty() {
            return;
        }
        let (x0, y0) = (items[0].1.0, items[0].1.1);
        let w = items[0].1.2;
        let h = items.len() as i32 * 12;
        fb.fill_rect(x0 - 2, y0 - 2, w + 4, h + 4, palette::BLACK);
        for (l, r) in items {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            fb.fill_rect(r.0, r.1, r.2, r.3, if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
            text(fb, r.0 + 4, r.1 + 3, &clip(&l, (r.2 - 8) / ADVANCE), palette::WHITE);
        }
    }
}

/// A wire, said from the end it leaves.
fn outward(k: WireKind) -> &'static str {
    match k {
        WireKind::Trains => "TRAINS",
        WireKind::Requires => "REQUIRED FIRST FOR",
        WireKind::Builds => "BUILDS",
        WireKind::TurnsInto => "TURNS INTO",
        WireKind::Summons => "SUMMONS",
        WireKind::Improves => "IMPROVES",
        WireKind::Unlocks => "UNLOCKS AN ABILITY OF",
        WireKind::UpgradesInto => "UPGRADES INTO",
    }
}

/// A wire, said from the end it goes into.
fn inward(k: WireKind) -> &'static str {
    match k {
        WireKind::Trains => "TRAINED AT",
        WireKind::Requires => "REQUIRES",
        WireKind::Builds => "BUILT BY",
        WireKind::TurnsInto => "TURNS FROM",
        WireKind::Summons => "SUMMONED BY",
        WireKind::Improves => "IMPROVED BY",
        WireKind::Unlocks => "ABILITY UNLOCKED BY",
        WireKind::UpgradesInto => "UPGRADED FROM",
    }
}

/// What a rule break means, said plainly.
fn flag_text(f: &Flag) -> String {
    match f {
        Flag::Matter { have, min } => format!("MATTER {have} IS UNDER ITS MINIMUM {min:.0}"),
        Flag::Energy { have, min } => format!("ENERGY {have} IS UNDER ITS MINIMUM {min:.0}"),
        Flag::Supply { have, min } => format!("SUPPLY {have} IS UNDER ITS MINIMUM {min:.2}"),
        Flag::Time { have, min } => format!("TIME {have:.1}S IS UNDER ITS MINIMUM {min:.1}S"),
        Flag::Hp { have, min } => format!("HP {have:.0} IS UNDER ITS MINIMUM {min:.0}"),
        Flag::Abilities { have, allowed, depth } => format!("{have} SPECIAL ABILITIES: {allowed} ALLOWED AT DEPTH {depth}"),
        Flag::FightsAtStart { combat, most } => format!("STARTS IN PLAY WITH {combat:.0} COMBAT POINTS: AT MOST {most:.0} MAY"),
        other => other.to_string().to_uppercase(),
    }
}

/// Cuts a line to fit, with a dot to show it was cut.
fn clip(s: &str, chars: i32) -> String {
    let n = chars.max(1) as usize;
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n.saturating_sub(1)).collect::<String>() + "." }
}

/// Splits text into lines of at most `chars` characters, at spaces.
pub fn wrap(s: &str, chars: i32) -> Vec<String> {
    let n = chars.max(1) as usize;
    let mut out = Vec::new();
    let mut line = String::new();
    for w in s.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > n {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// A one-pixel line.
/// A node from a points kind and an id.
fn node_of(kind: Kind, id: &str) -> Node {
    match kind {
        Kind::Unit => Node::Unit(id.into()),
        Kind::Building => Node::Building(id.into()),
        Kind::Research => Node::Research(id.into()),
    }
}

/// A socket's fill: points out of its maximum, green when it's full.
fn socket_bar(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, points: f64, max: f64) {
    fb.fill_rect(x, y, w, h, palette::BAR_BACK);
    let fill = if max > 0.0 { ((points / max).clamp(0.0, 1.0) * w as f64).round() as i32 } else { 0 };
    let full = points >= max - 0.5;
    fb.fill_rect(x, y, fill, h, if full { palette::BAR_WORK } else { palette::BAR_BUILD });
}

fn line(fb: &mut Framebuffer, (x0, y0): (i32, i32), (x1, y1): (i32, i32), c: Index) {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut x, mut y, mut err) = (x0, y0, dx + dy);
    for _ in 0..4000 {
        fb.set(x, y, c);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("autorts-blueprint-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("replays")).unwrap();
        d.join("replays")
    }

    fn click(e: &mut Editor, p: (i32, i32)) {
        e.hover(Some(p));
        e.left_down(p);
        e.left_up(p);
    }

    fn center(r: Rect) -> (i32, i32) {
        (r.0 + r.2 / 2, r.1 + r.3 / 2)
    }

    fn top_button(e: &Editor, t: Top) -> (i32, i32) {
        center(e.top_buttons().into_iter().find(|b| b.0 == t).unwrap().1)
    }

    fn row_value(e: &Editor, label: &str) -> (i32, i32) {
        let (row, rect) = e.row_rects().into_iter().find(|(r, _)| r.label == label).unwrap_or_else(|| panic!("no row {label} in {:?} (all stats {}, sel {:?})", e.rows().iter().map(|r| r.label.clone()).collect::<Vec<_>>(), e.all_stats, e.sel));
        center(Editor::value_rect(&row, rect))
    }

    #[test]
    fn building_art_is_selected_and_saved_per_building() {
        let dir = temp_dir("building-art");
        let mut e = Editor::open_last(&dir, Mode::FreeDesign);
        e.open(&Source::CopyOf(TestFaction::Terran));
        e.message = None;
        let before = e.report.team;
        for (id, sprite) in [
            ("command_center", "lotus_hall"), ("missile_turret", "stone_gaze"),
            ("supply_depot", "turbine"), ("engineering_bay", "player_hub"),
        ] {
            e.select(id);
            for _ in 0..=crate::unit_art::buildings::sprite_names(id == "missile_turret").count() {
                if e.faction.building(id).unwrap().sprite.as_deref() == Some(sprite) { break; }
                let p = row_value(&e, "SPRITE");
                click(&mut e, p);
            }
            assert_eq!(e.faction.building(id).unwrap().sprite.as_deref(), Some(sprite));
            for label in ["COLOR 1", "COLOR 2"] {
                let p = row_value(&e, label);
                click(&mut e, p);
            }
            e.draw(&mut Framebuffer::new());
        }
        assert_eq!(e.report.team, before);
        assert!(e.save());
        let mut again = Editor::open_last(&dir, Mode::Sockets);
        again.open(&Source::File(e.file.unwrap()));
        let hall = again.faction.building("command_center").unwrap();
        assert_eq!(hall.sprite.as_deref(), Some("lotus_hall"));
        assert_eq!(hall.skin.as_deref(), Some("natural"));
        assert_eq!(hall.skin2.as_deref(), Some("natural"));
        assert_eq!(again.faction.building("missile_turret").unwrap().sprite.as_deref(), Some("stone_gaze"));
        assert_eq!(again.faction.building("supply_depot").unwrap().sprite.as_deref(), Some("turbine"));
        assert_eq!(again.faction.building("engineering_bay").unwrap().sprite.as_deref(), Some("player_hub"));
        assert!(again.faction.building("barracks").unwrap().sprite.is_none());
    }

    #[test]
    fn a_new_faction_is_built_wired_priced_and_saved_by_clicking() {
        let replays = temp_dir("build");
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        // Its stats edited on this screen, with SHOW ALL STATS on.
        e.all_stats = true;
        e.open(&Source::New);
        e.message = None;
        assert_eq!(e.faction.units.len(), 1, "the minimal kit");
        let before = e.report.team;
        // A building and a unit.
        { let at = top_button(&e, Top::AddBuilding); click(&mut e, at); }
        let Sel::Node(Node::Building(barracks)) = e.sel.clone() else { panic!("{:?}", e.sel) };
        { let at = top_button(&e, Top::AddUnit); click(&mut e, at); }
        let Sel::Node(Node::Unit(soldier)) = e.sel.clone() else { panic!() };
        // Wires, by dragging from the dots.
        let drag = |e: &mut Editor, a: &Node, b: &Node| {
            let from = e.port(a).unwrap();
            let to = center(e.rect_of(b).unwrap());
            e.hover(Some(from));
            e.left_down(from);
            e.hover(Some(to));
            e.left_up(to);
        };
        drag(&mut e, &Node::Unit("worker".into()), &Node::Building(barracks.clone()));
        drag(&mut e, &Node::Building(barracks.clone()), &Node::Unit(soldier.clone()));
        let w = edit::wires(&e.faction);
        assert!(w.iter().any(|w| w.kind == WireKind::Builds && w.to == Node::Building(barracks.clone())), "{w:?}");
        assert!(w.iter().any(|w| w.kind == WireKind::Trains && w.to == Node::Unit(soldier.clone())), "{w:?}");
        assert!(e.problems.is_empty(), "{:?}", e.problems);
        // The soldier's health, dragged up: its points go up.
        { let at = center(e.rect_of(&Node::Unit(soldier.clone())).unwrap()); click(&mut e, at); }
        let pts = e.report.item(Kind::Unit, &soldier).unwrap().points;
        let at = row_value(&e, "HEALTH");
        e.hover(Some(at));
        e.left_down(at);
        e.hover(Some((at.0 + 30, at.1)));
        e.left_up((at.0 + 30, at.1));
        let u = e.faction.unit(&soldier).unwrap();
        assert_eq!(u.health, 50.0 + 10.0 * 5.0, "ten steps of 5");
        assert!(e.report.item(Kind::Unit, &soldier).unwrap().points > pts);
        // Clicked without dragging, a number is typed.
        { let at = row_value(&e, "HEALTH"); click(&mut e, at); }
        assert!(e.typing());
        e.key(Key::Backspace);
        e.key(Key::Backspace);
        e.key(Key::Backspace);
        e.type_text("75");
        e.key(Key::Enter);
        assert_eq!(e.faction.unit(&soldier).unwrap().health, 75.0);
        // A matter cost typed under its minimum stops at it.
        { let at = row_value(&e, "MATTER"); click(&mut e, at); }
        for _ in 0..3 {
            e.key(Key::Backspace);
        }
        e.type_text("1");
        e.key(Key::Enter);
        let it = e.report.item(Kind::Unit, &soldier).unwrap();
        assert!(!it.breaks_rules());
        assert_eq!(e.faction.unit(&soldier).unwrap().cost.matter as f64, it.discount.min_matter.round());
        // More health raises the minimum, and the cost with it.
        let before_matter = e.faction.unit(&soldier).unwrap().cost.matter;
        let at = row_value(&e, "HEALTH");
        e.left_down(at);
        e.hover(Some((at.0 + 60, at.1)));
        e.left_up((at.0 + 60, at.1));
        assert!(e.faction.unit(&soldier).unwrap().cost.matter > before_matter);
        assert!(!e.report.item(Kind::Unit, &soldier).unwrap().breaks_rules());
        assert!(e.report.team > before);
        { let at = top_button(&e, Top::Play); click(&mut e, at); }
        let (setup, me) = e.start.take().expect("a match");
        assert!(matches!(setup.teams[me as usize - 1], Team::Own(_)));
        assert_eq!(setup.bots[2 - me as usize], BOT, "against the bot");
        setup.start().expect("the match starts");
        // Saved on PLAY, and read back the same.
        let file = e.file.clone().unwrap();
        let back = Faction::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(back.to_toml(), e.faction.to_toml());
        // Opened again next time.
        let again = Editor::open_last(&replays, Mode::FreeDesign);
        assert_eq!(again.faction.to_toml(), e.faction.to_toml());
    }

    /// The socket mode and free design are two modes, though they save in one folder: each lists
    /// only its own teams, opens on the last of its own, and says which it is (Henry,
    /// 2026-12-26: "different modes, separated from one another", "very explicit everywhere").
    #[test]
    fn sockets_and_free_design_each_list_only_their_own() {
        let replays = temp_dir("modes");
        // With nothing saved: an empty template, and the least team.
        let mut s = Editor::open_last(&replays, Mode::Sockets);
        let mut f = Editor::open_last(&replays, Mode::FreeDesign);
        assert_eq!((s.mode(), s.sockets()), (Mode::Sockets, true));
        assert_eq!((f.mode(), f.sockets()), (Mode::FreeDesign, false));
        // One saved in each, the free design last.
        s.open(&Source::Example(0));
        assert!(s.save());
        f.open(&Source::CopyOf(TestFaction::Zerg));
        assert!(f.save());
        let (sockets, free) = (s.file.clone().unwrap(), f.file.clone().unwrap());
        assert_eq!(sockets.parent(), free.parent());
        for (mode, mine, others) in [(Mode::Sockets, &sockets, &free), (Mode::FreeDesign, &free, &sockets)] {
            let e = Editor::open_last(&replays, mode);
            assert_eq!(e.mode(), mode);
            assert_eq!(e.file.as_ref(), Some(mine));
            let list = e.open_list();
            assert!(list.iter().any(|(_, s)| *s == Source::File(mine.clone())), "{list:?}");
            assert!(!list.iter().any(|(_, s)| *s == Source::File(others.clone())), "{list:?}");
            // And only its own ways to begin. The test factions say what they are.
            for (label, src) in &list {
                match src {
                    Source::Base(_) | Source::Example(_) => assert_eq!(mode, Mode::Sockets, "{label}"),
                    Source::New => assert_eq!(mode, Mode::FreeDesign, "{label}"),
                    Source::CopyOf(_) => assert!(mode == Mode::FreeDesign && label.ends_with("(TEST FACTION)"), "{label}"),
                    Source::File(_) => {}
                }
            }
            assert!(e.top_buttons().iter().any(|(t, _, label)| *t == Top::Enemy && label.contains("TEST")));
        }
    }

    /// A team saved before every unit had to walk or fly (Henry, 2026-12-18, his One gate
    /// worker at speed 0 with WALK unticked): opened walking at the least speed, and not
    /// saved; the Siege Tank in Siege Mode still stands still.
    #[test]
    fn a_team_saved_with_a_unit_that_stands_still_opens_with_it_walking() {
        use autorts_sim::data::Movement;
        let replays = temp_dir("stands-still");
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        e.open(&Source::CopyOf(TestFaction::Terran));
        for u in e.faction.units.iter_mut().filter(|u| u.id == "scv" || u.id == "marine") {
            (u.speed, u.movement) = (if u.id == "scv" { 0.0 } else { 0.1 }, if u.id == "scv" { vec![] } else { vec![Movement::Walk] });
        }
        e.dirty = true;
        assert!(e.save());
        let file = e.file.clone().unwrap();
        e.open(&Source::File(file.clone()));
        let scv = e.faction.unit("scv").unwrap();
        assert_eq!((scv.speed, scv.movement.clone()), (autorts_sim::data::MIN_SPEED, vec![Movement::Walk]));
        assert_eq!(e.faction.unit("marine").unwrap().speed, autorts_sim::data::MIN_SPEED);
        let sieged = e.faction.unit("siege_tank_sieged").unwrap();
        assert_eq!((sieged.speed, sieged.movement.is_empty()), (0.0, true));
        assert!(e.dirty, "not saved");
        // Saved the same way it's opened from now on.
        e.save();
        let mut again = Faction::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(!again.keep_units_moving());
    }

    #[test]
    fn abilities_research_and_deleting() {
        let replays = temp_dir("abilities");
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        // Its stats edited on this screen, with SHOW ALL STATS on.
        e.all_stats = true;
        e.open(&Source::New);
        e.message = None;
        { let at = top_button(&e, Top::AddUnit); click(&mut e, at); }
        let Sel::Node(Node::Unit(u)) = e.sel.clone() else { panic!() };
        // + ABILITY opens the list; HEAL gives mana too.
        let label_rows: Vec<String> = e.row_rects().into_iter().map(|(r, _)| fields::act_label(match &r.field {
            Field::Button(a) => a,
            _ => return String::new(),
        })).collect();
        assert!(label_rows.contains(&"+ ABILITY".to_string()), "{label_rows:?}");
        let (row, rect) = e.row_rects().into_iter().find(|(r, _)| r.field == Field::Button(Act::ChooseAbility)).unwrap();
        click(&mut e, center(Editor::value_rect(&row, rect)));
        let items = e.popup_items(&e.popup);
        let heal = items.iter().find(|(l, _)| l == "HEAL").unwrap().1;
        click(&mut e, center(heal));
        let unit = e.faction.unit(&u).unwrap();
        assert!(unit.abilities.iter().any(|a| matches!(a, autorts_sim::data::Ability::Heal { .. })));
        assert!(unit.mana.is_some());
        // Research on the base, wired to the unit.
        { let at = center(e.rect_of(&Node::Building("base".into())).unwrap()); click(&mut e, at); }
        let (row, rect) = e.row_rects().into_iter().find(|(r, _)| r.field == Field::Button(Act::AddResearch)).unwrap();
        click(&mut e, center(Editor::value_rect(&row, rect)));
        let Sel::Node(Node::Research(rid)) = e.sel.clone() else { panic!("{:?}", e.sel) };
        let from = e.port(&Node::Research(rid.clone())).unwrap();
        let to = center(e.rect_of(&Node::Unit(u.clone())).unwrap());
        e.left_down(from);
        e.hover(Some(to));
        e.left_up(to);
        assert!(e.report.item(Kind::Research, &rid).unwrap().touched.contains(&u));
        // Deleting the unit takes its wires.
        { let at = center(e.rect_of(&Node::Unit(u.clone())).unwrap()); click(&mut e, at); }
        e.key(Key::Delete);
        assert!(e.faction.unit(&u).is_none());
        assert!(edit::wires(&e.faction).iter().all(|w| w.to != Node::Unit(u.clone())));
    }

    #[test]
    fn undo_and_redo_go_a_whole_click_or_drag_at_a_time() {
        let replays = temp_dir("undo");
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        // Its stats edited on this screen, with SHOW ALL STATS on.
        e.all_stats = true;
        e.open(&Source::New);
        e.message = None;
        let start = e.faction.to_toml();
        { let at = top_button(&e, Top::AddUnit); click(&mut e, at); }
        let Sel::Node(Node::Unit(u)) = e.sel.clone() else { panic!() };
        let added = e.faction.to_toml();
        // One drag of a number is one step, however many values it went through.
        let at = row_value(&e, "HEALTH");
        e.left_down(at);
        for dx in [5, 10, 20, 30] {
            e.hover(Some((at.0 + dx, at.1)));
        }
        e.left_up((at.0 + 30, at.1));
        assert_eq!(e.faction.unit(&u).unwrap().health, 100.0);
        e.set_modifiers(false, true);
        e.key(Key::Letter('Z'));
        assert_eq!(e.faction.to_toml(), added);
        e.key(Key::Letter('Z'));
        assert_eq!(e.faction.to_toml(), start);
        e.key(Key::Letter('Y'));
        assert_eq!(e.faction.to_toml(), added);
    }

    /// Henry (2026-12-07): "we should make invalid states like this
    /// unrepresentable." Thousands of random edits through the panel's own
    /// rows, and the data check finds nothing out of range or against a rule:
    /// only wiring left half done can be a problem.
    #[test]
    fn panel_edits_cant_make_an_invalid_item() {
        let replays = temp_dir("fuzz");
        let mut rng = Rng::new(std::env::var("FUZZ_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(11));
        for src in [Source::CopyOf(TestFaction::Terran), Source::CopyOf(TestFaction::Zerg), Source::New, Source::Example(3), Source::Example(5)] {
            let mut e = Editor::open_last(&replays, Mode::Sockets);
            e.open(&src);
            // With an upgrade in it, whose size and placement follow along
            // (a template has its own).
            if !e.sockets() {
                let first = e.faction.buildings[0].id.clone();
                edit::add_upgrade(&mut e.faction, &first).unwrap();
                e.changed();
            }
            let fixed = templates::fixed(&e.faction);
            for step in 0..2500 {
                let mut nodes = e.nodes();
                nodes.extend(e.faction.buildings.iter().flat_map(|b| b.research.iter().map(|r| Node::Research(r.id.clone()))));
                let n = nodes[rng.below(nodes.len() as u64) as usize].clone();
                e.sel = Sel::Node(n.clone());
                let rows: Vec<Row> = e.rows().into_iter().filter(|r| !matches!(r.field, Field::Note | Field::Text { .. } | Field::Link { .. } | Field::Header { remove: None } | Field::Button(Act::AddResearch))).collect();
                if rows.is_empty() {
                    continue;
                }
                let row = rows[rng.below(rows.len() as u64) as usize].clone();
                let r = |rng: &mut Rng| rng.below(10_000) as f64 / 10_000.0;
                match row.field {
                    Field::Number { path, spec, .. } => {
                        let x = spec.min - 5.0 + r(&mut rng) * (spec.max - spec.min + 10.0);
                        e.set_number(&n, &path, spec, x);
                    }
                    Field::Choice { path, options, .. } => {
                        let o = options[rng.below(options.len() as u64) as usize].clone();
                        e.change(&n, |v| if o == "none" { fields::remove(v, &path) } else { fields::set(v, &path, Value::String(o)) });
                    }
                    Field::Toggle { path, on } => e.change(&n, |v| fields::set(v, &path, Value::Boolean(!on))),
                    Field::Member { path, member, .. } => e.change(&n, |v| fields::toggle_member(v, &path, &member)),
                    Field::Header { remove: Some(path) } => e.change(&n, |v| fields::remove(v, &path)),
                    Field::Button(Act::Push(path, x)) => e.change(&n, |v| fields::push(v, &path, x)),
                    Field::Button(Act::Put(path, x)) => e.change(&n, |v| fields::set(v, &path, x)),
                    Field::Button(Act::ChooseAbility) => {
                        let kind = edit::ABILITY_KINDS[rng.below(edit::ABILITY_KINDS.len() as u64) as usize].0;
                        e.add_ability(edit::node_id(&n), kind);
                    }
                    _ => {}
                }
                assert!(!e.message.as_ref().is_some_and(|(m, _)| m.starts_with("THAT CAN'T BE")), "{src:?} step {step}: {:?} on {n:?}: {:?}", row.label, e.message);
                if step % 50 == 49 {
                    let bad: Vec<String> = check_faction(&e.faction, &e.rules).into_iter().filter(|p| matches!(p.kind, ProblemKind::OutOfRange | ProblemKind::Rule)).map(|p| p.message).collect();
                    assert!(bad.is_empty(), "{src:?} by step {step}: {bad:?}");
                    // A template's wires, start counts and sockets stay, and
                    // nothing goes over its maximum.
                    if e.sockets() {
                        assert!(templates::fixed(&e.faction) == fixed, "{src:?} by step {step}");
                        assert_eq!(templates::over(&e.faction, &e.report), Vec::new(), "{src:?} by step {step}");
                    }
                }
            }
        }
    }

    /// Henry, 2026-12-19: "we should lock in the hero unit's cost for that level,
    /// and then probably open it up to be changed later". Hero survival hands a
    /// hero over free, so its price stays as it is: matter, energy, supply and
    /// build time, each of which would buy points for nothing. The army's copy of
    /// a hero is the one that opens up.
    #[test]
    fn a_price_the_campaign_holds_cant_be_changed() {
        use crate::campaign_screen::Campaign;
        use autorts_sim::campaign::level;
        let replays = temp_dir("held");
        let price = |e: &Editor| {
            let u = e.faction.unit("hero_1").unwrap();
            (u.cost, u.supply, u.build_time)
        };
        let hero = Node::Unit("hero_1".into());
        let mut e = Editor::campaign(Box::new(Campaign::trial(&replays, level("4.1").unwrap())));
        e.all_stats = true;
        e.select("hero_1");
        let was = price(&e);
        assert_eq!((was.0.matter, was.0.energy), (200, 50));
        // By hand: a click on any of them does nothing, and says so.
        for label in ["MATTER", "ENERGY", "SUPPLY", "BUILD TIME (S)"] {
            let at = row_value(&e, label);
            e.message = None;
            e.hover(Some(at));
            e.left_down(at);
            e.hover(Some((at.0 + 300, at.1)));
            e.left_up((at.0 + 300, at.1));
            assert_eq!(e.message.as_ref().map(|m| m.0.as_str()), Some("PRICE LOCKED"), "{label}");
            assert!(e.edit.is_none(), "{label}");
            assert_eq!(price(&e), was, "{label}");
        }
        // By making it worth more than its price can be the minimum for: health
        // dragged up a long way stops short, at its socket's maximum or at what
        // 200 matter is the minimum for, and the price is what it was.
        let at = row_value(&e, "HEALTH");
        e.hover(Some(at));
        e.left_down(at);
        e.hover(Some((at.0 + 30000, at.1)));
        e.left_up((at.0 + 30000, at.1));
        let it = e.item(&hero).unwrap();
        let health = e.faction.unit("hero_1").unwrap().health;
        assert!(health > 450.0 && it.points <= e.socket(&hero).unwrap().max.unwrap() + 0.01, "health {health}, {} points", it.points);
        assert!(it.discount.min_matter.round() <= 200.0, "{:?}", it.discount);
        assert_eq!(price(&e), was);
        assert!(e.problems.is_empty(), "{:?}", e.problems);
        // The army's copy of a hero is the one whose price is the player's to set.
        let mut picked = Campaign::trial(&replays, level("5").unwrap());
        picked.act(&crate::campaign_screen::CampaignAction::Pick("hero_1".into()));
        let mut e = Editor::campaign(Box::new(picked));
        e.all_stats = true;
        assert!(e.price_held(&hero, &[Seg::Key("supply".into())]), "a hero's is held for good");
        e.select("hero");
        let at = row_value(&e, "MATTER");
        click(&mut e, at);
        e.edit.as_mut().expect("the cost is typed").text = "300".into();
        e.key(Key::Enter);
        assert_eq!(e.faction.unit("hero").unwrap().cost.matter, 300);
    }

    /// Henry, 2026-12-08: socket mode. A template's sockets are filled in up to
    /// their maximums; its rectangles, wires and start counts stay; the team
    /// color and each unit's skin are chosen beside a preview.
    #[test]
    fn a_templates_sockets_are_filled_in_within_their_maximums() {
        let replays = temp_dir("sockets");
        // The examples: real teams, filled in.
        let mut e = Editor::open_last(&replays, Mode::Sockets);
        // Its stats edited on this screen, with SHOW ALL STATS on.
        e.all_stats = true;
        let list = e.open_list();
        assert!(list.iter().any(|(l, s)| l == "EXAMPLE: BROOD WAR TERRAN (FILLED IN)" && *s == Source::Example(2)), "{list:?}");
        e.open(&Source::Example(2));
        assert!(e.sockets());
        assert!(!e.top_buttons().iter().any(|b| b.0 == Top::AddUnit), "no new rectangles");
        let marine = Node::Unit("marine".into());
        let max = e.socket(&marine).unwrap().max.unwrap();
        e.select("marine");
        // Dragging health up a long way stops at the socket's maximum.
        let at = row_value(&e, "HEALTH");
        e.hover(Some(at));
        e.left_down(at);
        e.hover(Some((at.0 + 3000, at.1)));
        e.left_up((at.0 + 3000, at.1));
        let pts = e.item(&marine).unwrap().points;
        let health = e.faction.unit("marine").unwrap().health;
        assert!(pts <= max + 0.01 && pts > max - 3.0, "{pts} of {max}, health {health}");
        assert!(health > 50.0);
        assert!(e.message.as_ref().unwrap().0.contains("MAXIMUM"), "{:?}", e.message);
        // So does a typed number.
        let at = row_value(&e, "DAMAGE");
        click(&mut e, at);
        e.edit.as_mut().unwrap().text = "500".into();
        e.key(Key::Enter);
        assert!(e.item(&marine).unwrap().points <= max + 0.01);
        assert!(e.faction.unit("marine").unwrap().attacks[0].damage < 500.0);
        // An ability that carries a wire has no X; gathering carries none
        // (Henry, 2026-12-18), so it has one, and gathering inside is a
        // toggle of the SCV's own; deleting is refused; and no wire can be
        // drawn.
        e.select("scv");
        let rows = e.rows();
        assert!(rows.iter().any(|r| r.label.starts_with("BUILD:") && r.field == Field::Header { remove: None }), "building stays");
        let gathers: Vec<&Row> = rows.iter().filter(|r| r.label.starts_with("GATHER:")).collect();
        assert!(gathers.len() == 2 && gathers.iter().all(|r| matches!(r.field, Field::Header { remove: Some(_) })), "gathering can go");
        let inside = |e: &Editor| e.rows().into_iter().filter_map(|r| match r.field { Field::Toggle { on, .. } if r.label == "GATHERS INSIDE" => Some(on), _ => None }).collect::<Vec<_>>();
        assert_eq!(inside(&e), vec![false, true], "matter at the patch, energy inside");
        let at = e.row_rects().into_iter().filter(|(r, _)| r.label == "GATHERS INSIDE").last().map(|(r, rect)| center(Editor::value_rect(&r, rect))).unwrap();
        click(&mut e, at);
        assert_eq!(inside(&e), vec![false, false]);
        click(&mut e, at);
        assert_eq!(inside(&e), vec![false, true]);
        assert!(rows.iter().any(|r| r.label == "IN PLAY AT START: 4"));
        // Delete empties a socket, but not one something filled needs.
        e.key(Key::Delete);
        assert!(!e.is_empty(&Node::Unit("scv".into())));
        assert!(e.message.as_ref().unwrap().0.contains("EMPTY THAT FIRST"), "{:?}", e.message);
        let wires = e.wires.clone();
        let from = e.port(&Node::Unit("scv".into())).unwrap();
        let to = e.rect_of(&marine).map(center).unwrap();
        e.hover(Some(from));
        e.left_down(from);
        e.hover(Some(to));
        e.left_up(to);
        assert_eq!(e.wires, wires);
        // The team color, and the marine's skin.
        { let p = top_button(&e, Top::Team(2)); click(&mut e, p); }
        assert_eq!(e.faction.faction.team_color.as_deref(), Some("teal"));
        // (Its colors are on its own screen.)
        e.select("marine");
        let open = center(e.open_rect());
        click(&mut e, open);
        assert_eq!(e.unit_open(), Some("marine"));
        let swatch = |e: &Editor, part: usize, i: usize| center(e.looks_rects().into_iter().find(|(l, _)| *l == unit_screen::Looks::Skin(part, i)).unwrap().1);
        let p = swatch(&e, 0, 4);
        click(&mut e, p);
        assert_eq!(e.faction.unit("marine").unwrap().skin.as_deref(), Some("steel"));
        // Its second color: jade, then jade again, back to as drawn, then jade.
        assert_eq!(colors::SKINS[6].0, "jade");
        for want in [Some("jade"), None, Some("jade")] {
            let p = swatch(&e, 1, 6);
            click(&mut e, p);
            assert_eq!(e.faction.unit("marine").unwrap().skin2.as_deref(), want);
        }
        // Back on the army-building screen, the preview's palette has them: the shell in steel,
        // the crystals and wings in jade, the team band in teal, each shaded as drawn.
        e.key(Key::Cancel);
        assert_eq!(e.unit_open(), None);
        use crate::sprites::{OWN_FIRST, Part, TEAM_FIRST};
        let (steel, jade) = (colors::SKINS[4].1, colors::SKINS[6].1);
        let pal = e.palette();
        let table = e.colours().form("beetle1", [Some(steel), Some(jade)]);
        for (k, shade) in colors::team_band(colors::TEAM[2].1).into_iter().enumerate() {
            assert_eq!(pal.rgb(table[TEAM_FIRST + k]), shade);
        }
        let set = SpriteSet::shared();
        let own = &set.palettes[set.units[set.unit_of("beetle1").unwrap()].palette];
        for (k, c) in own.colours.iter().enumerate() {
            let want = match c.part {
                Part::Fixed => c.rgb,
                Part::Main => colors::shade(steel, c.shade, own.top(Part::Main)),
                Part::Second => colors::shade(jade, c.shade, own.top(Part::Second)),
            };
            let got = pal.rgb(table[OWN_FIRST + k]);
            assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 12), "{:?} {k}: {got:?} for {want:?}", c.part);
        }
        // Saved and opened again, it's still the template's sockets, filled in.
        assert!(e.save());
        let file = e.file.clone().unwrap();
        let mut again = Editor::open_last(&replays, Mode::Sockets);
        again.open(&Source::File(file));
        assert!(again.sockets());
        assert_eq!(again.faction.unit("marine").unwrap().skin.as_deref(), Some("steel"));
        assert_eq!(again.faction.unit("marine").unwrap().skin2.as_deref(), Some("jade"));
        assert_eq!(again.faction.faction.team_color.as_deref(), Some("teal"));
        assert!(again.faction.unit("marine").unwrap().health > 50.0);
        // And it plays.
        again.play();
        assert!(again.start.is_some());
    }

    /// Every template opens with every rectangle placed and no problems.
    #[test]
    fn every_template_opens_clean() {
        let replays = temp_dir("templates");
        let mut e = Editor::open_last(&replays, Mode::Sockets);
        for i in 0..templates::EXAMPLES.len() {
            for src in [Source::Example(i), Source::Base(i)] {
                e.open(&src);
                assert!(e.sockets());
                if matches!(src, Source::Example(_)) {
                    assert!(e.problems.is_empty(), "{}: {:?}", e.faction.faction.name, e.problems);
                }
                assert!(e.nodes().iter().all(|n| e.rect_of(n).is_some()));
                assert!(templates::over(&e.faction, &e.report).is_empty());
                e.dirty = false;
            }
        }
    }

    /// Henry, 2026-12-08: "I want the default to be an empty slate ... have
    /// them as abstract bases". The screen opens on a base with every socket
    /// empty; an empty socket is out of the team until it's filled, and it can
    /// be filled once what it needs is.
    #[test]
    fn a_base_starts_empty_and_is_filled_in_socket_by_socket() {
        let replays = temp_dir("bases");
        let mut e = Editor::open_last(&replays, Mode::Sockets);
        // Henry, 2026-12-09: "the full faction-size sockets are a bit too
        // intimidating at first": a small one first.
        assert_eq!(e.faction.faction.name, "One gate");
        let list: Vec<String> = e.open_list().into_iter().map(|(l, _)| l).collect();
        assert_eq!(list[..3], ["NEW: ONE GATE (11 EMPTY SOCKETS)", "NEW: TWO TECHS (10 EMPTY SOCKETS)", "NEW: ADD-ONS (46 EMPTY SOCKETS)"]);
        let team = templates::playable(&e.faction);
        assert!(team.units.is_empty() && team.buildings.is_empty(), "nothing's in the team");
        assert!(templates::all_nodes(&e.faction).iter().all(|n| e.item(n).is_none()), "an empty socket shows no points");
        // Play wants what starts in play first.
        e.play();
        assert!(e.start.is_none());
        let fill = |e: &mut Editor, id: &str| {
            e.select(id);
            let at = center(e.fill_rect());
            click(e, at);
        };
        // A production building can't be filled before the worker that
        // builds it, nor the main building it requires.
        let prod = e.faction.buildings.iter().find(|b| b.name == "Production 1").unwrap().id.clone();
        fill(&mut e, &prod);
        assert!(e.is_empty(&Node::Building(prod.clone())));
        assert!(e.message.as_ref().unwrap().0.starts_with("FILL IN"), "{:?}", e.message);
        assert!(e.rows().iter().all(|r| matches!(r.field, Field::Link { .. } | Field::Header { .. })), "an empty socket shows only its wires");
        fill(&mut e, "hall");
        fill(&mut e, "worker");
        fill(&mut e, &prod);
        assert!(!e.is_empty(&Node::Building(prod.clone())));
        assert_eq!(templates::all_nodes(&e.faction).iter().filter(|n| e.item(n).is_some()).count(), 3);
        assert!(e.rows().iter().any(|r| matches!(&r.field, Field::Number { .. })), "a filled one has its fields");
        // Emptied again, it's out; the worker can't be emptied while the
        // production building it builds is filled.
        fill(&mut e, "worker");
        assert!(!e.is_empty(&Node::Unit("worker".into())));
        fill(&mut e, &prod);
        assert!(e.is_empty(&Node::Building(prod.clone())));
        // With the start filled, it plays: only what's filled.
        e.play();
        let (setup, me) = e.start.clone().unwrap();
        let team = setup.teams[me as usize - 1].load().unwrap();
        assert_eq!((team.units.len(), team.buildings.len()), (1, 1));
        // Saved and opened again, what's filled stays filled.
        let file = e.file.clone().unwrap();
        let mut again = Editor::open_last(&replays, Mode::Sockets);
        again.open(&Source::File(file));
        assert!(!again.is_empty(&Node::Unit("worker".into())) && again.is_empty(&Node::Building(prod)));
    }

    /// Henry, 2026-12-09: "It looks like you can just make the starting
    /// worker arbitrarily expensive and gather arbitrarily quickly", and
    /// "let's restrict anything with a significant attack from starting in
    /// play". A socket counts its starting copies, and what starts in play
    /// can't be made a fighter: a drag stops at the limit, and in free design a
    /// fighter put in play at the start is a problem.
    #[test]
    fn what_starts_in_play_counts_in_its_socket_and_cant_fight_much() {
        let replays = temp_dir("start-fights");
        let mut e = Editor::open_last(&replays, Mode::Sockets);
        // Its stats edited on this screen, with SHOW ALL STATS on.
        e.all_stats = true;
        e.open(&Source::Base(0));
        for id in ["hall", "worker"] {
            e.select(id);
            let at = center(e.fill_rect());
            click(&mut e, at);
        }
        let worker = Node::Unit("worker".into());
        let it = e.item(&worker).unwrap().clone();
        assert!(it.starting > 0.0 && (it.socket_points() - it.points - it.starting).abs() < 1e-9);
        assert!(it.socket_points() <= e.socket(&worker).unwrap().max.unwrap());
        e.select("worker");
        let at = row_value(&e, "DAMAGE");
        e.hover(Some(at));
        e.left_down(at);
        for step in 1..80 {
            e.hover(Some((at.0 + step * 10, at.1)));
        }
        e.left_up((at.0 + 800, at.1));
        let it = e.item(&worker).unwrap();
        assert!(it.combat.round() <= e.levers.start_combat_most, "{}", it.combat);
        assert!(e.faction.unit("worker").unwrap().attacks[0].damage > 5.0, "it got as far as it may");
        let said = e.message.clone().map(|(m, _)| m).unwrap_or_default();
        assert!(said.contains("CAN'T FIGHT MUCH"), "{said}");
        assert!(e.problems.is_empty(), "{:?}", e.problems);
        // Free design: a Marine put in play at the start is a problem.
        e.open(&Source::CopyOf(TestFaction::Terran));
        assert!(e.problems.is_empty(), "{:?}", e.problems);
        e.select("marine");
        let at = row_value(&e, "IN PLAY AT START");
        e.hover(Some(at));
        e.left_down(at);
        for step in 1..6 {
            e.hover(Some((at.0 + step * 10, at.1)));
        }
        e.left_up((at.0 + 50, at.1));
        assert!(e.faction.unit("marine").unwrap().start_count > 0);
        assert!(e.problems.iter().any(|p| p.starts_with("Marine starts in play")), "{:?}", e.problems);
    }

    /// Henry, 2026-12-09: "how did my worker get over the maximum? let's fix
    /// that bug." His Worker was at its maximum while its Node building was
    /// empty, so its energy gathering didn't count; filling the Node building
    /// brought it back, over the maximum. Points are now measured as if every
    /// socket were filled, so filling one never takes another over.
    #[test]
    fn filling_a_socket_never_takes_another_over_its_maximum() {
        let replays = temp_dir("fill-over");
        let mut e = Editor::open_last(&replays, Mode::Sockets);
        // Its stats edited on this screen, with SHOW ALL STATS on.
        e.all_stats = true;
        e.open(&Source::Base(0));
        for id in ["hall", "worker"] {
            e.select(id);
            let at = center(e.fill_rect());
            click(&mut e, at);
        }
        let worker = Node::Unit("worker".into());
        e.select("worker");
        let at = row_value(&e, "AMOUNT");
        e.hover(Some(at));
        e.left_down(at);
        for step in 1..200 {
            e.hover(Some((at.0 + step * 10, at.1)));
        }
        e.left_up((at.0 + 2000, at.1));
        let max = e.socket(&worker).unwrap().max.unwrap();
        let before = e.item(&worker).unwrap().socket_points();
        assert!(before > max - 5.0 && before <= max + 0.01, "at its maximum: {before} of {max}");
        for id in ["node_building", "supply_1", "production_1", "tech_1", "unit_1", "unit_2", "unit_3"] {
            e.select(id);
            let at = center(e.fill_rect());
            click(&mut e, at);
            let now = e.item(&worker).unwrap().socket_points();
            assert!(now <= max + 0.01, "after filling {id}: {now} of {max}");
        }
        assert!(e.sockets_over().is_empty(), "{:?}", e.sockets_over());
    }

    /// A team saved before melee range was fixed (Henry, 2026-12-09) gets it
    /// as it opens, so it isn't left with a problem.
    #[test]
    fn a_saved_team_with_a_long_melee_gets_melee_range() {
        let replays = temp_dir("melee-range");
        let mut f = TestFaction::Zerg.load();
        f.units.iter_mut().find(|u| u.id == "zergling").unwrap().attacks[0].range = 0.25;
        let path = replays.parent().unwrap().join("long_melee.toml");
        std::fs::write(&path, f.to_toml()).unwrap();
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        e.open(&Source::File(path));
        assert_eq!(e.faction.unit("zergling").unwrap().attacks[0].range, autorts_sim::data::MELEE_RANGE);
        assert!(e.problems.is_empty(), "{:?}", e.problems);
        assert!(e.message.clone().unwrap().0.contains("MELEE RANGE SET TO 0.5 ON 1 ATTACK"));
    }

    /// Henry, 2026-12-09: "some sort of bug happens when I fill in the 70
    /// cost worker and then drag left on its matter slot. "1 problem" show up
    /// and won't go away". A worker filled in alone builds nothing yet, which
    /// isn't a problem; and a cost dragged down stops at its minimum, even
    /// past 0 (at 0 it had counted as a free form, with no minimum).
    #[test]
    fn a_worker_alone_is_sound_and_its_cost_stops_at_its_minimum() {
        let replays = temp_dir("worker-cost");
        let mut e = Editor::open_last(&replays, Mode::Sockets);
        // Its stats edited on this screen, with SHOW ALL STATS on.
        e.all_stats = true;
        for b in 0..templates::BASES.len() {
            e.open(&Source::Base(b));
            for id in ["worker", "hall"] {
                e.select(id);
                let at = center(e.fill_rect());
                click(&mut e, at);
                assert!(!e.is_empty(&Node::Unit("worker".into())));
                assert!(e.problems.is_empty(), "{}: {:?}", e.faction.faction.name, e.problems);
                let before = e.faction.unit("worker").unwrap().cost.matter;
                let at = row_value(&e, "MATTER");
                e.hover(Some(at));
                e.left_down(at);
                for step in 1..40 {
                    e.hover(Some((at.0 - step * 10, at.1)));
                }
                e.left_up((at.0 - 400, at.1));
                let worker = e.faction.unit("worker").unwrap();
                assert!(worker.cost.matter > 0 && worker.cost.matter <= before, "{}: {} from {before}", e.faction.faction.name, worker.cost.matter);
                let item = e.item(&Node::Unit("worker".into())).expect("it keeps its points");
                assert!(item.points > 0.0 && !item.flags.iter().any(|f| matches!(f, Flag::Matter { .. })), "at its minimum: {:?}", item.flags);
                assert!(e.problems.is_empty(), "{}: {:?}", e.faction.faction.name, e.problems);
            }
        }
    }

    #[test]
    fn a_building_says_what_it_trains_and_who_builds_it() {
        let replays = temp_dir("links");
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        e.open(&Source::New);
        e.select("base");
        let links: Vec<(String, Node)> = e.rows().into_iter().filter_map(|r| match r.field {
            Field::Link { node, .. } => Some((r.label, node)),
            _ => None,
        }).collect();
        assert!(links.contains(&("TRAINS".into(), Node::Unit("worker".into()))), "{links:?}");
        assert!(links.contains(&("BUILT BY".into(), Node::Unit("worker".into()))), "{links:?}");
        // Clicking the worker there selects it.
        let (row, rect) = e.row_rects().into_iter().find(|(r, _)| r.label == "TRAINS").unwrap();
        { let at = center(Editor::value_rect(&row, rect)); click(&mut e, at); }
        assert_eq!(e.sel, Sel::Node(Node::Unit("worker".into())));
        assert!(e.rows().iter().any(|r| r.label == "TRAINED AT"));
    }

    /// Henry, 2026-12-07: "buildings can become other buildings by researching
    /// an upgrade, and unlike units, they keep their old things they could
    /// build when they upgrade."
    #[test]
    fn a_building_gets_an_upgrade_from_its_panel() {
        let replays = temp_dir("upgrade");
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        e.open(&Source::New);
        e.select("base");
        let (row, rect) = e.row_rects().into_iter().find(|(r, _)| r.field == Field::Button(Act::AddUpgrade)).unwrap();
        { let at = center(Editor::value_rect(&row, rect)); click(&mut e, at); }
        let Sel::Node(Node::Building(keep)) = e.sel.clone() else { panic!("{:?}", e.sel) };
        assert!(e.faction.building("base").unwrap().upgrades.contains(&keep));
        let rows = e.rows();
        let links: Vec<(String, Node)> = rows.iter().filter_map(|r| match &r.field {
            Field::Link { node, .. } => Some((r.label.clone(), node.clone())),
            _ => None,
        }).collect();
        assert!(links.contains(&("UPGRADED FROM".into(), Node::Building("base".into()))), "{links:?}");
        assert!(links.contains(&("TRAINS (AS BASE)".into(), Node::Unit("worker".into()))), "{links:?}");
        // Its size is the Base's, not its own to set; it trains, so it has slots.
        assert!(rows.iter().any(|r| r.label == "SIZE AND PLACE: AS BASE"));
        assert!(!rows.iter().any(|r| r.label.starts_with("WIDTH")));
        assert!(rows.iter().any(|r| matches!(&r.field, Field::Number { path, .. } if path == &vec![fields::key("production_slots")])));
        // It has points of its own, and the faction is sound and plays.
        assert!(e.item(&Node::Building(keep.clone())).is_some_and(|i| i.points > 0.0));
        assert!(e.problems.is_empty(), "{:?}", e.problems);
    }

    #[test]
    fn play_goes_to_a_match_and_comes_back_to_the_screen() {
        use crate::scene::Scene;
        let replays = temp_dir("play");
        let mut e = Editor::open_last(&replays, Mode::Sockets);
        e.open(&Source::Example(0));
        let mut scene = Scene::Editor(Box::new(e));
        scene.editor_mut().unwrap().play();
        assert!(scene.step(), "on to the match");
        assert!(matches!(scene, Scene::Try(..)));
        for _ in 0..24 {
            scene.step();
        }
        for _ in 0..3 {
            scene.key(Key::Cancel);
        }
        let mut back = false;
        for _ in 0..5 {
            back |= scene.step();
        }
        assert!(back && scene.editor_mut().is_some(), "back on the screen");
        // The match's replay was saved, with the faction in it.
        let replay = std::fs::read_dir(&replays).unwrap().filter_map(|e| e.ok()).find(|e| e.path().extension().is_some_and(|x| x == "replay")).unwrap().path();
        let r = autorts_bot::replay::Replay::load(replay.to_str().unwrap()).unwrap();
        assert!(r.setup.teams.iter().any(|t| matches!(t, Team::Own(_))));
    }

    #[test]
    fn terran_opens_with_every_rectangle_placed_and_wires_drawn() {
        let replays = temp_dir("terran");
        let mut e = Editor::open_last(&replays, Mode::FreeDesign);
        e.open(&Source::CopyOf(TestFaction::Terran));
        assert!(e.nodes().iter().all(|n| e.rect_of(n).is_some()));
        assert!(e.wires.iter().all(|w| e.wire_points(w).is_some()), "every wire has both ends");
        // (Between 300 and 375 until the lowest price came down by a fifth, 2026-12-20.)
        assert!(e.report.team_items > 240.0 && e.report.team_items < 300.0, "Terran, snapped: {}", e.report.team_items);
        // (Its four SCVs gather energy faster than the minimal kit's workers,
        // which is more than a free design may start with: draft 5 of the
        // points rules, 2026-12-12.)
        let under = |f: &Flag| f.breaks_rule() && !matches!(f, Flag::StartGathers { .. });
        assert!(e.report.items.iter().all(|i| !i.flags.iter().any(under)), "nothing under its minimum");
        let mut fb = Framebuffer::new();
        e.draw(&mut fb);
        // Clicking a wire selects it; a second click switches trains to required.
        let w = e.wires.iter().find(|w| w.kind == WireKind::Trains).unwrap().clone();
        let pts = e.wire_points(&w).unwrap();
        let mid = ((pts[1].0 + pts[2].0) / 2, (pts[1].1 + pts[2].1) / 2);
        if e.wire_at(mid) == Some(w.clone()) {
            click(&mut e, mid);
            assert_eq!(e.sel, Sel::Wire(w.clone()));
            click(&mut e, mid);
            assert!(matches!(&e.sel, Sel::Wire(x) if x.kind == WireKind::Requires));
        }
    }
}
