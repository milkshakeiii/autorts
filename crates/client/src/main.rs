//! Auto-RTS.
//!
//! `autorts` opens the game. Options:
//! - `--map PATH`: play on a map file instead of the built-in demo map.
//! - `--screenshot PATH`: save one frame as a PNG instead of opening a window.
//!   With it: `--size WxH` (default 1920x1080) and `--camera X,Y` (world pixels;
//!   default: player 1's start).

use std::path::PathBuf;
use std::process::ExitCode;

use autorts_client::app::App;
use autorts_client::screenshot::save_frame;
use autorts_client::view::Camera;
use autorts_sim::map::{DEMO_MAP, Map};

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
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match a.as_str() {
            "--map" => map_path = Some(value().into()),
            "--screenshot" => shot = Some(value().into()),
            "--size" => match pair(&value(), 'x') {
                Some((w, h)) if w > 0 && h > 0 => size = (w as usize, h as usize),
                _ => return fail("--size needs WxH, like 1920x1080"),
            },
            "--camera" => match pair(&value(), ',') {
                Some((x, y)) => camera = Some((x as i32, y as i32)),
                None => return fail("--camera needs X,Y in world pixels"),
            },
            "-h" | "--help" => {
                println!("autorts [--map PATH] [--screenshot PATH [--size WxH] [--camera X,Y]]");
                return ExitCode::SUCCESS;
            }
            other => return fail(&format!("unknown option {other}")),
        }
    }
    let text = match &map_path {
        Some(p) => match std::fs::read_to_string(p) {
            Ok(t) => t,
            Err(e) => return fail(&format!("can't read {}: {e}", p.display())),
        },
        None => DEMO_MAP.to_string(),
    };
    let map = match Map::parse(&text) {
        Ok(m) => m,
        Err(e) => return fail(&format!("bad map: {e}")),
    };
    if let Some(path) = shot {
        let mut cam = Camera::at_start(&map, 1);
        if let Some((x, y)) = camera {
            cam = Camera { x, y };
            cam.clamp(&map);
        }
        return match save_frame(&map, cam, size.0, size.1, &path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail(&format!("can't save {}: {e}", path.display())),
        };
    }
    match App::run(map) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&format!("{e}")),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("autorts: {msg}");
    ExitCode::FAILURE
}
