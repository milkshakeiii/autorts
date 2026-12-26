//! Auto-RTS.
//!
//! `autorts` opens the start screen, where the player chooses a mode (`autorts_client::mode`
//! lists them); each match's replay but a campaign level's goes in a `replays` folder beside
//! the program. Options:
//! - `FILE` or `--replay FILE`: watch a replay (a file can be dropped on the
//!   program for this). It also takes a bot match's setup line, such as a stalled
//!   match that `tools match` saved.
//! - `--movement`: show stage 2's movement demo instead.
//! - `--test-match terran` or `--test-match zerg`: go straight into a test match as that test
//!   faction; `--test-match choose`: the screen that sets one up.
//! - `--watch`: watch the bot play itself with the two test factions, Terran against
//!   Zerg, instead. `--seed N`
//!   picks which match.
//! - `--economy`: stage 3's economy demo (two scripted openings) instead.
//! - `--fight N`: show stage 4's fight N (1 to 6) instead.
//! - `--dinosaurs`: a fight drawn as the dinosaurs instead: ostriches against raptors and
//!   pterosaurs.
//! - `--fog`: show the game as player 1 sees it, under fog of war.
//! - `--cards WHAT`: cards to look at, side by side: `palettes` for every palette on a few
//!   creatures, or cards by name, `creature:palette:rarity` with commas between
//!   (`toad:wild:common,raptor:fiery:rare`).
//! - `--draft`: the card draft: a worker, twelve cards, a battle. `--draft-at anatomy|worker|
//!   pick|pick:N|buildings|deck` is one of its screens, saving nothing and the same every time for a
//!   `--seed`, with `--click X,Y` and `--hover X,Y` acting on it.
//! - `--campaign`: the campaign, where it was left: the card of the level it's at.
//! - `--level ID`: a level of the campaign by itself (`p`, `1` to `12`, `r`; level 4 is
//!   `4.1`, `4.2` and `4.3`), with the team someone reaching it would have; nothing is
//!   saved. `--campaign-at ID` is the campaign from that level's card on, as if the one
//!   before had just been won (each `--click X,Y` is a click on it, and `--ticks N` lets
//!   its map run); with `--team`, the place to design before the level: the new unit's own
//!   screen, or from level 5 the team's (`--select ID` and each `--click X,Y` as for
//!   `--sockets`).
//! - `--sockets WHICH`: the socket mode, on a template to fill in (`base-N`), one filled in as
//!   its example (`example-N`), the team last saved in the mode (`last`) or a file.
//! - `--free-design WHICH`: free design, on a new team (`new`), a copy of a test faction
//!   (`terran`, `zerg`), the team last saved in the mode (`last`) or a file.
//! - With either, for screenshots: `--select ID` selects one of its rectangles,
//!   `--open-unit` opens the selected unit's own screen, and each `--click X,Y` clicks there
//!   (logical pixels) after that, and `--hover X,Y` leaves the pointer there, and `--wheel N`
//!   turns the mouse wheel N lines there (negative: down), for screenshots.
//! - `--sprites`: show the sprite demo instead: the sprite test's units on two sides,
//!   the Megabeast and its scouts mining while red scouts and Dinosaurs come for them,
//!   round after round. Select to move, attack a red unit or mine a patch, and with F,
//!   attack, with D, gore, with S, flare, and with G, work. Tab swaps the Megabeast for the
//!   2x2 beetle, then for the 1x1 beetle, then for the Megabeast and the 2x2 side by side
//!   against frogs, then back; T has a beetle take off, or land. `--beetle`: start with the
//!   2x2 beetle; `--beetle1`: with the 1x1; `--pair`: with the two.
//! - `--sandbox`: the sprite demo's units on one side, to move, jump and act, as the
//!   sprite demo was before its battle. Without a window (`--frames`, `--screenshot`)
//!   they follow a script, jumping the cliffs and attacking at each stop.
//! - `--showcase`: show the sprite demo's showcase: the Megabeast walking a lap,
//!   firing and working at its stops, for a GIF (`art-tests/nano-banana-sprites/showcase_gif.py`).
//!   With `--beetle`, the 2x2 beetle's: up and down the plateau, jumping by flying, raking
//!   and firing.
//! - `--walks`: show the sprite demo's walks scene: each unit walking every facing,
//!   at each of the paces it compares, a band of the map per unit.
//! - `--map MAP`: show a map by itself, with no units: one of the game's own by name
//!   (`mesa`; `sim::game::MAPS` lists them), or a map file. With `--test-match`, `--watch` or
//!   `--replay SETUP`: play or watch that match on it. A map file's resources file is
//!   beside it, the same name ending `.toml`: that's how to try a map out before it's
//!   one of the game's own.
//! - `--terrain LOOK`: how the maps are drawn: `own` (each map in its own tileset, the
//!   default), `moon`, `prehistoric`, `cave` or `arena` (every map in that one), or
//!   `plain` (flat tiles in debug colours, as the maps were before their art).
//! - `--screenshot PATH`: save one frame as a PNG instead of opening a window.
//!   With it: `--size WxH` (default 1920x1080) and `--camera X,Y` (world pixels;
//!   default: player 1's start), and `--ticks N` to run the demo N ticks first.
//! - `--frames DIR`: save a frame every `--every N` ticks (default 12) for
//!   `--ticks N` ticks, as DIR/frame_00000.png and so on. Takes `--size` and
//!   `--camera` too.

