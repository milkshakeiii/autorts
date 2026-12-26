//! The screens around a match: the start screen, where the player chooses a
//! faction and an opponent, and the notes screen after a match.
//!
//! Like the match itself, these work in logical pixels and every button can be
//! "clicked" by a test.

use std::path::{Path, PathBuf};

use autorts_bot::matches::Setup;
use autorts_sim::game::MAPS;
use autorts_sim::rng::Rng;

use crate::files::shown;
use crate::font::{ADVANCE, text, text_scaled, text_width};
use crate::map_art::{self, Look};
use crate::palette::{self, Index};
use crate::play::{NEWEST_BOT, Play, Result_, Summary, bot_title, map_title};
use crate::present::{FB_H, FB_W, Framebuffer};

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;

/// A rectangle: left, top, width, height.
type Rect = (i32, i32, i32, i32);

/// A button on a screen: what it does, where it is, its label, and whether it's
/// the one chosen.
pub type ScreenButton<A> = (A, Rect, String, bool);

pub fn inside((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

/// What switches between fullscreen and a window. (On a Mac F11 is the system's.)
pub const FULLSCREEN_KEYS: &str = if cfg!(target_os = "macos") { "CTRL+CMD+F" } else { "F11" };

/// Draws a button: a box with its label in the middle.
pub fn button(fb: &mut Framebuffer, r: (i32, i32, i32, i32), label: &str, chosen: bool, hover: bool) {
    let (x, y, w, h) = r;
    let bg = if chosen { palette::BAR_WORK } else if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK };
    fb.fill_rect(x, y, w, h, bg);
    fb.rect_outline(x, y, w, h, if chosen { palette::WHITE } else { palette::TEXT_DIM });
    text(fb, x + (w - text_width(label)) / 2, y + (h - 7) / 2, label, if chosen { palette::BLACK } else { palette::WHITE });
}

fn centered(fb: &mut Framebuffer, y: i32, s: &str, c: Index) {
    text(fb, (W - text_width(s)) / 2, y, s, c);
}

/// A seed from the clock, for the choices left to chance.
pub fn clock_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

// ---- The start screen ----

/// What a button on the start screen does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// The player's faction: 0 Terran, 1 Zerg, or chosen at random.
    Faction(Option<usize>),
    EnemyFaction(Option<usize>),
    EnemyBot(&'static str),
    /// The map: one of the game's, by name, or one of them at random.
    Map(Option<&'static str>),
    /// How the maps are drawn (`map_art::Look`): each in its own tileset, all in one, or
    /// as flat tiles.
    Terrain(Look),
    Start,
    /// The army-building screen.
    Factions,
    /// The campaign's screen.
    Campaign,
    /// The card draft.
    Cards,
    Quit,
}

/// The player's choices, kept from one match to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    pub faction: Option<usize>,
    pub enemy_faction: Option<usize>,
    pub enemy_bot: &'static str,
    /// One of the game's maps (`autorts_sim::game::MAPS`), or any of them.
    pub map: Option<&'static str>,
}

impl Default for Choices {
    fn default() -> Choices {
        Choices { faction: Some(0), enemy_faction: None, enemy_bot: NEWEST_BOT, map: None }
    }
}

impl Choices {
    /// The match these choices make: whatever's left to chance, and the start,
    /// drawn from `seed`. Returns the setup and the player's number.
    pub fn setup(&self, seed: u64) -> (Setup, u8) {
        let mut rng = Rng::new(seed);
        let mut pick = |c: Option<usize>| c.unwrap_or(rng.below(2) as usize);
        let faction = pick(self.faction);
        let enemy = pick(self.enemy_faction);
        let me = 1 + rng.below(2) as u8;
        let map = self.map.unwrap_or_else(|| MAPS[rng.below(MAPS.len() as u64) as usize].0);
        (Play::on_map(Play::setup(faction, me, enemy, self.enemy_bot, seed), map), me)
    }
}

pub struct Menu {
    pub choices: Choices,
    /// Where replays and notes go.
    pub dir: PathBuf,
    pointer: Option<(i32, i32)>,
    /// Set when Start is pressed: the match to play, and the player's number.
    pub start: Option<(Setup, u8)>,
    /// Set when the army-building screen is asked for.
    pub factions: bool,
    /// Set when the campaign is asked for.
    pub campaign: bool,
    /// Set when the card draft is asked for.
    pub cards: bool,
    pub quit: bool,
}

const ROW_X: i32 = 330;
const BTN_X: i32 = 430;

impl Menu {
    pub fn new(dir: &Path, choices: Choices) -> Menu {
        Menu { choices, dir: dir.to_path_buf(), pointer: None, start: None, factions: false, campaign: false, cards: false, quit: false }
    }

    /// The buttons: what each does, where it is, its label, and whether it's the
    /// one chosen.
    pub fn buttons(&self) -> Vec<ScreenButton<MenuAction>> {
        let c = &self.choices;
        let mut out = Vec::new();
        out.push((MenuAction::Campaign, (W / 2 - 150, 126, 145, 22), "CAMPAIGN".into(), false));
        out.push((MenuAction::Cards, (W / 2 + 5, 126, 145, 22), "CARD DRAFT".into(), false));
        let factions = [(Some(0), "TERRAN"), (Some(1), "ZERG"), (None, "RANDOM")];
        for (i, (f, name)) in factions.iter().enumerate() {
            out.push((MenuAction::Faction(*f), (BTN_X + i as i32 * 96, 160, 88, 20), name.to_string(), c.faction == *f));
            out.push((MenuAction::EnemyFaction(*f), (BTN_X + i as i32 * 96, 190, 88, 20), name.to_string(), c.enemy_faction == *f));
        }
        // The newest bot first.
        for (i, bot) in [NEWEST_BOT, "v4", "v3", "v2", "v1", "v0", "ref0"].into_iter().enumerate() {
            let label = if bot == "ref0" { "REFERENCE BOT 0 (EASIEST)".to_string() } else { bot_title(bot) };
            let w = if bot == "ref0" { 180 } else { 50 };
            out.push((MenuAction::EnemyBot(bot), (BTN_X + i as i32 * 56, 220, w, 20), label, c.enemy_bot == bot));
        }
        // The maps: any of them, then each by name, every button as wide as its
        // name needs.
        let mut x = BTN_X;
        for map in std::iter::once(None).chain(MAPS.iter().map(|m| Some(m.0))) {
            let label = map.map_or("RANDOM".to_string(), map_title);
            let w = text_width(&label) + 10;
            out.push((MenuAction::Map(map), (x, 250, w, 20), label, c.map == map));
            x += w + 5;
        }
        let mut x = BTN_X;
        for look in Look::ALL {
            let label = match look {
                Look::Own => "EACH MAP'S OWN".to_string(),
                Look::All(t) => t.name().to_uppercase(),
                Look::Plain => "PLAIN TILES".to_string(),
            };
            let w = text_width(&label) + 10;
            out.push((MenuAction::Terrain(look), (x, 280, w, 20), label, map_art::look() == look));
            x += w + 5;
        }
        out.push((MenuAction::Start, (W / 2 - 150, 328, 140, 28), "START (ENTER)".into(), false));
        out.push((MenuAction::Quit, (W / 2 + 10, 328, 140, 28), "QUIT".into(), false));
        out.push((MenuAction::Factions, (W / 2 - 150, 360, 300, 22), "ARMY BUILDING: DESIGN A FACTION".into(), false));
        out
    }

    pub fn act(&mut self, a: &MenuAction) {
        match a {
            MenuAction::Faction(f) => self.choices.faction = *f,
            MenuAction::EnemyFaction(f) => self.choices.enemy_faction = *f,
            MenuAction::EnemyBot(b) => self.choices.enemy_bot = b,
            MenuAction::Map(m) => self.choices.map = *m,
            MenuAction::Terrain(l) => map_art::set_look(*l),
            MenuAction::Start => self.start = Some(self.choices.setup(clock_seed())),
            MenuAction::Factions => self.factions = true,
            MenuAction::Campaign => self.campaign = true,
            MenuAction::Cards => self.cards = true,
            MenuAction::Quit => self.quit = true,
        }
    }

    pub fn hover(&mut self, p: Option<(i32, i32)>) {
        self.pointer = p;
    }

    pub fn left_down(&mut self, p: (i32, i32)) {
        if let Some((a, ..)) = self.buttons().into_iter().find(|b| inside(b.1, p)) {
            self.act(&a);
        }
    }

    pub fn enter(&mut self) {
        self.act(&MenuAction::Start);
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::PANEL);
        let title = "AUTO-RTS";
        text_scaled(fb, (W - 4 * text_width(title)) / 2, 60, title, palette::WHITE, 4);
        centered(fb, 104, &format!("PLAYTEST BUILD {}", crate::BUILD.to_uppercase()), palette::TEXT_DIM);
        text(fb, ROW_X, 167, "YOU PLAY", palette::WHITE);
        text(fb, ROW_X, 197, "AGAINST", palette::WHITE);
        text(fb, ROW_X, 227, "OPPONENT", palette::WHITE);
        text(fb, ROW_X, 257, "MAP", palette::WHITE);
        text(fb, ROW_X, 287, "TERRAIN", palette::WHITE);
        for (_, r, label, chosen) in self.buttons() {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            button(fb, r, &label, chosen, hover);
        }
        let keys = format!("SPACE PAUSES. - AND + CHANGE SPEED. TAB SHOWS THE ENEMY UNITS YOU'VE SEEN. {FULLSCREEN_KEYS} SWITCHES FULLSCREEN.");
        let lines = [
            "YOU PLACE BUILDINGS, QUEUE UNITS AND RESEARCH, AND CHOOSE WHAT WORKERS GATHER.",
            "THE BOT RUNS YOUR UNITS AS IT RUNS ITS OWN: THEY SCOUT, RAID, DEFEND, AND ATTACK WHEN THEY RECKON THEY'D WIN.",
            "A WORKER GOES TO SCOUT AT FIRST, THEN A FIGHTER. ANY UNIT'S SCOUT BUTTON SENDS ANOTHER. YOUR START IS LEFT TO CHANCE.",
            "",
            "ARROW KEYS OR THE SCREEN'S EDGES SCROLL. CLICK THE MINIMAP TO JUMP. EVERY BUTTON HAS A LETTER KEY.",
            &keys,
            "ESC CANCELS. WITH NOTHING TO CANCEL, ESC TWICE (OR LEAVE TWICE) ENDS THE MATCH.",
            "",
            "EVERY MATCH IS SAVED AS A REPLAY, WITH YOUR NOTES ON IT, IN:",
        ];
        for (i, l) in lines.iter().enumerate() {
            centered(fb, 398 + 12 * i as i32, l, palette::TEXT_DIM);
        }
        centered(fb, 398 + 12 * lines.len() as i32, &shown(&self.dir), palette::BAR_BUILD);
    }
}

