//! Auto-RTS.
//!
//! `autorts` opens a match to play (stage 5): you place buildings, queue units and
//! research, and choose what workers gather, against a scripted opening. Options:
//! - `--movement`: show stage 2's movement demo instead.
//! - `--play zerg`: play as Zerg (Terran is the default).
//! - `--watch`: watch bot v0 play itself, Terran against Zerg, instead. `--seed N`
//!   picks which match.
//! - `--replay SETUP`: watch a bot match from its setup line (or a file holding
//!   one), such as a stalled match that `tools match` saved.
//! - `--economy`: stage 3's economy demo (two scripted openings) instead.
//! - `--fight N`: show stage 4's fight N (1 to 6) instead.
//! - `--fog`: show the game as player 1 sees it, under fog of war.
//! - `--sprites`: show the sprite demo instead: the sprite test's units, to select
//!   and move. Without a window (`--frames`, `--screenshot`) they follow a script.
//! - `--walks`: show the sprite demo's walks scene: each unit walking every facing,
//!   at each of the paces it compares, a band of the map per unit.
//! - `--map PATH`: show a map file instead of the built-in demo map (with no units).
//! - `--screenshot PATH`: save one frame as a PNG instead of opening a window.
//!   With it: `--size WxH` (default 1920x1080) and `--camera X,Y` (world pixels;
//!   default: player 1's start), and `--ticks N` to run the demo N ticks first.
//! - `--frames DIR`: save a frame every `--every N` ticks (default 12) for
//!   `--ticks N` ticks, as DIR/frame_00000.png and so on. Takes `--size` and
//!   `--camera` too.

use std::path::PathBuf;
use std::process::ExitCode;

use autorts_client::app::App;
use autorts_client::scene::Scene;
use autorts_client::screenshot::save_frame;
use autorts_client::view::Camera;
use autorts_sim::map::Map;
use autorts_sim::world::World;

fn pair(s: &str, sep: char) -> Option<(i64, i64)> {
    let (a, b) = s.split_once(sep)?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut map_path: Option<PathBuf> = None;
    let mut shot: Option<PathBuf> = None;
    let mut size = (1920usize, 1080usize);
    let mut camera: Option<(i32, i32)> = None;
    let mut ticks: u64 = 0;
    let mut movement = false;
    let mut sprites = false;
    let mut fight: Option<usize> = None;
    let mut watch = false;
    let mut economy = false;
    let mut replay: Option<String> = None;
    let mut seed = 1u64;
    let mut faction = 0usize;
    let mut walks = false;
    let mut frames: Option<PathBuf> = None;
    let mut every: u64 = 12;
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match a.as_str() {
            "--map" => map_path = Some(value().into()),
            "--movement" => movement = true,
            "--sprites" => sprites = true,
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
            "--play" => match value().to_lowercase().as_str() {
                "terran" => faction = 0,
                "zerg" => faction = 1,
                _ => return fail("--play needs terran or zerg"),
            },
            "--walks" => walks = true,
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
                println!("autorts [--play terran|zerg | --watch [--seed N] | --replay SETUP | --economy | --movement | --sprites | --walks | --fight N | --map PATH] [--fog] [--screenshot PATH | --frames DIR [--every N]] [--size WxH] [--camera X,Y] [--ticks N]");
                return ExitCode::SUCCESS;
            }
            other => return fail(&format!("unknown option {other}")),
        }
    }
    let mut scene = match &map_path {
        Some(p) => {
            let text = match std::fs::read_to_string(p) {
                Ok(t) => t,
                Err(e) => return fail(&format!("can't read {}: {e}", p.display())),
            };
            match Map::parse(&text) {
                Ok(m) => Scene::map_only(World::new(m, Vec::new())),
                Err(e) => return fail(&format!("bad map: {e}")),
            }
        }
        None if walks => Scene::walks(),
        None if sprites => Scene::sprites(frames.is_some() || shot.is_some()),
        None if fight.is_some() => match Scene::fight(fight.unwrap()) {
            Some(s) => s,
            None => return fail("--fight needs a number from 1 to 6"),
        },
        None if movement => Scene::movement(),
        None if economy => Scene::economy(),
        None if watch || replay.is_some() => {
            use autorts_bot::matches::Setup;
            let setup = match &replay {
                Some(r) => {
                    let line = std::fs::read_to_string(r).unwrap_or(r.clone());
                    Setup::from_line(line.trim())
                }
                None => Ok(Setup { factions: [0, 1], bots: ["v0".into(), "v0".into()], seed, max_minutes: 60 }),
            };
            match setup.and_then(|s| Scene::bot_match(&s)) {
                Ok(s) => s,
                Err(e) => return fail(&e),
            }
        }
        None => Scene::play(faction),
    };
    let mut cam = scene.start_camera();
    if let Some((x, y)) = camera {
        cam = Camera { x, y };
        cam.clamp(&scene.world().map);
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
    match App::run(scene) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&format!("{e}")),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("autorts: {msg}");
    ExitCode::FAILURE
}