// Started with a double-click on Windows, the game opens no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

use autorts_bot::replay::Replay;
use autorts_client::app::App;
use autorts_client::files::{log_crashes, replays_dir};
use autorts_client::mode::Mode;
use autorts_client::scene::Scene;
use autorts_client::screenshot::save_frame;
use autorts_client::view::Camera;
use autorts_sim::map::Map;
use autorts_sim::test_factions::TestFaction;
use autorts_sim::world::World;

fn pair(s: &str, sep: char) -> Option<(i64, i64)> {
    let (a, b) = s.split_once(sep)?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn main() -> ExitCode {
    log_crashes();
    let mut args = std::env::args().skip(1);
    let mut map_path: Option<PathBuf> = None;
    let mut shot: Option<PathBuf> = None;
    let mut size = (1920usize, 1080usize);
    let mut camera: Option<(i32, i32)> = None;
    let mut ticks: u64 = 0;
    let mut movement = false;
    let mut sprites = false;
    let mut sandbox = false;
    let mut fight: Option<usize> = None;
    let mut dinosaurs = false;
    let mut watch = false;
    let mut economy = false;
    let mut replay: Option<String> = None;
    let mut seed = 1u64;
    let mut test_match: Option<String> = None;
    let mut walks = false;
    let mut showcase = false;
    let mut beetle = false;
    let mut beetle1 = false;
    let mut two = false;
    let mut frames: Option<PathBuf> = None;
    let mut every: u64 = 12;
    // The mode to design a team in, and the team to open.
    let mut design: Option<(Mode, String)> = None;
    let mut select: Option<String> = None;
    let mut open_unit = false;
    let mut clicks: Vec<(i32, i32)> = Vec::new();
    let mut hover: Option<(i32, i32)> = None;
    let mut wheel = 0.0;
    let mut campaign = false;
    let mut level: Option<String> = None;
    let mut campaign_at: Option<String> = None;
    let mut team = false;
    let mut cards: Option<String> = None;
    let mut draft = false;
    let mut draft_at: Option<String> = None;
    let mut setup: Option<String> = None;
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match a.as_str() {
            "--map" => map_path = Some(value().into()),
            "--terrain" => match autorts_client::map_art::Look::from_name(&value()) {
                Some(l) => autorts_client::map_art::set_look(l),
                None => return fail("--terrain needs own, moon, prehistoric, cave, arena or plain"),
            },
            "--sockets" => design = Some((Mode::Sockets, value())),
            "--free-design" => design = Some((Mode::FreeDesign, value())),
            "--campaign" => campaign = true,
            "--level" => level = Some(value()),
            "--campaign-at" => campaign_at = Some(value()),
            "--team" => team = true,
            "--cards" => cards = Some(value()),
            "--draft" => draft = true,
            "--draft-at" => draft_at = Some(value()),
            "--setup" => setup = Some(value()),
            "--select" => select = Some(value()),
            "--open-unit" => open_unit = true,
            "--click" => match pair(&value(), ',') {
                Some((x, y)) => clicks.push((x as i32, y as i32)),
                None => return fail("--click needs X,Y"),
            },
            "--wheel" => match value().parse() {
                Ok(n) => wheel = n,
                Err(_) => return fail("--wheel needs a number"),
            },
            "--hover" => match pair(&value(), ',') {
                Some((x, y)) => hover = Some((x as i32, y as i32)),
                None => return fail("--hover needs X,Y"),
            },
            "--movement" => movement = true,
            "--sprites" => sprites = true,
            "--beetle" => beetle = true,
            "--beetle1" => beetle1 = true,
            "--pair" => two = true,
            "--dinosaurs" => dinosaurs = true,
            "--fight" => match value().parse() {
                Ok(n) => fight = Some(n),
                Err(_) => return fail("--fight needs a number from 1 to 6"),
            },
            "--fog" => autorts_client::scene::set_fog(Some(1)),
            "--watch" => watch = true,
            "--economy" => economy = true,
            "--replay" => replay = Some(value()),
            "--seed" => match value().parse() {
                Ok(n) => seed = n,
                Err(_) => return fail("--seed needs a whole number"),
            },
            "--test-match" => test_match = Some(value().to_lowercase()),
            "--walks" => walks = true,
            "--sandbox" => sandbox = true,
            "--showcase" => showcase = true,
            "--frames" => frames = Some(value().into()),
            "--every" => match value().parse() {
                Ok(n) if n > 0 => every = n,
                _ => return fail("--every needs a whole number above 0"),
            },
            "--screenshot" => shot = Some(value().into()),
            "--size" => match pair(&value(), 'x') {
                Some((w, h)) if w > 0 && h > 0 => size = (w as usize, h as usize),
                _ => return fail("--size needs WxH, like 1920x1080"),
            },
            "--camera" => match pair(&value(), ',') {
                Some((x, y)) => camera = Some((x as i32, y as i32)),
                None => return fail("--camera needs X,Y in world pixels"),
            },
            "--ticks" => match value().parse() {
                Ok(n) => ticks = n,
                Err(_) => return fail("--ticks needs a whole number"),
            },
            "-h" | "--help" => {
                println!("autorts [REPLAY_FILE | --replay FILE_OR_SETUP | --campaign | --draft | --sockets last|base-N|example-N|FILE | --free-design last|new|terran|zerg|FILE | --test-match terran|zerg|choose | --draft-at anatomy|setup|worker|pick|pick:N|buildings|deck [--seed N] [--click X,Y]... [--hover X,Y] | --cards palettes|CREATURE:PALETTE:RARITY,... | --level ID [--click X,Y]... | --campaign-at ID [--team [--select ID]] [--click X,Y]... | (--sockets WHICH | --free-design WHICH) [--select ID [--open-unit]] [--click X,Y]... [--hover X,Y] [--wheel N] | --watch [--seed N] | --economy | --movement | --sprites [--beetle | --beetle1 | --pair] | --sandbox | --showcase [--beetle] | --walks | --fight N | --dinosaurs | --map PATH] [--terrain own|moon|prehistoric|cave|arena|plain] [--fog] [--screenshot PATH | --frames DIR [--every N]] [--size WxH] [--camera X,Y] [--ticks N]");
                return ExitCode::SUCCESS;
            }
            // A file on its own, as when one is dropped on the program: a replay.
            other if !other.starts_with("--") && replay.is_none() => replay = Some(other.to_string()),
            other => return fail(&format!("unknown option {other}")),
        }
    }
    // A map to try: with a match to play or watch, the match is on it. Alone, the
    // map is shown by itself.
    let plays = watch || replay.is_some() || test_match.is_some();
    let try_map = match map_path.as_ref().filter(|_| plays).map(|p| autorts_bot::matches::MapChoice::from_arg(&p.to_string_lossy())) {
        None => None,
        Some(Ok(map)) => {
            autorts_client::play::try_map(map.clone());
            Some(map)
        }
        Some(Err(e)) => return fail(&e),
    };
    let mut scene = match map_path.as_ref().filter(|_| !plays) {
        Some(p) => {
            let built_in = autorts_sim::game::MAPS.iter().find(|m| p.to_str() == Some(m.0)).map(|m| m.1.to_string());
            let text = match built_in.map_or_else(|| std::fs::read_to_string(p), Ok) {
                Ok(t) => t,
                Err(e) => return fail(&format!("can't read {}: {e}", p.display())),
            };
            match Map::parse(&text) {
                Ok(m) => Scene::map_only(World::new(m, Vec::new())),
                Err(e) => return fail(&format!("bad map: {e}")),
            }
        }
        None if design.is_some() => {
            use autorts_client::blueprint::{Editor, Source};
            let (mode, which) = design.clone().unwrap();
            let mut e = Editor::open_last(&replays_dir(), mode);
            match (mode, which.as_str()) {
                (_, "last") => {}
                // A template, empty or filled in as its example, by its number: base-0, example-1, ...
                (Mode::Sockets, t) if t.starts_with("base-") => e.open(&Source::Base(t[5..].parse().unwrap_or(0))),
                (Mode::Sockets, t) if t.starts_with("example-") => e.open(&Source::Example(t[8..].parse().unwrap_or(0))),
                (Mode::FreeDesign, "new") => e.open(&Source::New),
                (Mode::FreeDesign, t) if TestFaction::from_name(t).is_some() => e.open(&Source::CopyOf(TestFaction::from_name(t).unwrap())),
                (_, file) => {
                    e.open(&Source::File(file.into()));
                    if e.file.as_deref() != Some(std::path::Path::new(file)) {
                        return fail(&format!("{file} isn't a team that can be opened"));
                    }
                }
            }
            if e.mode() != mode {
                return fail(&format!("{which} is a team of another mode: {}", e.mode().title().to_lowercase()));
            }
            if let Some(id) = &select {
                e.select(id);
                if open_unit {
                    e.open_unit(id);
                }
            }
            for &p in &clicks {
                e.hover(Some(p));
                e.left_down(p);
                e.left_up(p);
            }
            if hover.is_some() {
                e.hover(hover);
            }
            if wheel != 0.0 {
                e.wheel(wheel);
            }
            Scene::Editor(Box::new(e))
        }
        None if cards.is_some() => match autorts_client::cards_screen::CardTable::named(&cards.clone().unwrap_or_default()) {
            Ok(t) => Scene::Cards(Box::new(t)),
            Err(e) => return fail(&e),
        },
        // The draft as a player gets it; or, saving nothing and the same every time for a
        // seed, at one of its screens.
        None if draft => Scene::Draft(Box::new(autorts_client::draft::Draft::open(&replays_dir()))),
        None if draft_at.is_some() => {
            use autorts_client::draft::{Draft, DraftAction};
            let mut d = Draft::trial(&replays_dir(), seed);
            let at = draft_at.clone().unwrap_or_default();
            // `pick:N` is the Nth pick, the first card taken each time before it.
            let picks = match at.as_str() {
                "anatomy" | "setup" | "worker" => 0,
                "pick" => 1,
                "buildings" | "deck" => autorts_sim::cards::DRAFT.len() + 1,
                t if t.starts_with("pick:") => t[5..].parse().unwrap_or(1),
                _ => return fail("--draft-at needs anatomy, setup, worker, pick, pick:N, buildings or deck"),
            };
            // The first setup, or the one `--setup` names.
            let all = autorts_sim::cards::setups();
            let Some(chosen) = setup.as_ref().map_or(Some(0), |id| all.iter().position(|s| s.id == *id)) else {
                return fail(&format!("--setup needs {}", all.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", ")));
            };
            match at.as_str() {
                "anatomy" => d.act(DraftAction::Explain),
                "setup" => {}
                _ => d.act(DraftAction::Setup(chosen)),
            }
            if picks > 0 {
                d.act(DraftAction::Worker(0));
                for _ in 1..picks {
                    d.act(DraftAction::Pick(0));
                }
            }
            // (Past what it looks like.)
            if at == "deck" {
                d.act(DraftAction::Next);
            }
            for &p in &clicks {
                d.hover(Some(p));
                d.left_down(p);
            }
            if hover.is_some() {
                d.hover(hover);
            }
            Scene::Draft(Box::new(d))
        }
        // The campaign: its screen as it was left; or, saving nothing, a level by itself
        // (or the screen, or the team) with the team someone reaching it would have.
        None if campaign => Scene::Campaign(Box::new(autorts_client::campaign_screen::Campaign::open(&replays_dir()))),
        None if level.is_some() || campaign_at.is_some() => {
            use autorts_client::campaign_screen::Campaign;
            let id = level.clone().or(campaign_at.clone()).unwrap_or_default();
            let Some(l) = autorts_sim::campaign::level(&id) else {
                let ids: Vec<&str> = autorts_sim::campaign::levels().iter().map(|l| l.id.as_str()).collect();
                return fail(&format!("no level called {id}: there are {}", ids.join(", ")));
            };
            let mut c = Box::new(Campaign::trial(&replays_dir(), l));
            if team {
                let mut e = autorts_client::blueprint::Editor::campaign(c);
                if let Some(id) = &select {
                    e.select(id);
                }
                for &at in &clicks {
                    e.hover(Some(at));
                    e.left_down(at);
                    e.left_up(at);
                }
                Scene::Editor(Box::new(e))
            } else if level.is_some() {
                match c.start() {
                    Ok(mut p) => {
                        let cam = p.start_camera();
                        for &at in &clicks {
                            p.hover(Some(at));
                            p.left_down(at, cam);
                            p.left_up(at, cam);
                        }
                        Scene::Level(Box::new(p), c)
                    }
                    Err(e) => return fail(&format!("level {id} wouldn't start: {e}")),
                }
            } else {
                for &at in &clicks {
                    c.hover(Some(at));
                    c.left_down(at);
                }
                Scene::Campaign(c)
            }
        }
        None if walks => Scene::walks(),
        None if showcase => Scene::showcase(beetle),
        None if sandbox => Scene::sprites(frames.is_some() || shot.is_some()),
        None if sprites => Scene::battle(if two { "pair" } else if beetle1 { "beetle1" } else if beetle { "beetle2" } else { "megabeast" }),
        None if dinosaurs => Scene::dinosaurs(),
        None if fight.is_some() => match Scene::fight(fight.unwrap()) {
            Some(s) => s,
            None => return fail("--fight needs a number from 1 to 6"),
        },
        None if movement => Scene::movement(),
        None if economy => Scene::economy(),
        None if watch || replay.is_some() => {
            use autorts_bot::matches::Setup;
            let (loaded, title) = match &replay {
                Some(r) => {
                    let title = std::path::Path::new(r).file_stem().filter(|_| std::path::Path::new(r).exists()).map_or(String::new(), |s| s.to_string_lossy().to_string());
                    (Replay::load(r), title)
                }
                None => (Ok(Replay::of_setup(Setup::test([TestFaction::Terran, TestFaction::Zerg], [autorts_client::play::BOT; 2], seed, 60))), format!("THE BOT AGAINST ITSELF, SEED {seed}")),
            };
            // (A replay that names no map of its own is watched on the map to try.)
            let loaded = loaded.map(|mut r| {
                if let Some(map) = try_map.clone().filter(|_| r.setup.map == Default::default()) {
                    r.setup.map = map;
                }
                r
            });
            match loaded.and_then(|r| Scene::watch(r, &title)) {
                Ok(s) => s,
                Err(e) => return fail(&e),
            }
        }
        None => match test_match.as_deref() {
            None => Scene::menu(replays_dir()),
            Some("choose") => Scene::enter(Mode::TestMatch, &replays_dir()),
            Some(name) => match TestFaction::from_name(name) {
                Some(f) => Scene::test_match(f, replays_dir()),
                None => return fail("--test-match needs terran, zerg or choose"),
            },
        },
    };
    let mut cam = scene.start_camera();
    if let Some((x, y)) = camera {
        cam = Camera { x, y };
        if let Some(w) = scene.world() {
            cam.clamp(&w.map);
        }
    }
    if let Some(dir) = frames {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return fail(&format!("can't make {}: {e}", dir.display()));
        }
        for t in 0..=ticks {
            if t % every == 0 {
                let path = dir.join(format!("frame_{:05}.png", t / every));
                if let Err(e) = save_frame(&scene, cam, size.0, size.1, &path) {
                    return fail(&format!("can't save {}: {e}", path.display()));
                }
            }
            scene.step();
        }
        return ExitCode::SUCCESS;
    }
    if let Some(path) = shot {
        for _ in 0..ticks {
            scene.step();
        }
        return match save_frame(&scene, cam, size.0, size.1, &path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail(&format!("can't save {}: {e}", path.display())),
        };
    }
    // In the window, the fights the bots ask about ahead of time are tried on
    // helper threads while the match goes on, so a long one doesn't hold a tick
    // up. (What the bots do is the same with them or without: a frame saved
    // above, a replay and the league all play a match out the same.)
    autorts_bot::fight::use_helpers(autorts_bot::fight::helpers_for_this_machine());
    match App::run(scene) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&format!("{e}")),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("autorts: {msg}");
    // Started with a double-click on Windows, there's no console to print to.
    #[cfg(windows)]
    {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(replays_dir().join("errors.txt")) {
            let _ = writeln!(f, "autorts: {msg}");
        }
    }
    ExitCode::FAILURE
}