// ---- The notes screen ----

/// What a button on the notes screen does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotesAction {
    /// How much fun it was, 1 to 5.
    Fun(u8),
    Again,
    Quit,
}

/// Where the player goes after the notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Again,
    Quit,
}

pub struct Notes {
    pub summary: Summary,
    pub fun: Option<u8>,
    pub text: String,
    /// Where the notes are saved, if there's anywhere to save them.
    pub path: Option<PathBuf>,
    pointer: Option<(i32, i32)>,
    pub next: Option<Next>,
    /// The window ticks shown, for the blinking cursor.
    ticks: u32,
}

const BOX: (i32, i32, i32, i32) = (40, 150, W - 80, 290);

impl Notes {
    /// Notes on a match, saved next to its replay in `dir`.
    pub fn new(summary: Summary, dir: &Path) -> Notes {
        let path = summary.name.as_ref().map(|n| dir.join(format!("{n}.notes.txt")));
        Notes { summary, fun: None, text: String::new(), path, pointer: None, next: None, ticks: 0 }
    }

    pub fn buttons(&self) -> Vec<ScreenButton<NotesAction>> {
        let mut out = Vec::new();
        for n in 1..=5u8 {
            out.push((NotesAction::Fun(n), (BTN_X + (n as i32 - 1) * 36, 94, 30, 20), n.to_string(), self.fun == Some(n)));
        }
        out.push((NotesAction::Again, (W / 2 - 190, 452, 180, 28), "SAVE AND PLAY AGAIN".into(), false));
        out.push((NotesAction::Quit, (W / 2 + 10, 452, 180, 28), "SAVE AND QUIT".into(), false));
        out
    }

