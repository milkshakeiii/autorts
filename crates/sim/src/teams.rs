//! Teams designed under the points rules (Henry, 2026-12-11: "design new
//! teams according to the team points balance rules"), kept as short outlines
//! in `data/teams/outlines/` and made into whole faction files in `data/teams/`
//! by `tools teams`.
//!
//! An outline says only what makes an item what it is. Whatever it leaves out
//! is the army-building screen's plain unit or building, and every cost that
//! comes out under its minimum is raised to it, as the screen does (Henry,
//! 2026-12-07: "the costs should probably just snap to their minimums"). So an
//! outline that leaves a cost, a supply or a build time out gets the least the
//! rules allow, and one that names a higher one keeps it, with the discount
//! that brings.

use toml::Value;

use crate::data::{Faction, Rules};
use crate::edit;
use crate::points::{Levers, snap_costs};

/// The team cost every designed team is held to. *Claude's choice*
/// (2026-12-11): about what Brood War's Terran and Zerg come to once their
/// costs are raised to their minimums (413 and 456).
pub const BUDGET: f64 = 400.0;

/// The line that starts a made team's file.
pub fn header(outline_path: &str) -> String {
    format!("# A designed team, made by `cargo run -p autorts-tools -- teams` from {outline_path}.\n# Don't edit it by hand: change that, and make it again.\n\n")
}

/// The plain unit's and building's fields, as tables.
fn plain() -> Result<(toml::Table, toml::Table), String> {
    let mut f = edit::minimal_kit();
    let (u, b) = (edit::new_unit(&mut f), edit::new_building(&mut f));
    let table = |v: Result<Value, toml::ser::Error>| -> Result<toml::Table, String> { Ok(v.map_err(|e| e.to_string())?.as_table().cloned().unwrap_or_default()) };
    Ok((table(Value::try_from(f.unit(&u).expect("the plain unit")))?, table(Value::try_from(f.building(&b).expect("the plain building")))?))
}

/// The faction an outline describes, before its costs are raised: each unit,
/// building and research line gets the plain contents for whatever the
/// outline doesn't say.
pub fn filled(text: &str) -> Result<Faction, String> {
    let mut v: Value = toml::from_str(text).map_err(|e| e.to_string())?;
    let (pu, pb) = plain()?;
    let fill = |base: &toml::Table, t: &mut Value| {
        if let Some(t) = t.as_table_mut() {
            // Costs left out are the least the rules allow: they start from
            // next to nothing and get raised.
            let cheapest: [(&str, Value); 3] = [("cost", toml::from_str::<Value>("matter = 1").unwrap()), ("build_time", Value::Float(3.0)), ("supply", Value::Float(0.5))];
            for (k, x) in cheapest {
                if base.contains_key(k) && !t.contains_key(k) {
                    t.insert(k.into(), x);
                }
            }
            for (k, x) in base {
                if !t.contains_key(k) && k != "id" && k != "name" {
                    t.insert(k.clone(), x.clone());
                }
            }
            // A unit that can't move has no way of moving.
            if t.get("speed").and_then(Value::as_float).or(t.get("speed").and_then(Value::as_integer).map(|i| i as f64)) == Some(0.0) {
                t.insert("movement".into(), Value::Array(Vec::new()));
            }
        }
    };
    let root = v.as_table_mut().ok_or("not a table")?;
    if let Some(Value::Array(us)) = root.get_mut("unit") {
        for u in us {
            fill(&pu, u);
        }
    }
    if let Some(Value::Array(bs)) = root.get_mut("building") {
        for b in bs {
            fill(&pb, b);
            if let Some(Value::Array(rs)) = b.as_table_mut().and_then(|t| t.get_mut("research")) {
                for r in rs {
                    let t = r.as_table_mut().ok_or("a research line isn't a table")?;
                    t.entry("cost").or_insert_with(|| toml::from_str::<Value>("matter = 1").unwrap());
                    t.entry("time").or_insert(Value::Float(30.0));
                }
            }
        }
    }
    let text = toml::to_string(&v).map_err(|e| e.to_string())?;
    Faction::parse(&text).map_err(|e| e.to_string())
}

/// The team an outline describes: filled in, with every cost at its minimum
/// or above. Also what was raised.
pub fn from_outline(text: &str, levers: &Levers, rules: &Rules) -> Result<(Faction, Vec<String>), String> {
    let mut f = filled(text)?;
    let raised = snap_costs(levers, &mut f, rules);
    Ok((f, raised))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{Kind, check_faction};
    use crate::data::RULES_TOML;
    use crate::points::report;

    /// Every team in `data/teams/` is what its outline makes, breaks no rule,
    /// and costs no more than the budget.
    #[test]
    fn the_teams_are_sound_within_budget_and_up_to_date() {
        let (levers, rules) = (Levers::standard(), Rules::parse(RULES_TOML).unwrap());
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/teams");
        let mut n = 0;
        for e in std::fs::read_dir(dir.join("outlines")).expect("data/teams/outlines").flatten() {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "toml") {
                continue;
            }
            n += 1;
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            let (f, _) = from_outline(&text, &levers, &rules).unwrap_or_else(|e| panic!("{stem}: {e}"));
            let problems: Vec<String> = check_faction(&f, &rules).into_iter().filter(|p| p.kind != Kind::CostRule).map(|p| p.to_string()).collect();
            assert!(problems.is_empty(), "{stem}: {problems:?}");
            let rep = report(&levers, &f, &rules);
            let broken: Vec<&str> = rep.items.iter().filter(|i| i.breaks_rules()).map(|i| i.name.as_str()).collect();
            assert!(broken.is_empty(), "{stem}: {broken:?} break a points rule");
            assert!(rep.team <= BUDGET + 0.5, "{stem} costs {:.1}, over the budget of {BUDGET}", rep.team);
            let made = std::fs::read_to_string(dir.join(format!("{stem}.toml"))).unwrap_or_default().replace("\r\n", "\n");
            let want = header(&format!("data/teams/outlines/{stem}.toml")) + &f.to_toml();
            assert!(made == want, "data/teams/{stem}.toml is out of date: run `cargo run -p autorts-tools -- teams`");
        }
        assert!(n > 0, "no team outlines found");
    }

    /// The teams in `data/teams/broken/` were made to break the points rules,
    /// and did. The rules as they are now don't allow them.
    #[test]
    fn the_teams_that_broke_the_rules_are_caught() {
        let (levers, rules) = (Levers::standard(), Rules::parse(RULES_TOML).unwrap());
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/teams/broken");
        let mut n = 0;
        for e in std::fs::read_dir(&dir).expect("data/teams/broken").flatten() {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "toml") {
                continue;
            }
            n += 1;
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            let (f, _) = from_outline(&std::fs::read_to_string(&path).unwrap(), &levers, &rules).unwrap_or_else(|e| panic!("{stem}: {e}"));
            let rep = report(&levers, &f, &rules);
            assert!(rep.items.iter().any(|i| i.breaks_rules()) || rep.team > BUDGET + 0.5, "{stem} is allowed again, at {:.0} points", rep.team);
        }
        assert!(n > 0, "no broken teams found");
    }
}
