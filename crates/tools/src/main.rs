//! Auto-RTS command-line tools.
//!
//! - `tools check-data [DIR]`: checks `rules.toml` and every faction file in DIR
//!   (default `data`). It prints each problem and exits with failure if there are any.
//! - `tools bench-move [UNITS] [SECONDS]`: runs that many units (default 400) moving
//!   around the demo map headless for that many game seconds (default 120), and
//!   reports how many times faster than real time it ran.
//! - `tools movement-frames DIR [SECONDS]`: runs the movement demo and saves an
//!   overview of the whole map every half second, as PNGs, for making a GIF.
//! - `tools openings [MINUTES]`: plays the scripted Terran and Zerg openings
//!   (default 9 minutes) and prints each side's economy minute by minute.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use std::time::Instant;

use autorts_sim::check::{check_faction, check_rules};
use autorts_sim::data::{Faction, Rules};
use autorts_sim::map::Tile;
use autorts_sim::rng::Rng;
use autorts_sim::scenario::{DemoGroup, demo_wander, demo_world, movement_demo, spawn_block};
use autorts_sim::terrain::{SUB, TILE};
use autorts_sim::world::{TICKS_PER_SECOND, World};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-data") => check_data(args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("data"))),
        Some("bench-move") => bench_move(
            args.get(1).and_then(|a| a.parse().ok()).unwrap_or(400),
            args.get(2).and_then(|a| a.parse().ok()).unwrap_or(120),
        ),
        Some("openings") => openings(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(9)),
        Some("fights") => fights(),
        Some("bench-fight") => bench_fight(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(200)),
        Some("movement-frames") => match args.get(1) {
            Some(dir) => movement_frames(PathBuf::from(dir), args.get(2).and_then(|a| a.parse().ok()).unwrap_or(60)),
            None => {
                eprintln!("usage: tools movement-frames DIR [SECONDS]");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: tools check-data [DIR] | bench-move [UNITS] [SECONDS] | movement-frames DIR [SECONDS] | openings [MINUTES] | fights | bench-fight [PER SIDE]");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))
}

fn check_data(dir: PathBuf) -> ExitCode {
    let mut problems = Vec::new();
    let rules = match read(&dir.join("rules.toml")).and_then(|t| Rules::parse(&t).map_err(|e| format!("rules.toml: {e}"))) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    problems.extend(check_rules(&rules).into_iter().map(|p| p.to_string()));
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(e) => {
            eprintln!("can't list {}: {e}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    files.retain(|p| p.extension().is_some_and(|x| x == "toml") && p.file_name().is_some_and(|n| n != "rules.toml"));
    files.sort();
    let mut summary = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match read(path).and_then(|t| Faction::parse(&t).map_err(|e| format!("{name}: {e}"))) {
            Ok(f) => {
                summary.push(format!("{} ({} units, {} buildings)", f.faction.name, f.units.len(), f.buildings.len()));
                problems.extend(check_faction(&f, &rules).into_iter().map(|p| format!("{name}: {p}")));
            }
            Err(e) => problems.push(e),
        }
    }
    if problems.is_empty() {
        println!("data OK: {}", summary.join(", "));
        ExitCode::SUCCESS
    } else {
        for p in &problems {
            println!("{p}");
        }
        println!("{} problem(s)", problems.len());
        ExitCode::FAILURE
    }
}

/// Half the units for each side, a mix of kinds, sent somewhere new every 10 seconds.
fn bench_move(units: usize, seconds: u64) -> ExitCode {
    let mut w = demo_world();
    let mix = [("marine", 1), ("zergling", 2), ("siege_tank", 1), ("hydralisk", 2), ("wraith", 1), ("mutalisk", 2), ("vulture", 1), ("ultralisk", 2)];
    let per = units.div_ceil(mix.len());
    let mut groups = Vec::new();
    for (k, (kind, owner)) in mix.iter().enumerate() {
        let (tx, ty) = if *owner == 1 { (14 + k as i32 * 3, 30) } else { (82 - k as i32 * 3, 66) };
        let n = per.min(units.saturating_sub(groups.iter().map(|g: &DemoGroup| g.ids.len()).sum()));
        if n > 0 {
            groups.push(DemoGroup { ids: spawn_block(&mut w, kind, *owner, tx, ty, n), first: (tx, ty) });
        }
    }
    let mut rng = Rng::new(1);
    let ticks = seconds * TICKS_PER_SECOND as u64;
    let start = Instant::now();
    for t in 0..ticks {
        if t % (10 * TICKS_PER_SECOND as u64) == 0 {
            let (mw, mh) = (w.map.width() as u64, w.map.height() as u64);
            for g in &groups {
                let p = autorts_sim::terrain::Pos::tile_center(rng.below(mw) as i32, rng.below(mh) as i32);
                w.order_move(&g.ids, p);
            }
        }
        w.step();
    }
    let secs = start.elapsed().as_secs_f64();
    let tps = ticks as f64 / secs;
    println!(
        "{} units, {} game seconds: {:.2} s real, {:.0} ticks a second, {:.0}x real time",
        w.units.len(),
        seconds,
        secs,
        tps,
        tps / TICKS_PER_SECOND as f64
    );
    ExitCode::SUCCESS
}

fn movement_frames(dir: PathBuf, seconds: u64) -> ExitCode {
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("can't make {}: {e}", dir.display());
        return ExitCode::FAILURE;
    }
    let (mut w, groups) = movement_demo();
    let mut rng = Rng::new(7);
    let every = TICKS_PER_SECOND as u64 / 2;
    for t in 0..=seconds * TICKS_PER_SECOND as u64 {
        if t % every == 0 {
            let path = dir.join(format!("frame_{:05}.png", t / every));
            if let Err(e) = overview_png(&w, &path) {
                eprintln!("can't write {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
        demo_wander(&mut w, &groups, &mut rng);
        w.step();
    }
    println!("wrote {} frames to {}", seconds * 2 + 1, dir.display());
    ExitCode::SUCCESS
}

/// The whole map at 4 pixels a tile, with units as dots: red for player 1, blue for
/// player 2, ringed in white if they fly.
fn overview_png(w: &World, path: &Path) -> std::io::Result<()> {
    const S: i32 = 4;
    let (mw, mh) = (w.map.width() as i32, w.map.height() as i32);
    let (iw, ih) = (mw * S, mh * S);
    let mut px = vec![0u8; (iw * ih * 3) as usize];
    let put = |px: &mut Vec<u8>, x: i32, y: i32, c: [u8; 3]| {
        if x >= 0 && y >= 0 && x < iw && y < ih {
            let i = ((y * iw + x) * 3) as usize;
            px[i..i + 3].copy_from_slice(&c);
        }
    };
    for ty in 0..mh {
        for tx in 0..mw {
            let c = match w.map.tile(tx as usize, ty as usize) {
                Tile::Low | Tile::Base | Tile::Start(_) => [150, 128, 92],
                Tile::High => [196, 176, 130],
                Tile::Cliff => [82, 66, 50],
                Tile::Ramp => [176, 150, 104],
                Tile::Water => [52, 92, 150],
                Tile::Matter => [90, 200, 230],
                Tile::Energy => [120, 230, 90],
            };
            for y in 0..S {
                for x in 0..S {
                    put(&mut px, tx * S + x, ty * S + y, c);
                }
            }
        }
    }
    let scale = TILE / S; // sub-pixels per image pixel
    for fly in [false, true] {
        for u in &w.units {
            let k = &w.kinds[u.kind];
            if k.flies() != fly {
                continue;
            }
            let (cx, cy) = (u.pos.x / scale, u.pos.y / scale);
            let r = (k.radius / scale).max(1);
            let c = if u.owner == 1 { [220, 40, 40] } else { [40, 70, 220] };
            for y in -r - 1..=r + 1 {
                for x in -r - 1..=r + 1 {
                    let d2 = x * x + y * y;
                    if d2 <= r * r {
                        put(&mut px, cx + x, cy + y, c);
                    } else if fly && d2 <= (r + 1) * (r + 1) {
                        put(&mut px, cx + x, cy + y, [255, 255, 255]);
                    }
                }
            }
        }
    }
    let _ = SUB;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, iw as u32, ih as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer.write_image_data(&px).map_err(std::io::Error::other)
}

fn openings(minutes: u32) -> ExitCode {
    let start = Instant::now();
    let (_, shots) = autorts_sim::opening::run_openings(minutes);
    for (name, s) in [("Terran", &shots[0]), ("Zerg", &shots[1])] {
        println!("{name}:");
        println!("  min  workers  bases  matter that min (per matter worker)  energy that min (per energy building)");
        let mut prev = (0, 0, 0);
        for x in s {
            let (dm, de) = (x.matter_gathered - prev.0, x.energy_gathered - prev.1);
            // Per worker: averaged over the workers at the start and end of the minute.
            let mw = (prev.2 + x.matter_workers).max(1) as f64 / 2.0;
            let per_building = if x.energy_buildings > 0 { format!("{:>4.0}", de as f64 / x.energy_buildings as f64) } else { "   -".into() };
            println!(
                "  {:>3}  {:>7}  {:>5}  {:>15} ({:>3.0})  {:>31} ({} x {})",
                x.minute, x.workers, x.bases, dm, dm as f64 / mw, de, x.energy_buildings, per_building
            );
            prev = (x.matter_gathered, x.energy_gathered, x.matter_workers);
        }
    }
    println!("({:.1} s real)", start.elapsed().as_secs_f64());
    ExitCode::SUCCESS
}

/// Runs the stage 4 fights and prints who's left.
fn fights() -> ExitCode {
    use autorts_sim::fights::{FIGHTS, fight};
    for (i, name) in FIGHTS.iter().enumerate() {
        let start = Instant::now();
        let o = fight(i);
        let side = |s: &Vec<(String, usize)>| if s.is_empty() { "nothing".to_string() } else { s.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ") };
        println!("{}. {name}: after {} s, Terran has {}; Zerg has {} ({:.2} s real)", i + 1, o.seconds, side(&o.left[0]), side(&o.left[1]), start.elapsed().as_secs_f64());
    }
    ExitCode::SUCCESS
}

/// Times a big fight: Marines against Hydralisks on a flat field.
fn bench_fight(per_side: u32) -> ExitCode {
    use autorts_sim::fights::{flat_game, place};
    use autorts_sim::terrain::Pos;
    let mut g = flat_game(128, 96);
    let a = place(&mut g, 1, "marine", per_side, (40, 48));
    let b = place(&mut g, 2, "hydralisk", per_side, (88, 48));
    g.order_attack_move(&a, Pos::tile_center(88, 48));
    g.order_attack_move(&b, Pos::tile_center(40, 48));
    let start = Instant::now();
    let mut ticks = 0u64;
    while ticks < 60 * TICKS_PER_SECOND as u64 && g.world.units.iter().any(|u| u.owner == 1) && g.world.units.iter().any(|u| u.owner == 2) {
        g.step();
        ticks += 1;
    }
    let secs = start.elapsed().as_secs_f64();
    let left = |p: u8| g.world.units.iter().filter(|u| u.owner == p).count();
    println!(
        "{per_side} Marines vs {per_side} Hydralisks: {:.1} game seconds in {:.2} s real, {:.0} ticks a second, {:.0}x real time; {} Marines and {} Hydralisks left",
        ticks as f64 / TICKS_PER_SECOND as f64,
        secs,
        ticks as f64 / secs,
        ticks as f64 / secs / TICKS_PER_SECOND as f64,
        left(1),
        left(2)
    );
    ExitCode::SUCCESS
}