    /// The notes file's contents.
    pub fn file_text(&self) -> String {
        let s = &self.summary;
        let result = match s.result {
            Result_::Won => "won",
            Result_::Lost => "lost",
            Result_::Left => "left the match",
        };
        let secs = s.ticks / 24;
        let mut out = String::from("Auto-RTS playtest notes\n");
        if let Some(n) = &s.name {
            out += &format!("Match: {n} (replay: {n}.replay)\n");
        }
        out += &format!("Played: {} from start {}, against {} ({})\n", s.faction, s.start, s.enemy_bot.to_lowercase(), s.enemy_faction);
        out += &format!("Map: {}\n", s.map);
        out += &format!("Result: {result} at {}:{:02}\n", secs / 60, secs % 60);
        out += &format!("Fun, 1 to 5: {}\n", self.fun.map_or("not given".to_string(), |f| f.to_string()));
        out += &format!("Build: {}\n\n", s.build);
        out += self.text.trim_end();
        out += "\n";
        out
    }

    /// Saves the notes, and says where, or why not.
    pub fn save(&self) -> Result<PathBuf, String> {
        let path = self.path.clone().ok_or("the replay couldn't be saved, so the notes can't be either")?;
        std::fs::write(&path, self.file_text()).map_err(|e| format!("can't write {}: {e}", path.display()))?;
        Ok(path)
    }

