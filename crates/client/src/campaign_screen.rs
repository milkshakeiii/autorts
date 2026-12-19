//! The campaign screen: the levels in order, which are won, which is next, and
//! the way to the player's team and into a level.
//!
//! What's won and the team as the player has made it are kept in two files in a
//! `campaign` folder beside the replays: `progress.toml` and `team.toml`. The
//! team is opened in the army-building screen, where the sockets no level has
//! opened yet stay locked.
//!
//! The screen's text is names and numbers (Henry: "icons and numbers", a couple
//! of words at most, no sentences).

use std::path::{Path, PathBuf};

use autorts_sim::campaign::{self, Genre, Level, Progress, levels};
use autorts_sim::data::Faction;

use crate::font::{text, text_scaled, text_width};
use crate::palette::{self, Index};
use crate::play::{HUMAN_BOT, Play, Result_};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::screens::{ScreenButton, button, clock_seed, inside};

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;

/// The list of levels: where it starts, and a row's height and width.
const LIST_X: i32 = 150;
const LIST_Y: i32 = 86;
const ROW_H: i32 = 24;
const ROW_W: i32 = 400;
/// The chosen level's panel.
const SIDE_X: i32 = 600;

/// What a button on the campaign screen does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CampaignAction {
    /// Chooses a level, by its place in the list.
    Level(usize),
    Play,
    /// The army-building screen, with the campaign's team.
    Team,
    Back,
}

pub struct Campaign {
    /// Where replays go: the start screen's folder. The campaign's own is beside it.
    pub dir: PathBuf,
    pub progress: Progress,
    pub team: Faction,
    /// The level chosen, by its place in the list.
    pub chosen: usize,
    pointer: Option<(i32, i32)>,
    /// Set by PLAY, TEAM and BACK.
    pub play: bool,
    pub edit: bool,
    pub back: bool,
    /// What the last thing done left to say: how a level ended, what it opened, what's
    /// still to fill in.
    pub note: Option<String>,
    /// A level being tried from the command line: winning it changes nothing saved.
    pub trial: bool,
}

/// The folder the campaign's files are in: `campaign`, beside the replays folder.
pub fn campaign_dir(replays: &Path) -> PathBuf {
    replays.parent().map_or_else(|| PathBuf::from("campaign"), |p| p.join("campaign"))
}

pub fn team_file(replays: &Path) -> PathBuf {
    campaign_dir(replays).join("team.toml")
}

fn genre_word(g: Genre) -> &'static str {
    match g {
        Genre::Match => "MATCH",
        Genre::Towers => "TOWERS",
        Genre::Hero => "HERO",
        Genre::Fliers => "FLIERS",
        Genre::Lanes => "LANES",
    }
}

impl Campaign {
    /// The campaign as it was left: what's won, and the team, with the sockets of every
    /// level reached open. With nothing saved, the start.
    pub fn open(replays: &Path) -> Campaign {
        let dir = campaign_dir(replays);
        let progress = std::fs::read_to_string(dir.join("progress.toml")).map(|t| Progress::parse(&t)).unwrap_or_default();
        let saved = std::fs::read_to_string(dir.join("team.toml")).ok().and_then(|t| Faction::parse(&t).ok());
        let fresh = saved.is_none();
        let mut team = saved.unwrap_or_else(campaign::base_team);
        let opened = campaign::open_sockets(&mut team, &progress);
        let chosen = progress.next();
        let c = Campaign { dir: replays.to_path_buf(), progress, team, chosen, pointer: None, play: false, edit: false, back: false, note: None, trial: false };
        if fresh || !opened.is_empty() {
            c.save();
        }
        c
    }

