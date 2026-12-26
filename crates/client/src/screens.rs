//! The start screen, where the player chooses a mode (`mode::Mode`), and the test match's two
//! screens: its choices before it, and the notes after it.
//!
//! Like the match itself, these work in logical pixels and every button can be
//! "clicked" by a test.

use std::path::{Path, PathBuf};

use autorts_bot::matches::{Setup, Team};
use autorts_sim::game::MAPS;
use autorts_sim::rng::Rng;
use autorts_sim::test_factions::TestFaction;

use crate::files::shown;
use crate::font::{ADVANCE, text, text_scaled, text_width};
use crate::map_art::{self, Look};
use crate::mode::Mode;
use crate::palette::{self, Index};
use crate::play::{BOT, Play, Result_, Summary, map_title};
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Into one of the modes.
    Go(Mode),
    Quit,
}

/// The start screen: the game's four modes, and apart from them the test match.
pub struct Menu {
    /// Where replays and notes go.
    pub dir: PathBuf,
    pointer: Option<(i32, i32)>,
    /// Set when a mode is chosen.
    pub go: Option<Mode>,
    pub quit: bool,
}

/// The modes' buttons, in a row.
const MODE_W: i32 = 208;
const MODE_H: i32 = 84;
const MODE_GAP: i32 = 14;
const MODE_Y: i32 = 156;

impl Menu {
    pub fn new(dir: &Path) -> Menu {
        Menu { dir: dir.to_path_buf(), pointer: None, go: None, quit: false }
    }

    /// The buttons: what each does, where it is, its label, and whether it's the
    /// one chosen.
    pub fn buttons(&self) -> Vec<ScreenButton<MenuAction>> {
        let n = Mode::GAME.len() as i32;
        let x0 = (W - n * MODE_W - (n - 1) * MODE_GAP) / 2;
        let mut out: Vec<ScreenButton<MenuAction>> =
            Mode::GAME.into_iter().enumerate().map(|(i, m)| (MenuAction::Go(m), (x0 + i as i32 * (MODE_W + MODE_GAP), MODE_Y, MODE_W, MODE_H), m.title().into(), false)).collect();
        out.push((MenuAction::Go(Mode::TestMatch), (W / 2 - 70, 296, 140, 22), Mode::TestMatch.title().into(), false));
        out.push((MenuAction::Quit, (W / 2 - 70, 350, 140, 22), "QUIT".into(), false));
        out
    }

    /// What's in a mode, in a few words under its name.
    fn about(m: Mode) -> String {
        match m {
            Mode::Campaign => "ONE TEAM, LEVEL BY LEVEL".into(),
            Mode::Draft => format!("{} CARDS, ONE BATTLE", autorts_sim::cards::DRAFT.len()),
            Mode::Sockets => "A TEMPLATE TO FILL IN".into(),
            Mode::FreeDesign => "A TEAM OF ANY SHAPE".into(),
            Mode::TestMatch => "FOR TESTING ONLY: TERRAN, ZERG".into(),
        }
    }

    pub fn act(&mut self, a: &MenuAction) {
        match a {
            MenuAction::Go(m) => self.go = Some(*m),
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

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::PANEL);
        let title = "AUTO-RTS";
        text_scaled(fb, (W - 4 * text_width(title)) / 2, 60, title, palette::WHITE, 4);
        centered(fb, 104, &format!("PLAYTEST BUILD {}", crate::BUILD.to_uppercase()), palette::TEXT_DIM);
        for (a, r, label, chosen) in self.buttons() {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            match a {
                MenuAction::Go(m) if Mode::GAME.contains(&m) => {
                    let (x, y, w, _) = r;
                    button(fb, r, "", chosen, hover);
                    text_scaled(fb, x + (w - 2 * text_width(&label)) / 2, y + 26, &label, palette::WHITE, 2);
                    let about = Menu::about(m);
                    text(fb, x + (w - text_width(&about)) / 2, y + 54, &about, palette::TEXT_DIM);
                }
                _ => button(fb, r, &label, chosen, hover),
            }
        }
        centered(fb, 282, &Menu::about(Mode::TestMatch), palette::TEXT_DIM);
        let keys = format!("SPACE: PAUSE    - +: SPEED    TAB: ENEMY UNITS SEEN    ARROWS: SCROLL    ESC: CANCEL    ESC ESC: LEAVE    {FULLSCREEN_KEYS}: FULLSCREEN");
        centered(fb, 478, &keys, palette::TEXT_DIM);
        centered(fb, 496, &format!("REPLAYS AND NOTES: {}", shown(&self.dir)), palette::TEXT_DIM);
    }
}

// ---- The test match's screen ----

/// What a button on the test match's screen does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestAction {
    /// The player's test faction, or one at random.
    Faction(Option<TestFaction>),
    EnemyFaction(Option<TestFaction>),
    /// The map: one of the game's, by name, or one of them at random.
    Map(Option<&'static str>),
    /// How the map is drawn (`map_art::Look`): each in its own tileset, all in one, or as flat
    /// tiles. Only in test matches: every other mode's are drawn as they are.
    Terrain(Look),
    Start,
    /// Back to the start screen.
    Back,
}