    pub fn act(&mut self, a: &NotesAction) {
        match a {
            NotesAction::Fun(n) => self.fun = Some(*n),
            NotesAction::Again | NotesAction::Quit => {
                let _ = self.save();
                self.next = Some(if *a == NotesAction::Again { Next::Again } else { Next::Quit });
            }
        }
    }

    pub fn hover(&mut self, p: Option<(i32, i32)>) {
        self.pointer = p;
    }

    pub fn left_down(&mut self, p: (i32, i32)) {
        if let Some((a, ..)) = self.buttons().into_iter().find(|b| inside(b.1, p)) {
            self.act(&a);
        }
    }

    /// Typed text. Control characters other than new lines are dropped.
    pub fn type_text(&mut self, s: &str) {
        for c in s.chars() {
            if c == '\n' || c == '\r' {
                self.text.push('\n');
            } else if !c.is_control() {
                self.text.push(c);
            }
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    pub fn step(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
    }

    /// The text, wrapped to the box.
    fn wrapped(&self) -> Vec<String> {
        let per_line = ((BOX.2 - 12) / ADVANCE) as usize;
        let mut out = Vec::new();
        for para in self.text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let mut word = word.to_string();
                // A word too long for a line is broken.
                while word.chars().count() > per_line {
                    if !line.is_empty() {
                        out.push(std::mem::take(&mut line));
                    }
                    out.push(word.chars().take(per_line).collect());
                    word = word.chars().skip(per_line).collect();
                }
                let len = line.chars().count();
                if len > 0 && len + 1 + word.chars().count() > per_line {
                    out.push(std::mem::take(&mut line));
                } else if len > 0 {
                    line.push(' ');
                }
                line += &word;
            }
            out.push(line);
        }
        out
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::PANEL);
        let line = self.summary.line();
        text_scaled(fb, (W - 2 * text_width(&line)) / 2, 40, &line, palette::WHITE, 2);
        let ask = "HOW MUCH FUN WAS IT? (1 NOT AT ALL, 5 A LOT)";
        text(fb, BTN_X - 14 - text_width(ask), 101, ask, palette::WHITE);
        for (_, r, label, chosen) in self.buttons() {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            button(fb, r, &label, chosen, hover);
        }
        text(fb, BOX.0, BOX.1 - 14, "NOTES: WHAT WAS FUN, WHAT WASN'T, WHAT YOU WANTED TO DO BUT COULDN'T. JUST TYPE.", palette::WHITE);
        let (x, y, w, h) = BOX;
        fb.fill_rect(x, y, w, h, palette::PANEL_DARK);
        fb.rect_outline(x, y, w, h, palette::TEXT_DIM);
        // The last lines that fit, so what's being typed is always in view.
        let lines = self.wrapped();
        let fit = ((h - 12) / 10) as usize;
        let first = lines.len().saturating_sub(fit);
        for (i, l) in lines[first..].iter().enumerate() {
            text(fb, x + 6, y + 6 + 10 * i as i32, l, palette::WHITE);
        }
        if (self.ticks / 12).is_multiple_of(2) {
            let last = lines.last().map_or(0, |l| text_width(l) + 1);
            let row = (lines.len() - first).max(1) as i32 - 1;
            fb.fill_rect(x + 6 + last + 1, y + 5 + 10 * row, 2, 9, palette::BAR_BUILD);
        }
        let saved = match &self.path {
            Some(p) => format!("SAVED NEXT TO THE REPLAY AS {}", shown(p)),
            None => "THE REPLAY COULDN'T BE SAVED, SO NEITHER CAN THE NOTES".into(),
        };
        centered(fb, 492, &saved, palette::TEXT_DIM);
    }
}
