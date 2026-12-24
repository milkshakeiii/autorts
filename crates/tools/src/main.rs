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
//! - `tools cards [MATCHES] [--from SEED] [--swapped] [--log]`: plays matches between decks
//!   drafted by chance, the newest bot on both sides, and says how each went. With
//!   `--swapped` each player has the other's deck, to tell a player's lean from a deck's.
//! - `tools drafts --bots A,B [--pairs N]`: two bots against each other with drafted decks,
//!   each pair of decks both ways round, and how each bot plays: see `drafts`.
//! - `tools armylab`: how good the army is that the bot chooses, in practice fights at equal
//!   cost, against the best there is; and what it can't see: see `armylab`.
//! - `tools points [FILE...] [--lab]`: every item's point cost and each faction's
//!   team cost, as markdown tables (default: Terran and Zerg). With `--lab`, the
//!   combat formula against what the pricing lab measured.

mod armylab;
mod drafts;
mod league;
mod speed;
mod teams;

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
    speed::at_full_speed();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-data") => check_data(args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("data"))),
        Some("bench-move") => bench_move(
            args.get(1).and_then(|a| a.parse().ok()).unwrap_or(400),
            args.get(2).and_then(|a| a.parse().ok()).unwrap_or(120),
        ),
        Some("openings") => openings(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(9)),
        Some("fights") => fights(),
        Some("match") => matches(&args[1..]),
        Some("league") => league::league(&args[1..]),
        Some("mirror") => league::mirror(&args[1..]),
        Some("drafts") => drafts::drafts(&args[1..]),
        Some("armylab") => armylab::armylab(&args[1..]),
        Some("teams") => teams::teams(&args[1..]),
        Some("duel") => duels(),
        Some("duel-levels") => duel_levels(&args[1..]),
        Some("plans") => plans(),
        Some("replay") => replays(&args[1..]),
        Some("points") => points(&args[1..]),
        Some("cards") => cards(&args[1..]),
        Some("templates") => templates(),
        Some("bench-fight") => bench_fight(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(200)),
        Some("movement-frames") => match args.get(1) {
            Some(dir) => movement_frames(PathBuf::from(dir), args.get(2).and_then(|a| a.parse().ok()).unwrap_or(60)),
            None => {
                eprintln!("usage: tools movement-frames DIR [SECONDS]");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: tools check-data [DIR] | templates | bench-move [UNITS] [SECONDS] | movement-frames DIR [SECONDS] | openings [MINUTES] | points [FILE...] [--lab] | fights | bench-fight [PER SIDE] | duel | duel-levels [NEW OLD] | plans | replay FILE... | teams [NAME...] [--check] | league [--teams A,B,...] [--bots BOT[,BOT]] [--games N] | mirror [--teams A,B,...] [--map MAP[,MAP]] [--seconds N] [--exchanged] | match [GAMES] [--a BOT] [--b BOT] [--seed N] [--minutes N] [--save DIR] [--one SETUP [--log]]");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))
}

/// What the pricing lab measured for the real units as they are (lab value), for
/// `points --lab`: `lab units`, 2026-12-06.
const LAB: [(&str, f64); 17] = [
    ("marine", 0.0439),
    ("scv", 0.0136),
    ("firebat", 0.0611),
    ("ghost", 0.0696),
    ("siege_tank", 0.1157),
    ("goliath", 0.1362),
    ("vulture", 0.0902),
    ("wraith", 0.1192),
    ("battlecruiser", 0.4846),
    ("drone", 0.0076),
    ("valkyrie", 0.0851),
    ("hydralisk", 0.0926),
    ("zergling", 0.0099),
    ("mutalisk", 0.0925),
    ("guardian", 0.1969),
    ("ultralisk", 0.2837),
    ("devourer", 0.0438),
];

fn points(args: &[String]) -> ExitCode {
    use autorts_sim::data::{RULES_TOML, TERRAN_TOML, ZERG_TOML};
    use autorts_sim::points::{Kind, Levers, Tree, report, unit_raw};
    let levers = Levers::standard();
    let rules = Rules::parse(RULES_TOML).expect("rules");
    let lab = args.iter().any(|a| a == "--lab");
    let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let mut factions = Vec::new();
    if paths.is_empty() {
        factions.push(Faction::parse(TERRAN_TOML).expect("terran"));
        factions.push(Faction::parse(ZERG_TOML).expect("zerg"));
    }
    for p in paths {
        match read(Path::new(p)).and_then(|t| Faction::parse(&t).map_err(|e| format!("{p}: {e}"))) {
            Ok(f) => factions.push(f),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let name = |id: &str| id.replace('_', " ");
    if lab {
        // Both relative to the Marine, with free forms in, as the lab's bot uses them.
        println!("| Unit | Formula ÷ lab |\n|---|---|");
        let none = Default::default();
        let mut combat = std::collections::BTreeMap::new();
        for f in &factions {
            let tree = Tree::new(f);
            for (id, _) in LAB {
                if f.unit(id).is_some() {
                    combat.insert(id, unit_raw(&levers, &tree, id, &none, &[]).0);
                }
            }
        }
        let Some(&marine) = combat.get("marine") else {
            eprintln!("--lab needs the Terran faction");
            return ExitCode::FAILURE;
        };
        let k = marine / LAB[0].1;
        for (id, v) in LAB {
            if let Some(c) = combat.get(id) {
                println!("| {} | {:.2} |", name(id), c / v / k);
            }
        }
        return ExitCode::SUCCESS;
    }
    let fractions = ["1", "2/3", "4/9", "8/27", "16/81"];
    for f in &factions {
        let r = report(&levers, f, &rules);
        let mut items: Vec<_> = r.items.iter().collect();
        items.sort_by(|a, b| b.points.total_cmp(&a.points));
        let total: f64 = items.iter().map(|i| i.points).sum();
        println!("\n## {}: team cost {:.0}\n", f.faction.name, r.team);
        println!("Items {:.0}, plus {:.0} for what's in play at the start.\n", r.team_items, r.team_start);
        let top: Vec<String> = items.iter().take(5).map(|i| format!("{:.0}", i.points)).collect();
        println!(
            "The sum of all {} items' points is {:.0}; the top five count {} at {}.\n",
            items.len(),
            total,
            top.join(", "),
            fractions[..top.len()].join(", ").replacen(", 16/81", " and 16/81", 1)
        );
        println!("| | Raw points (combat + abilities + roles) | Depth | Fair cost (matter+energy) | Actual cost | Discounts (resources × supply × time × depth) | Points | Notes |");
        println!("|---|---|---|---|---|---|---|---|");
        for i in items {
            let d = &i.discount;
            let raw = if i.kind == Kind::Research {
                let t: Vec<String> = i.touched.iter().map(|t| name(t)).collect();
                format!("{:.0} (improves {})", i.raw, if t.is_empty() { "nothing priced".into() } else { t.join(", ") })
            } else {
                format!("{:.0} ({:.0} + {:.0} + {:.0})", i.raw, i.combat, i.abilities, i.roles)
            };
            let id = if i.levels > 1 { format!("{} x{}", name(&i.id), i.levels) } else { name(&i.id) };
            let parts: Vec<String> = d.parts.iter().map(|p| format!("{p:.2}")).collect();
            let notes: Vec<String> = i.flags.iter().map(|f| f.to_string()).collect();
            println!(
                "| {id} | {raw} | {} | {:.0}+{:.0} | {}+{} | {} | {:.0} | {} |",
                i.depth,
                d.min_matter,
                d.min_energy,
                i.cost.matter,
                i.cost.energy,
                parts.join(" × "),
                i.points,
                notes.join("; ")
            );
        }
    }
    ExitCode::SUCCESS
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
    files.retain(|p| p.extension().is_some_and(|x| x == "toml") && p.file_name().is_some_and(|n| n != "rules.toml" && n != "points.toml"));
    if let Err(e) = read(&dir.join("points.toml")).and_then(|t| autorts_sim::points::Levers::parse(&t).map_err(|e| format!("points.toml: {e}"))) {
        problems.push(e);
    }
    files.sort();
    let mut summary = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match read(path).and_then(|t| Faction::parse(&t).map_err(|e| format!("{name}: {e}"))) {
            Ok(f) => {
                summary.push(format!("{} ({} units, {} buildings)", f.faction.name, f.units.len(), f.buildings.len()));
                problems.extend(check_faction(&f, &rules).into_iter().map(|p| format!("{name}: {p}")));
                // Nothing that fights much starts in play (Henry, 2026-12-09).
                let rep = autorts_sim::points::report(&autorts_sim::points::Levers::standard(), &f, &rules);
                for (_, _, n, combat, most) in autorts_sim::templates::fights_at_start(&rep) {
                    problems.push(format!("{name}: {n} starts in play with {combat:.1} combat points, over {most}"));
                }
            }
            Err(e) => problems.push(e),
        }
    }
    // The socket templates: sound, every item in a socket, and nothing worth
    // more than its socket allows.
    let levers = autorts_sim::points::Levers::standard();
    let mut tfiles: Vec<PathBuf> = Vec::new();
    for sub in ["templates", "templates/examples"] {
        tfiles.extend(std::fs::read_dir(dir.join(sub)).map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect::<Vec<_>>()).unwrap_or_default());
    }
    tfiles.sort();
    for path in &tfiles {
        let name = path.strip_prefix(&dir).unwrap_or(path).display().to_string();
        // A base is checked with every socket filled.
        match read(path).and_then(|t| Faction::parse(&t).map_err(|e| format!("{name}: {e}"))).map(|f| {
            let mut full = f.clone();
            for n in autorts_sim::templates::all_nodes(&f) {
                autorts_sim::templates::set_empty(&mut full, &n, false);
            }
            full
        }) {
            Ok(f) => {
                summary.push(format!("template {} ({} units, {} buildings)", f.faction.name, f.units.len(), f.buildings.len()));
                problems.extend(check_faction(&f, &rules).into_iter().filter(|p| p.kind != autorts_sim::check::Kind::CostRule).map(|p| format!("{name}: {p}")));
                if f.faction.template.is_none() {
                    problems.push(format!("{name}: not marked as a template"));
                }
                let socketed = autorts_sim::templates::sockets(&f).len();
                let items = f.units.len() + f.buildings.iter().map(|b| 1 + b.research.len()).sum::<usize>();
                if socketed != items {
                    problems.push(format!("{name}: {} of {items} items have no socket", items - socketed));
                }
                let rep = autorts_sim::points::report(&levers, &f, &rules);
                for (_, _, n, pts, max) in autorts_sim::templates::over(&f, &rep) {
                    problems.push(format!("{name}: {n} is worth {pts:.1}, over its socket's {max}"));
                }
                for (_, _, n, combat, most) in autorts_sim::templates::fights_at_start(&rep) {
                    problems.push(format!("{name}: {n} starts in play with {combat:.1} combat points, over {most}"));
                }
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

/// Makes the socket templates in `data/templates/` (see
/// `autorts_sim::templates`): Brood War's Terran and Zerg from the factions in
/// `data/`, the others from their outlines.
fn templates() -> ExitCode {
    use autorts_sim::templates::{brood_war_zerg, fit, from_outline, from_real};
    let levers = autorts_sim::points::Levers::standard();
    let rules = Rules::parse(autorts_sim::data::RULES_TOML).expect("rules");
    let terran = Faction::parse(autorts_sim::data::TERRAN_TOML).expect("terran");
    let zerg = Faction::parse(autorts_sim::data::ZERG_TOML).expect("zerg");
    let header = |from: &str| format!("# A socket template, made by `cargo run -p autorts-tools -- templates` from {from}.\n# Don't edit it by hand: change that, and make it again.\n\n");
    let mut made: Vec<(&str, Faction, String)> = vec![
        (
            "brood_war_terran",
            from_real(&terran, "Brood War Terran", "StarCraft: Brood War (1998), the Terran: versatile infantry, vehicles from the Factory and ships from the Starport, each with an add-on; SCVs that stay to build.", "Brood War", &levers, &rules),
            header("data/terran.toml"),
        ),
        (
            "brood_war_zerg",
            from_real(&brood_war_zerg(&zerg), "Brood War Zerg", "StarCraft: Brood War (1998), the Zerg: everything hatches at the Hatchery, which upgrades into a Lair and a Hive; Drones are used up by what they build; Overlords give supply.", "Brood War", &levers, &rules),
            header("data/zerg.toml, with Lair, Hive and Greater Spire as upgrades"),
        ),
    ];
    for name in ["brood_war_protoss", "warcraft_3_human"] {
        let path = format!("data/templates/outlines/{name}.toml");
        match read(Path::new(&path)).and_then(|t| from_outline(&t, &levers, &rules).map_err(|e| format!("{path}: {e}"))) {
            Ok(f) => made.push((name, f, header(&path))),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let mut raised: Vec<Vec<String>> = Vec::new();
    for (_, f, _) in &mut made {
        raised.push(fit(f, &levers, &rules));
    }
    // The openings to start with, cut from the full examples, come first.
    let mut openings: Vec<(String, Faction, String)> = Vec::new();
    for (from, keep, name, about) in autorts_sim::templates::OPENINGS {
        let Some((file, full, _)) = made.iter().find(|(_, f, _)| f.faction.name == from) else {
            eprintln!("no example {from} to cut an opening from");
            return ExitCode::FAILURE;
        };
        let mut f = autorts_sim::templates::opening(full, keep, name, about);
        let items = f.units.len() + f.buildings.iter().map(|b| 1 + b.research.len()).sum::<usize>();
        if items != keep.len() {
            eprintln!("{name}: kept {items} items of the {} asked for", keep.len());
            return ExitCode::FAILURE;
        }
        raised.insert(openings.len(), fit(&mut f, &levers, &rules));
        openings.push((format!("{file}_opening"), f, header(&format!("data/templates/examples/{file}.toml, cut down to its opening"))));
    }
    let made: Vec<(String, Faction, String)> = openings.into_iter().chain(made.into_iter().map(|(n, f, h)| (n.to_string(), f, h))).collect();
    let mut ok = true;
    for (i, ((name, f, head), raised)) in made.into_iter().zip(raised).enumerate() {
        let problems: Vec<String> = check_faction(&f, &rules).into_iter().filter(|p| p.kind != autorts_sim::check::Kind::CostRule).map(|p| p.to_string()).collect();
        // The base in its shape, with every socket empty.
        let (shape, about) = autorts_sim::templates::SHAPES[i];
        let base = autorts_sim::templates::abstract_base(&f, shape, about);
        let bpath = format!("data/templates/{}.toml", shape.to_lowercase().replace([' ', '-'], "_"));
        let bhead = format!("# A socket base, made by `cargo run -p autorts-tools -- templates` from the example {name}.\n# Don't edit it by hand: change that, and make it again.\n\n");
        if let Err(e) = std::fs::write(&bpath, format!("{bhead}{}", base.to_toml())) {
            eprintln!("can't write {bpath}: {e}");
            return ExitCode::FAILURE;
        }
        println!("{bpath}: the base \"{shape}\"");
        let path = format!("data/templates/examples/{name}.toml");
        if let Err(e) = std::fs::write(&path, format!("{head}{}", f.to_toml())) {
            eprintln!("can't write {path}: {e}");
            return ExitCode::FAILURE;
        }
        println!("{path}: {} units, {} buildings; costs raised to fit: {}", f.units.len(), f.buildings.len(), if raised.is_empty() { "none".to_string() } else { raised.join(", ") });
        for p in &problems {
            println!("  problem: {p}");
            ok = false;
        }
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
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

/// Plays bot A against bot B over many matches: every pairing of factions, from
/// both starts, with a different seed each time. Stalled matches are saved as
/// replays. With `--one SETUP`, plays one match (a replay) and reports on it.
fn matches(args: &[String]) -> ExitCode {
    use autorts_bot::matches::{Outcome, Setup};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let mut games = 200usize;
    let (mut a, mut b) = ("v0".to_string(), "ref0".to_string());
    let mut seed = 1u64;
    let mut minutes = 40u32;
    let mut save = PathBuf::from("replays");
    let mut one: Option<String> = None;
    let mut log = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().unwrap_or_default();
        match arg.as_str() {
            "--a" => a = value(),
            "--b" => b = value(),
            "--seed" => seed = value().parse().unwrap_or(1),
            "--minutes" => minutes = value().parse().unwrap_or(40),
            "--save" => save = value().into(),
            "--one" => one = Some(value()),
            "--log" => log = true,
            n => match n.parse() {
                Ok(n) => games = n,
                Err(_) => {
                    eprintln!("match: unknown option {n}");
                    return ExitCode::FAILURE;
                }
            },
        }
    }
    if let Some(line) = one {
        // A file holding the setup, or the setup itself.
        let line = std::fs::read_to_string(&line).unwrap_or(line);
        return match Setup::from_line(line.trim()).and_then(|s| one_match(&s, log)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("match: {e}");
                ExitCode::FAILURE
            }
        };
    }
    const NAMES: [&str; 2] = ["Terran", "Zerg"];
    // The eight ways to pair them up: A's faction, B's faction, and A's start.
    let configs: Vec<(usize, usize, u8)> = (0..2).flat_map(|fa| (0..2).flat_map(move |fb| (1..=2u8).map(move |start| (fa, fb, start)))).collect();
    let setups: Vec<(usize, Setup)> = (0..games)
        .map(|i| {
            let c = i % configs.len();
            let (fa, fb, start) = configs[c];
            let (factions, bots) = if start == 1 { ([fa, fb], [a.clone(), b.clone()]) } else { ([fb, fa], [b.clone(), a.clone()]) };
            (c, Setup { factions, bots, seed: seed + i as u64, max_minutes: minutes, custom: [None, None], map: Default::default() })
        })
        .collect();
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    type Played = (usize, Setup, Result<Outcome, String>);
    let results: Mutex<Vec<Played>> = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((c, setup)) = setups.get(i) else { break };
                    let r = setup.play();
                    results.lock().unwrap().push((*c, setup.clone(), r));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|r| r.1.seed);
    // wins, losses, stalls, and total minutes, for each pairing.
    let mut table = vec![(0u32, 0u32, 0u32, 0.0f64); configs.len()];
    let mut stalled = Vec::new();
    let mut lost = Vec::new();
    for (c, setup, r) in &results {
        let o = match r {
            Ok(o) => o,
            Err(e) => {
                eprintln!("match: {e}");
                return ExitCode::FAILURE;
            }
        };
        let a_player = configs[*c].2;
        let t = &mut table[*c];
        match o.winner {
            Some(w) if w == a_player => t.0 += 1,
            Some(_) => {
                t.1 += 1;
                lost.push(setup.to_line());
            }
            None => {
                t.2 += 1;
                stalled.push(setup.clone());
            }
        }
        t.3 += o.minutes();
    }
    println!("{a} against {b}: {games} matches, {:.0} s real", started.elapsed().as_secs_f64());
    for (c, (fa, fb, start)) in configs.iter().enumerate() {
        let (w, l, s, mins) = table[c];
        let n = (w + l + s).max(1);
        println!(
            "  {a} as {:<6} from start {start} against {b} as {:<6}: {w:>3} won, {l:>3} lost, {s:>2} stalled, {:.1} min on average",
            NAMES[*fa],
            NAMES[*fb],
            mins / n as f64
        );
    }
    let sum = |pick: &dyn Fn(&(usize, usize, u8)) -> bool| {
        let (mut w, mut n) = (0, 0);
        for (c, cfg) in configs.iter().enumerate() {
            if pick(cfg) {
                w += table[c].0;
                n += table[c].0 + table[c].1 + table[c].2;
            }
        }
        (w, n, 100.0 * w as f64 / n.max(1) as f64)
    };
    let line = |what: &str, (w, n, pct): (u32, u32, f64)| println!("  {what}: {w} of {n} ({pct:.0}%)");
    line(&format!("{a} won, overall"), sum(&|_| true));
    for (f, name) in NAMES.iter().enumerate() {
        line(&format!("as {name}"), sum(&|c| c.0 == f));
    }
    for start in 1..=2u8 {
        line(&format!("from start {start}"), sum(&|c| c.2 == start));
    }
    for l in &lost {
        println!("  lost: {l}");
    }
    if stalled.is_empty() {
        println!("  no match stalled");
    } else {
        let _ = std::fs::create_dir_all(&save);
        for s in &stalled {
            let path = save.join(format!("stalled-{}.txt", s.seed));
            match std::fs::write(&path, s.to_line() + "\n") {
                Ok(()) => println!("  stalled: saved {}", path.display()),
                Err(e) => println!("  stalled: {} (couldn't save: {e})", s.to_line()),
            }
        }
    }
    ExitCode::SUCCESS
}

/// Plays matches between decks drafted by chance, the newest bot on both sides, and says
/// how each went: `tools cards [MATCHES] [--from SEED] [--swapped] [--log]`.
fn cards(args: &[String]) -> ExitCode {
    use autorts_sim::cards::{self, Deck};
    let log = args.iter().any(|a| a == "--log");
    let swapped = args.iter().any(|a| a == "--swapped");
    let from: u64 = args.iter().position(|a| a == "--from").and_then(|i| args.get(i + 1)).and_then(|a| a.parse().ok()).unwrap_or(1);
    let n: u64 = args.first().and_then(|a| a.parse().ok()).unwrap_or(1);
    let name = |d: &Deck| {
        let list: Vec<String> = d.cards.iter().map(|c| format!("{} ({})", c.name(), c.rarity().word())).collect();
        format!("{}: {} + {}", cards::setups()[d.setup].name, d.worker, list.join(", "))
    };
    for seed in from..from + n {
        let mut decks = [Deck::drafted(seed * 2), Deck::drafted(seed * 2 + 1)];
        if swapped {
            decks.swap(0, 1);
        }
        let mut setup = autorts_bot::matches::Setup::new([0, 0], ["v5", "v5"], seed, 40);
        for (i, d) in decks.iter().enumerate() {
            println!("player {}: {}", i + 1, name(d));
            match cards::faction(d) {
                Ok(f) => setup.custom[i] = Some(f.to_toml()),
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        if let Err(e) = one_match(&setup, log) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Plays one match and reports on it; with `log`, minute by minute.
fn one_match(setup: &autorts_bot::matches::Setup, log: bool) -> Result<(), String> {
    use autorts_bot::matches::{outcome, step};
    let (mut g, mut bots) = setup.start()?;
    let limit = setup.max_minutes as u64 * 60 * TICKS_PER_SECOND as u64;
    let started = Instant::now();
    let mut winner = None;
    while g.world.tick < limit && winner.is_none() {
        step(&mut g, &mut bots);
        if g.world.tick.is_multiple_of(TICKS_PER_SECOND as u64) {
            winner = g.winner();
        }
        if log && std::env::var("PLAN5").is_ok() && g.world.tick.is_multiple_of(30 * TICKS_PER_SECOND as u64) {
            println!("== {}:{:02}", g.world.tick / (60 * TICKS_PER_SECOND as u64), g.world.tick / TICKS_PER_SECOND as u64 % 60);
            for (i, b) in bots.iter().enumerate() {
                let p = &g.players[i];
                let me = b.player;
                let count = |f: &dyn Fn(usize) -> bool| g.world.units.iter().filter(|u| u.owner == me && f(u.kind)).count();
                let workers = count(&|k| !g.units[k].gather.is_empty());
                let on_energy = g.jobs.iter().filter(|(id, r)| **r == autorts_sim::data::Resource::Energy && g.world.unit(**id).is_some_and(|u| u.owner == me)).count();
                let mut army = String::new();
                let mut worth = 0;
                for k in 0..g.units.len() {
                    if g.units[k].gather.is_empty() {
                        let n = count(&|x| x == k);
                        if n > 0 {
                            army += &format!("{}x{} ", g.world.kinds[k].id, n);
                            worth += n as u32 * autorts_bot::planner::worth(&g, k);
                        }
                    }
                }
                let mut places = String::new();
                for k in 0..g.building_kinds.len() {
                    let n = g.buildings.iter().filter(|x| x.owner == me && x.kind == k).count();
                    if n > 0 {
                        let up: Vec<_> = g.buildings.iter().filter(|x| x.owner == me && x.kind == k && x.complete).collect();
                        let slots = up.len() * g.building_kinds[k].slots as usize;
                        let busy: usize = up.iter().map(|x| x.active.len()).sum();
                        places += &format!("{}x{}", g.building_kinds[k].id, n);
                        if !g.building_kinds[k].trains.is_empty() {
                            places += &format!("({busy}/{slots})");
                        }
                        places += " ";
                    }
                }
                println!(" {:<6} {me}: got {}/{} bank {}/{} sup {}/{} w {workers} (e {on_energy}) lost {} worth {worth} [{}] | {} | {}", b.name, p.gathered_matter_milli / 1000, p.gathered_energy_milli / 1000, p.matter(), p.energy(), p.supply_used2 / 2, p.supply_cap2 / 2, p.lost, army.trim(), places.trim(), b.plan_says(&g));
            }
        }
        if log && g.world.tick.is_multiple_of(60 * TICKS_PER_SECOND as u64) {
            print!("{:>3} min", g.world.tick / (60 * TICKS_PER_SECOND as u64));
            for (i, b) in bots.iter().enumerate() {
                let p = &g.players[i];
                let workers = g.world.units.iter().filter(|u| u.owner == b.player && !g.units[u.kind].gather.is_empty()).count();
                let army: Vec<u32> = g.world.units.iter().filter(|u| u.owner == b.player && g.units[u.kind].gather.is_empty() && b.intel.power[u.kind] > 0).map(|u| u.id).collect();
                let power: i64 = army.iter().map(|&id| b.intel.unit_power(&g, id)).sum();
                let buildings = g.buildings.iter().filter(|x| x.owner == b.player).count();
                let mode = b.tactics.as_ref().map_or(String::new(), |t| {
                    let tried = t.last_tried.map_or(String::new(), |p| format!(" tried -{}/{} vs -{}/{}", p.mine_lost, p.mine, p.theirs_lost, p.theirs));
                    format!(" {:?}{tried}", t.mode)
                });
                let making: Vec<String> = b.army_plan().iter().map(|(k, s)| format!("{} {}", g.world.kinds[*k].id, s)).collect();
                let mode = format!("{mode}, making {}", making.join(" "));
                print!(
                    "  |  {} {}: {} workers, {} army ({}), {} buildings, {}/{} matter/energy, supply {}/{}, lost {}{}",
                    b.name,
                    b.player,
                    workers,
                    army.len(),
                    power,
                    buildings,
                    p.matter(),
                    p.energy(),
                    p.supply_used2 / 2,
                    p.supply_cap2 / 2,
                    p.lost,
                    mode
                );
            }
            println!();
        }
    }
    let o = outcome(&g, winner);
    println!(
        "{}: {} after {:.1} min ({:.1} s real); units lost: {} and {}; state {:016x}",
        setup.to_line(),
        match o.winner {
            Some(w) => format!("player {w} ({}) won", setup.bots[w as usize - 1]),
            None => "stalled".to_string(),
        },
        o.minutes(),
        started.elapsed().as_secs_f64(),
        o.lost[0],
        o.lost[1],
        o.hash
    );
    Ok(())
}

/// Checks replays: plays each through without graphics and says whether it
/// comes out as it was recorded, with what the person in it did.
fn replays(files: &[String]) -> ExitCode {
    use autorts_bot::replay::{Command, Replay};
    if files.is_empty() {
        eprintln!("usage: tools replay FILE...");
        return ExitCode::FAILURE;
    }
    let mut ok = true;
    for f in files {
        let r = match Replay::load(f) {
            Ok(r) => r,
            Err(e) => {
                println!("{f}: {e}");
                ok = false;
                continue;
            }
        };
        println!("{f}: {} (build {}), people: {:?}, {} orders", r.setup.to_line(), r.build, r.humans, r.entries.len());
        let mut counts = std::collections::BTreeMap::new();
        for e in &r.entries {
            let what = match &e.command {
                Command::Build { .. } => "build",
                Command::Train { .. } => "train",
                Command::Research { .. } => "research",
                Command::Upgrade { .. } => "upgrade",
                Command::Change { .. } => "change",
                Command::Job { .. } => "job",
                Command::Scout { .. } => "scout",
                Command::Automate { .. } => "automate",
            };
            *counts.entry(what).or_insert(0) += 1;
        }
        println!("  orders by kind: {counts:?}");
        match (r.play_through(), &r.end) {
            (Ok(out), Some(end)) => {
                let same = out.hash == end.hash && out.ticks == end.tick;
                ok &= same;
                println!(
                    "  ended at {:.1} min, winner {:?}; replayed: {}",
                    end.tick as f64 / 1440.0,
                    end.winner,
                    if same { "the same".to_string() } else { format!("DIFFERENT (hash {:016x} at tick {})", out.hash, out.ticks) }
                );
            }
            (Ok(out), None) => println!("  no end recorded (cut short); the bots played on to {:.1} min, winner {:?}", out.minutes(), out.winner),
            (Err(e), _) => {
                ok = false;
                println!("  can't play it: {e}");
            }
        }
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The build order the bot works out for each faction, for bot v0 and for
/// reference bot 0.
fn plans() -> ExitCode {
    use autorts_bot::planner::{Composer, Style, describe, plan};
    let g = autorts_sim::game::Game::on_demo_map(&[0, 1]);
    for (faction, name) in g.factions.iter().enumerate().map(|(i, f)| (i, f.faction.name.clone())) {
        for (style, bot) in [(Style::Full, "bot v0"), (Style::Simple, "reference bot 0")] {
            println!("{name}, {bot}:");
            for line in describe(&g, &plan(&g, faction, style)).lines() {
                println!("  {line}");
            }
            if style == Style::Full {
                // What it switches to once it has seen the enemy's army: here, as if
                // it had every building, against each unit the other faction trains.
                let me = g.players.iter().position(|p| p.faction == faction).unwrap() as u8 + 1;
                let mut composer = Composer::new(&g, me);
                let all: std::collections::BTreeSet<usize> = (0..g.building_kinds.len()).collect();
                println!("  once it has seen the enemy's army, it makes what does best against it in practice fights. With every building up:");
                for e in (0..g.units.len()).filter(|&k| g.units[k].faction != faction && g.units[k].gather.is_empty() && !g.combat_kinds[k].attacks.is_empty() && g.building_kinds.iter().any(|b| b.trains.contains(&k))) {
                    let Some(c) = composer.compose(&g, &[(e, 1000)], &all, &all) else { continue };
                    let army = c.army;
                    let shares: u32 = army.iter().map(|a| a.1).sum::<u32>().max(1);
                    let text: Vec<String> = army.iter().map(|(k, s)| format!("{} {}%", g.world.kinds[*k].name, s * 100 / shares)).collect();
                    println!("    against {}: {}", g.world.kinds[e].name, text.join(", "));
                }
            }
            println!();
        }
    }
    ExitCode::SUCCESS
}

/// Fights with the tactical layer on both sides, one a level above the other
/// (default 3 against 2), each fight both ways round: the share of its
/// starting health each level has left, on average, and its wins.
fn duel_levels(args: &[String]) -> ExitCode {
    use autorts_bot::duel::duel_levels;
    let (new, old): (u8, u8) = (args.first().and_then(|a| a.parse().ok()).unwrap_or(3), args.get(1).and_then(|a| a.parse().ok()).unwrap_or(2));
    let base = autorts_sim::game::Game::on_demo_map(&[0, 1]);
    type F<'a> = &'a [(&'a str, u32)];
    let fights: &[(&str, F, F)] = &[
        ("12 Marines each", &[("marine", 12)], &[("marine", 12)]),
        ("12 Hydralisks each", &[("hydralisk", 12)], &[("hydralisk", 12)]),
        ("24 Zerglings each", &[("zergling", 24)], &[("zergling", 24)]),
        ("12 Marines vs 14 Zerglings", &[("marine", 12)], &[("zergling", 14)]),
        ("10 Marines, 2 Medics vs 7 Hydralisks", &[("marine", 10), ("medic", 2)], &[("hydralisk", 7)]),
        ("8 Marines, 4 Firebats vs 6 Hydralisks, 8 Zerglings", &[("marine", 8), ("firebat", 4)], &[("hydralisk", 6), ("zergling", 8)]),
        ("4 Tanks, 8 Marines vs 14 Hydralisks, 16 Zerglings", &[("siege_tank", 4), ("marine", 8)], &[("hydralisk", 14), ("zergling", 16)]),
        ("6 Goliaths, 6 Marines vs 8 Mutalisks, 8 Hydralisks", &[("goliath", 6), ("marine", 6)], &[("mutalisk", 8), ("hydralisk", 8)]),
        ("8 Vultures vs 7 Hydralisks", &[("vulture", 8)], &[("hydralisk", 7)]),
        ("2 Battlecruisers, 6 Marines vs 8 Hydralisks, 2 Mutalisks", &[("battlecruiser", 2), ("marine", 6)], &[("hydralisk", 8), ("mutalisk", 2)]),
        ("3 Ultralisks, 12 Zerglings vs 8 Tanks, 14 Marines", &[("ultralisk", 3), ("zergling", 12)], &[("siege_tank", 8), ("marine", 14)]),
        ("3 Lurkers, 8 Zerglings vs 20 Marines, 3 Medics", &[("lurker", 3), ("zergling", 8)], &[("marine", 20), ("medic", 3)]),
        // Kiting: longer reach against something a little faster.
        ("10 Marines vs 6 Firebats", &[("marine", 10)], &[("firebat", 6)]),
        ("8 Hydralisks vs 8 Firebats", &[("hydralisk", 8)], &[("firebat", 8)]),
        ("5 Goliaths vs 20 Zerglings", &[("goliath", 5)], &[("zergling", 20)]),
        ("6 Goliaths vs 12 Marines", &[("goliath", 6)], &[("marine", 12)]),
        ("8 Hydralisks vs 2 Ultralisks", &[("hydralisk", 8)], &[("ultralisk", 2)]),
        // Longer reach against something that shoots.
        ("2 Battlecruisers vs 14 Marines", &[("battlecruiser", 2)], &[("marine", 14)]),
        ("4 Guardians vs 7 Hydralisks", &[("guardian", 4)], &[("hydralisk", 7)]),
        ("8 Ghosts vs 6 Hydralisks", &[("ghost", 8)], &[("hydralisk", 6)]),
    ];
    const TRIALS: u64 = 24;
    let kinds = |side: F| -> Vec<(usize, u32)> { side.iter().map(|(id, n)| (base.world.kind_index(id).unwrap_or_else(|| panic!("no unit kind {id}")), *n)).collect() };
    println!("{:<58} {:>22} {:>22}", format!("health left, level {new} : level {old} (level {new}'s wins)"), "new on the west", "new on the east");
    let (mut tn, mut to, mut n) = (0.0, 0.0, 0);
    for (name, west, east) in fights {
        let mut cells = Vec::new();
        for new_west in [true, false] {
            let (mut hn, mut ho, mut wins) = (0u32, 0u32, 0u32);
            for trial in 0..TRIALS {
                let levels = if new_west { [new, old] } else { [old, new] };
                let r = duel_levels(&base, &kinds(west), &kinds(east), levels, trial, 90);
                let (i, j) = if new_west { (0, 1) } else { (1, 0) };
                hn += r.health[i];
                ho += r.health[j];
                wins += (r.winner == Some(i as u8 + 1)) as u32;
            }
            let (a, b) = (hn as f64 / TRIALS as f64 / 10.0, ho as f64 / TRIALS as f64 / 10.0);
            tn += a;
            to += b;
            n += 1;
            cells.push(format!("{a:.0}% : {b:.0}% ({wins}/{TRIALS})"));
        }
        println!("{:<58} {:>22} {:>22}", name, cells[0], cells[1]);
    }
    println!("{:<58} {:>22}", "all fights", format!("{:.1}% : {:.1}%", tn / n as f64, to / n as f64));
    ExitCode::SUCCESS
}

/// Even fights on a flat field, with the tactical layer running one side and the
/// units' own reflexes the other; then the same with the sides swapped. Shows
/// what the tactical layer's small decisions are worth.
fn duels() -> ExitCode {
    use autorts_bot::duel::{Side, Switches, duel};
    let fights: &[(&str, Side, Side)] = &[
        ("12 Marines each", &[("marine", 12)], &[("marine", 12)]),
        ("24 Zerglings each", &[("zergling", 24)], &[("zergling", 24)]),
        ("12 Hydralisks each", &[("hydralisk", 12)], &[("hydralisk", 12)]),
        ("12 Marines vs 20 Zerglings", &[("marine", 12)], &[("zergling", 20)]),
        ("10 Marines and 2 Medics each", &[("marine", 10), ("medic", 2)], &[("marine", 10), ("medic", 2)]),
        ("8 Firebats vs 24 Zerglings", &[("firebat", 8)], &[("zergling", 24)]),
        ("4 Siege Tanks and 8 Marines vs 14 Hydralisks and 16 Zerglings", &[("siege_tank", 4), ("marine", 8)], &[("hydralisk", 14), ("zergling", 16)]),
        ("6 Vultures vs 20 Zerglings", &[("vulture", 6)], &[("zergling", 20)]),
        ("8 Mutalisks vs 10 Marines", &[("mutalisk", 8)], &[("marine", 10)]),
        ("8 Vultures vs 12 Hydralisks", &[("vulture", 8)], &[("hydralisk", 12)]),
        ("2 Battlecruisers vs 12 Hydralisks", &[("battlecruiser", 2)], &[("hydralisk", 12)]),
        ("3 Lurkers and 8 Zerglings vs 14 Marines", &[("lurker", 3), ("zergling", 8)], &[("marine", 14)]),
    ];
    const TRIALS: u64 = 24;
    // Switches, to see what each decision is worth on its own.
    let sw = Switches {
        pull_back: std::env::var("NO_PULL").is_err(),
        focus: std::env::var("NO_FOCUS").is_err(),
        kite: std::env::var("NO_KITE").is_err(),
        swap_sides: std::env::var("SWAP_SIDES").is_ok(),
        level: std::env::var("LEVEL").ok().and_then(|l| l.parse().ok()).unwrap_or(0),
        even: false,
    };
    println!("{:<62} {:>24} {:>24} {:>24}", "average units left, west : east (west's wins)", "reflexes only", "tactics west", "tactics east");
    for (name, west, east) in fights {
        let mut cells = Vec::new();
        for who in [0u8, 1, 2] {
            let (mut wl, mut el, mut wins) = (0usize, 0usize, 0u32);
            for trial in 0..TRIALS {
                let r = duel(west, east, who, trial, sw);
                wl += r.left[0];
                el += r.left[1];
                wins += (r.winner == Some(1)) as u32;
            }
            cells.push(format!("{:.1} : {:.1} ({}/{})", wl as f64 / TRIALS as f64, el as f64 / TRIALS as f64, wins, TRIALS));
        }
        println!("{:<62} {:>24} {:>24} {:>24}", name, cells[0], cells[1], cells[2]);
    }
    ExitCode::SUCCESS
}

