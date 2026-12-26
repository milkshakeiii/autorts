//! `tools teams`: makes the designed teams' faction files (`data/teams/*.toml`)
//! from their outlines (`data/teams/outlines/*.toml`), with every cost at its
//! minimum or above, checks them, and prints what each costs.

use std::path::Path;
use std::process::ExitCode;

use autorts_sim::check::check_faction;
use autorts_sim::data::{Faction, RULES_TOML, Rules};
use autorts_sim::test_factions::{TERRAN_TOML, ZERG_TOML};
use autorts_sim::points::{Levers, report, snap_costs};

use autorts_sim::teams::BUDGET;

pub fn teams(args: &[String]) -> ExitCode {
    let levers = Levers::standard();
    let rules = Rules::parse(RULES_TOML).expect("rules");
    let dir = Path::new("data/teams");
    let write = !args.iter().any(|a| a == "--check");
    let only: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let mut bad = false;
    let mut rows: Vec<(String, f64, f64, f64, String, usize)> = Vec::new();
    // The two test factions, with their costs raised, for comparison.
    for (name, text) in [("terran (minimums)", TERRAN_TOML), ("zerg (minimums)", ZERG_TOML)] {
        let mut f = Faction::parse(text).expect("built in");
        snap_costs(&levers, &mut f, &rules);
        rows.push(row(name, &f, &levers, &rules));
    }
    for path in crate::league::teams_in(&dir.join("outlines")) {
        let stem = Path::new(&path).file_stem().unwrap().to_string_lossy().into_owned();
        if !only.is_empty() && !only.iter().any(|o| **o == stem) {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{path}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let (f, _raised) = match autorts_sim::teams::from_outline(&text, &levers, &rules) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{path}: {e}");
                bad = true;
                continue;
            }
        };
        for p in check_faction(&f, &rules).into_iter().filter(|p| p.kind != autorts_sim::check::Kind::CostRule) {
            eprintln!("{stem}: {}", p.message);
            bad = true;
        }
        let rep = report(&levers, &f, &rules);
        for it in rep.items.iter().filter(|i| i.breaks_rules()) {
            let flags: Vec<String> = it.flags.iter().filter(|x| x.breaks_rule()).map(|x| x.to_string()).collect();
            eprintln!("{stem}: {} breaks a points rule: {}", it.name, flags.join("; "));
            bad = true;
        }
        if write {
            let out = dir.join(format!("{stem}.toml"));
            if let Err(e) = std::fs::write(&out, autorts_sim::teams::header(&path) + &f.to_toml()) {
                eprintln!("{}: {e}", out.display());
                return ExitCode::FAILURE;
            }
        }
        rows.push(row(&stem, &f, &levers, &rules));
    }
    println!("| Team | Team cost | Items | Start | Units | Biggest |\n|---|---|---|---|---|---|");
    for (name, team, items, start, biggest, units) in &rows {
        let over = if *team > BUDGET + 0.5 && !name.contains("minimums") { " (OVER)" } else { "" };
        println!("| {name} | {team:.0}{over} | {items:.0} | {start:.0} | {units} | {biggest} |");
    }
    if bad { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

fn row(name: &str, f: &Faction, levers: &Levers, rules: &Rules) -> (String, f64, f64, f64, String, usize) {
    let rep = report(levers, f, rules);
    let biggest: Vec<String> = rep.ranked(levers).iter().take(6).map(|(it, _)| format!("{} {:.0}", it.name, it.points)).collect();
    (name.to_string(), rep.team, rep.team_items, rep.team_start, biggest.join(", "), f.units.len())
}