/// The choices for a test match, kept from one to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestChoices {
    pub faction: Option<TestFaction>,
    pub enemy_faction: Option<TestFaction>,
    /// One of the game's maps (`autorts_sim::game::MAPS`), or any of them.
    pub map: Option<&'static str>,
    pub look: Look,
}

impl Default for TestChoices {
    fn default() -> TestChoices {
        TestChoices { faction: Some(TestFaction::Terran), enemy_faction: None, map: None, look: map_art::look() }
    }
}

impl TestChoices {
    /// The match these choices make: whatever's left to chance, and the start,
    /// drawn from `seed`. Returns the setup and the player's number.
    pub fn setup(&self, seed: u64) -> (Setup, u8) {
        let mut rng = Rng::new(seed);
        let mut pick = |c: Option<TestFaction>| Team::Test(c.unwrap_or(TestFaction::ALL[rng.below(2) as usize]));
        let faction = pick(self.faction);
        let enemy = pick(self.enemy_faction);
        let me = 1 + rng.below(2) as u8;
        let map = self.map.unwrap_or_else(|| MAPS[rng.below(MAPS.len() as u64) as usize].0);
        (Play::on_map(Play::setup(faction, me, enemy, BOT, seed), map), me)
    }
}

/// **For testing only**: a match between the two test factions, Terran and Zerg, on a map
/// chosen (`Mode::TestMatch`).
pub struct TestSetup {
    pub choices: TestChoices,
    /// Where replays and notes go.
    pub dir: PathBuf,
    pointer: Option<(i32, i32)>,
    /// Set when Start is pressed: the match to play, and the player's number.
    pub start: Option<(Setup, u8)>,
    pub back: bool,
}

/// The rows: their names, then their buttons, in the middle as the longest one (the maps) is.
const ROW_X: i32 = 222;
const BTN_X: i32 = 314;

impl TestSetup {
    pub fn new(dir: &Path, choices: TestChoices) -> TestSetup {
        TestSetup { choices, dir: dir.to_path_buf(), pointer: None, start: None, back: false }
    }

    /// The buttons: what each does, where it is, its label, and whether it's the
    /// one chosen.
    pub fn buttons(&self) -> Vec<ScreenButton<TestAction>> {
        let c = &self.choices;
        let mut out = Vec::new();
        for (i, f) in TestFaction::ALL.into_iter().map(Some).chain([None]).enumerate() {
            let name = f.map_or("RANDOM".to_string(), |f| f.name().to_uppercase());
            let x = BTN_X + i as i32 * 96;
            out.push((TestAction::Faction(f), (x, 160, 88, 20), name.clone(), c.faction == f));
            out.push((TestAction::EnemyFaction(f), (x, 190, 88, 20), name, c.enemy_faction == f));
        }
        // The maps: any of them, then each by name, every button as wide as its
        // name needs.
        let mut x = BTN_X;
        for map in std::iter::once(None).chain(MAPS.iter().map(|m| Some(m.0))) {
            let label = map.map_or("RANDOM".to_string(), map_title);
            let w = text_width(&label) + 10;
            out.push((TestAction::Map(map), (x, 220, w, 20), label, c.map == map));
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
            out.push((TestAction::Terrain(look), (x, 250, w, 20), label, c.look == look));
            x += w + 5;
        }
        out.push((TestAction::Start, (W / 2 - 150, 328, 140, 28), "START (ENTER)".into(), false));
        out.push((TestAction::Back, (W / 2 + 10, 328, 140, 28), "BACK (ESC)".into(), false));
        out
    }

    pub fn act(&mut self, a: &TestAction) {
        match a {
            TestAction::Faction(f) => self.choices.faction = *f,
            TestAction::EnemyFaction(f) => self.choices.enemy_faction = *f,
            TestAction::Map(m) => self.choices.map = *m,
            TestAction::Terrain(l) => self.choices.look = *l,
            TestAction::Start => self.start = Some(self.choices.setup(clock_seed())),
            TestAction::Back => self.back = true,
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

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::PANEL);
        let title = Mode::TestMatch.title();
        text_scaled(fb, (W - 3 * text_width(title)) / 2, 60, title, palette::WHITE, 3);
        centered(fb, 96, &Menu::about(Mode::TestMatch), palette::TEXT_DIM);
        text(fb, ROW_X, 167, "YOU PLAY", palette::WHITE);
        text(fb, ROW_X, 197, "AGAINST", palette::WHITE);
        text(fb, ROW_X, 227, "MAP", palette::WHITE);
        text(fb, ROW_X, 257, "TERRAIN", palette::WHITE);
        for (_, r, label, chosen) in self.buttons() {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            button(fb, r, &label, chosen, hover);
        }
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

/// Where the player goes after the notes: another test match, or out.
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
