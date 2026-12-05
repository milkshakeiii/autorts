//! Auto-RTS command-line tools.
//!
//! `tools check-data [DIR]`: checks `rules.toml` and every faction file in DIR
//! (default `data`). It prints each problem and exits with failure if there are any.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use autorts_sim::check::{check_faction, check_rules};
use autorts_sim::data::{Faction, Rules};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-data") => check_data(args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("data"))),
        _ => {
            eprintln!("usage: tools check-data [DIR]");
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