    /// A campaign nothing of which is saved, with the team someone reaching a level
    /// would have: for trying a level by itself.
    pub fn trial(replays: &Path, level: &Level) -> Campaign {
        let mut progress = Progress::default();
        for l in levels().iter().take_while(|l| l.id != level.id) {
            progress.win(&l.id);
        }
        let chosen = levels().iter().position(|l| l.id == level.id).unwrap_or(0);
        Campaign { dir: replays.to_path_buf(), progress, team: campaign::sample_team(&level.id), chosen, pointer: None, play: false, edit: false, back: false, note: None, trial: true }
    }

    /// Saves what's won and the team. (Nothing is said if it can't: the screen has no
    /// place for it yet, and the next save tries again.)
    pub fn save(&self) {
        if self.trial {
            return;
        }
        let dir = campaign_dir(&self.dir);
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join("progress.toml"), self.progress.text());
            let _ = std::fs::write(dir.join("team.toml"), self.team.to_toml());
        }
    }

    pub fn level(&self) -> &'static Level {
        &levels()[self.chosen.min(levels().len() - 1)]
    }

    /// The sockets the chosen level needs filled in that aren't, by name.
    pub fn missing(&self) -> Vec<String> {
        let l = self.level();
        if l.team.is_some() { Vec::new() } else { campaign::missing(l, &self.team) }
    }

    /// Whether the chosen level can be played now.
    pub fn ready(&self) -> bool {
        self.progress.reached(self.chosen) && self.missing().is_empty()
    }

    /// The buttons: what each does, where it is, its label, and whether it's the one
    /// chosen.
    pub fn buttons(&self) -> Vec<ScreenButton<CampaignAction>> {
        let mut out = Vec::new();
        for (i, l) in levels().iter().enumerate() {
            out.push((CampaignAction::Level(i), (LIST_X, LIST_Y + i as i32 * ROW_H, ROW_W, ROW_H - 4), l.name.to_uppercase(), i == self.chosen));
        }
        out.push((CampaignAction::Play, (SIDE_X, H - 110, 120, 28), "PLAY".into(), false));
        out.push((CampaignAction::Team, (SIDE_X + 130, H - 110, 120, 28), "TEAM".into(), false));
        out.push((CampaignAction::Back, (SIDE_X, H - 72, 250, 22), "BACK".into(), false));
        out
    }

    pub fn act(&mut self, a: &CampaignAction) {
        match a {
            CampaignAction::Level(i) => {
                self.chosen = *i;
                self.note = None;
            }
            CampaignAction::Play => {
                let missing = self.missing();
                if !self.progress.reached(self.chosen) {
                    self.note = Some("LOCKED".into());
                } else if !missing.is_empty() {
                    self.note = Some(format!("EMPTY: {}", missing.join(", ").to_uppercase()));
                } else {
                    self.play = true;
                }
            }
            CampaignAction::Team => self.edit = true,
            CampaignAction::Back => self.back = true,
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

    /// The chosen level, set up to play.
    pub fn start(&mut self) -> Result<Play, String> {
        self.play = false;
        let level = self.level();
        let seed = clock_seed();
        let run = campaign::start(level, &self.team, seed)?;
        let bots = autorts_bot::campaign::bots(level, &run.game, HUMAN_BOT, seed)?;
        Ok(Play::level(run, bots.into()))
    }

    /// The chosen level is over: a win is counted, the next level's sockets open, and the
    /// next level is the one chosen.
    pub fn finished(&mut self, result: Option<Result_>) {
        let id = self.level().id.clone();
        match result {
            Some(Result_::Won) => {
                let news = self.progress.win(&id);
                let opened: Vec<String> = campaign::open_sockets(&mut self.team, &self.progress).iter().map(|id| campaign::socket_name(&self.team, id)).collect();
                self.save();
                self.note = Some(if opened.is_empty() { "WON".into() } else { format!("WON   NEW: {}", opened.join(", ").to_uppercase()) });
                if news {
                    self.chosen = self.progress.next();
                }
            }
            Some(Result_::Lost) => self.note = Some("LOST".into()),
            _ => self.note = None,
        }
    }

    /// The state of a level, for its row: WON, OPEN or LOCKED.
    fn state(&self, i: usize) -> (&'static str, Index) {
        if self.progress.has_won(&levels()[i].id) {
            ("WON", palette::BAR_WORK)
        } else if self.progress.reached(i) {
            ("OPEN", palette::WHITE)
        } else {
            ("LOCKED", palette::TEXT_DIM)
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::PANEL);
        let title = "BATTLEGRAM";
        text_scaled(fb, LIST_X - 90, 28, title, palette::WHITE, 3);
        let won = levels().iter().filter(|l| self.progress.has_won(&l.id)).count();
        text(fb, LIST_X - 90, 60, &format!("{won}/{}", levels().len()), palette::TEXT_DIM);
        // The levels, each world named once.
        let mut world = "";
        for (a, r, label, chosen) in self.buttons() {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            let CampaignAction::Level(i) = a else {
                let dim = a == CampaignAction::Play && !self.ready();
                button(fb, r, &label, false, hover && !dim);
                if dim {
                    let (x, y, w, h) = r;
                    fb.fill_rect(x + 1, y + 1, w - 2, h - 2, palette::PANEL_DARK);
                    text(fb, x + (w - text_width(&label)) / 2, y + (h - 7) / 2, &label, palette::TEXT_DIM);
                }
                continue;
            };
            let l = &levels()[i];
            let (x, y, w, h) = r;
            if l.world != world {
                world = &l.world;
                text(fb, LIST_X - 90, y + (h - 7) / 2, &l.world.to_uppercase(), palette::TEXT_DIM);
            }
            let (state, color) = self.state(i);
            let locked = state == "LOCKED";
            let bg = if chosen { palette::BAR_WORK } else if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK };
            fb.fill_rect(x, y, w, h, bg);
            fb.rect_outline(x, y, w, h, if chosen { palette::WHITE } else { palette::TEXT_DIM });
            let ink = if chosen { palette::BLACK } else if locked { palette::TEXT_DIM } else { palette::WHITE };
            let ty = y + (h - 7) / 2;
            text(fb, x + 8, ty, &l.id.to_uppercase(), ink);
            text(fb, x + 30, ty, &label, ink);
            text(fb, x + 230, ty, genre_word(l.genre), if chosen { palette::BLACK } else { palette::TEXT_DIM });
            text(fb, x + w - 8 - text_width(state), ty, state, if chosen { palette::BLACK } else { color });
        }
        // The chosen level.
        let l = self.level();
        let (x, mut y) = (SIDE_X, LIST_Y);
        text_scaled(fb, x, y, &l.name.to_uppercase(), palette::WHITE, 2);
        y += 24;
        text(fb, x, y, &format!("{}   {}", l.world.to_uppercase(), genre_word(l.genre)), palette::TEXT_DIM);
        y += 20;
        let mut list = |fb: &mut Framebuffer, head: &str, names: &[String], color: Index| {
            if names.is_empty() {
                return;
            }
            text(fb, x, y, head, palette::TEXT_DIM);
            y += 12;
            for n in names {
                text(fb, x + 10, y, &n.to_uppercase(), color);
                y += 11;
            }
            y += 8;
        };
        let opens: Vec<String> = l.opens.iter().map(|id| campaign::socket_name(&self.team, id)).collect();
        list(fb, "OPENS", &opens, palette::BAR_BUILD);
        if self.progress.reached(self.chosen) {
            list(fb, "EMPTY", &self.missing(), palette::HP_LOW);
        }
        if let Some(n) = &self.note {
            text(fb, SIDE_X, H - 130, n, palette::BAR_BUILD);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("autorts-campaign-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("replays")
    }

    fn click(c: &mut Campaign, a: CampaignAction) {
        let (_, (x, y, w, h), ..) = c.buttons().into_iter().find(|b| b.0 == a).unwrap_or_else(|| panic!("no button for {a:?}"));
        c.left_down((x + w / 2, y + h / 2));
    }

    #[test]
    fn a_new_campaign_starts_at_the_opening_with_every_socket_locked() {
        let d = dir("new");
        let c = Campaign::open(&d);
        assert_eq!((c.chosen, c.level().id.as_str()), (0, "p"));
        assert!(c.ready(), "the opening brings its own team");
        assert!(team_file(&d).exists(), "the team is saved from the start");
        assert!(autorts_sim::templates::sockets(&c.team).values().all(|s| s.locked && s.empty));
    }

    #[test]
    fn winning_a_level_opens_the_next_ones_sockets_and_is_remembered() {
        let d = dir("win");
        let mut c = Campaign::open(&d);
        c.finished(Some(Result_::Won));
        assert_eq!(c.note.as_deref(), Some("WON   NEW: WORKER, FIGHTER, HALL"));
        assert_eq!(c.level().id, "1", "the next level is chosen");
        // Its sockets are open, and empty: it can't be played yet.
        assert_eq!(c.missing(), ["Worker", "Hall", "Fighter"]);
        click(&mut c, CampaignAction::Play);
        assert!(!c.play);
        assert_eq!(c.note.as_deref(), Some("EMPTY: WORKER, HALL, FIGHTER"));
        // A level not reached is locked.
        click(&mut c, CampaignAction::Level(5));
        click(&mut c, CampaignAction::Play);
        assert_eq!((c.play, c.note.as_deref()), (false, Some("LOCKED")));
        // Opened again, it's where it was left.
        let again = Campaign::open(&d);
        assert!(again.progress.has_won("p") && again.chosen == 1);
        assert_eq!(again.missing(), ["Worker", "Hall", "Fighter"]);
    }

    #[test]
    fn a_lost_level_stays_the_one_to_play() {
        let d = dir("lost");
        let mut c = Campaign::open(&d);
        c.finished(Some(Result_::Lost));
        assert_eq!((c.chosen, c.note.as_deref()), (0, Some("LOST")));
        assert!(!c.progress.has_won("p"));
    }

    #[test]
    fn every_level_starts_from_the_screen_with_the_team_someone_reaching_it_would_have() {
        for l in levels() {
            let mut c = Campaign::trial(&dir("trial"), l);
            assert!(c.ready(), "level {}: {:?}", l.id, c.missing());
            click(&mut c, CampaignAction::Play);
            assert!(c.play);
            let mut p = c.start().unwrap_or_else(|e| panic!("level {}: {e}", l.id));
            assert_eq!(p.manual, l.manual(), "level {}", l.id);
            for _ in 0..48 {
                p.step();
            }
            assert_eq!(p.hud_text().is_some(), l.scripted(), "level {}: {:?}", l.id, p.hud_text());
            // A trial saves nothing.
            c.finished(Some(Result_::Won));
            assert!(!campaign_dir(&c.dir).exists());
        }
    }

    fn level_play(id: &str) -> Play {
        Campaign::trial(&dir("play"), campaign::level(id).unwrap()).start().unwrap()
    }

    /// Tower defense is played with the card: a tower chosen and placed is paid for and
    /// put up by a worker, with nobody playing the player's side.
    #[test]
    fn a_tower_placed_from_the_card_gets_built() {
        use crate::play::Action;
        let mut p = level_play("2");
        let button = p.card().into_iter().find(|b| b.label.starts_with("TOWER")).expect("a tower button");
        assert_eq!(button.blocked, None, "it can be afforded at the start");
        assert!(matches!(button.action, Action::Place(_)));
        p.act(&button.action);
        // Beside the hall, on the plateau.
        let cam = p.start_camera();
        let hall = autorts_sim::campaign::core(&p.game, 1);
        let at = (hall.x / autorts_sim::terrain::SUB - cam.x - 5 * 32, hall.y / autorts_sim::terrain::SUB - cam.y);
        p.left_down(at, cam);
        p.left_up(at, cam);
        assert_eq!((p.placing, p.message_text()), (None, None));
        for _ in 0..40 * 24 {
            p.step();
        }
        let towers = p.game.buildings.iter().filter(|b| b.owner == 1 && b.complete && p.game.building_kinds[b.kind].id == "tower").count();
        assert_eq!(towers, 1);
        assert_eq!(p.game.player(1).matter_milli / 1000, 400 - 135);
    }

    /// The hero is ordered by hand: a right click on the ground sends it there.
    #[test]
    fn the_hero_goes_where_its_sent() {
        let mut p = level_play("4");
        let hero = p.script.as_ref().unwrap().hero.unwrap();
        let was = p.game.world.unit(hero).unwrap().pos;
        let cam = p.start_camera();
        p.order_at((crate::view::VIEW_W / 2 + 160, crate::view::VIEW_H / 2), cam);
        for _ in 0..48 {
            p.step();
        }
        let now = p.game.world.unit(hero).unwrap().pos;
        assert!(now.x > was.x + 2 * autorts_sim::terrain::TILE, "{was:?} to {now:?}");
    }

    /// In the second hero level the hero's ability is on its card, and can't be used
    /// until its third level.
    #[test]
    fn the_heros_ability_waits_on_its_card_for_its_third_level() {
        let mut p = level_play("11");
        let frenzy = |p: &Play| p.card().into_iter().find(|b| b.label.starts_with("FRENZY")).expect("the ability's button");
        assert!(frenzy(&p).blocked.is_some());
        for _ in 0..80 * 24 {
            p.step();
            if p.script.as_ref().unwrap().hero_level >= 3 {
                break;
            }
        }
        assert!(p.script.as_ref().unwrap().hero_level >= 3);
        assert_eq!(frenzy(&p).blocked, None);
    }

    /// In the opening the projector trains what its buttons say, and the units walk at
    /// the other projector by themselves. However it goes, it's cut off as won.
    #[test]
    fn the_openings_units_are_trained_from_the_card_and_walk_off() {
        use crate::play::Action;
        let mut p = level_play("p");
        let train: Vec<Action> = p.card().into_iter().map(|b| b.action).filter(|a| matches!(a, Action::Train(..))).collect();
        assert_eq!(train.len(), 9, "the nine champions");
        assert!(!p.card().iter().any(|b| matches!(b.action, Action::Automate(_))), "there's no bot to hand the projector to");
        let home = autorts_sim::campaign::core(&p.game, 1);
        let (mut most, mut furthest) = (0, 0);
        for tick in 0..160 * 24 {
            // Everything it can make, again and again.
            if tick % 48 == 0 {
                for a in &train {
                    p.act(a);
                }
            }
            p.step();
            let mine: Vec<_> = p.game.world.units.iter().filter(|u| u.owner == 1).collect();
            most = most.max(mine.len());
            furthest = furthest.max(mine.iter().map(|u| u.pos.x - home.x).max().unwrap_or(0) / autorts_sim::terrain::TILE);
            if p.result.is_some() {
                break;
            }
        }
        assert!(most >= 12, "{most} units at once");
        assert!(furthest >= 20, "none got {furthest} tiles from home");
        assert_eq!(p.result, Some(Result_::Won));
    }

    #[test]
    fn the_levels_show_their_numbers_along_the_top() {
        let hud = |id: &str| {
            let mut c = Campaign::trial(&dir("hud"), campaign::level(id).unwrap());
            let mut p = c.start().unwrap();
            p.step();
            p.hud_text().unwrap()
        };
        assert_eq!(hud("2"), "WAVE 0/8   NEXT 0:15   LIVES 20");
        assert_eq!(hud("4"), "WAVE 0/8   NEXT 0:05   LEVEL 1   XP 0/22");
        assert_eq!(hud("7"), "WAVE 0/2   NEXT 0:45   GATE 0/5");
        assert_eq!(hud("p"), "WAVE 0   2:29");
        assert_eq!(hud("6"), "WAVE 0   NEXT 0:10");
    }
}
