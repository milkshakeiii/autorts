//! A mock-up of the unit screen (design/design.md, "a screen to focus on one unit"), drawn
//! with the game's own pieces for Henry to judge: a picture, not the screen itself.
//!
//! `cargo run -p autorts-client --release --example unit_screen_mock -- FACTION UNIT OUT.png [TICKS]`
//!
//! FACTION is a faction file, UNIT the id of one of its units. The left column is the unit's
//! looks and, greyed, what the team screen sets; the middle is the test yard, a real match
//! drawn as the game draws one (the unit, three enemies on hold, its side's main building
//! and patches, an enemy building), run TICKS ticks (default 60) with the unit attacking the
//! nearest enemy; under it the unit's bar; the right column is its stats, the rows the army-
//! building screen shows for it. The about line is the faction file's socket's; the points
//! lines and the team screen's lines are typed in, as the army-building screen showed them for
//! the Hydralisk in design/mockups/unit-screen-zerg.toml (Brood War's Zerg with its Hydralisk
//! drawn as the raptor, in jade and steel, the team orange), which made
//! design/mockups/unit-screen.png at 56 ticks. The yard's enemies are Brood War's Terran.

use std::path::Path;

use autorts_client::colors;
use autorts_client::fields::{self, Context, Field, ItemKind, Row};
use autorts_client::font::{ADVANCE, text, text_scaled, text_width};
use autorts_client::palette::{self, Index, Palette};
use autorts_client::present::{FB_H, FB_W, Framebuffer, present};
use autorts_client::screenshot::write_png;
use autorts_client::sprites::{Paint, SpriteSet};
use autorts_client::unit_art::MatchArt;
use autorts_client::view::{Camera, VIEW_H, draw_match};
use autorts_sim::combat::Target;
use autorts_sim::data::{Faction, TERRAN_TOML};
use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, SUB, TILE};
use toml::Value;

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;
const TOP_H: i32 = 18;
/// The columns: looks on the left, the yard in the middle, stats on the right (where the
/// army-building screen's panel is).
const LEFT_W: i32 = 208;
const MID_X: i32 = LEFT_W;
const RIGHT_X: i32 = 700;
const RIGHT_W: i32 = W - RIGHT_X;
const MID_W: i32 = RIGHT_X - MID_X;
/// The yard is as tall as a match's view; the unit's bar is under it, as a match's panel is.
const YARD_H: i32 = VIEW_H - TOP_H;
const BAR_Y: i32 = TOP_H + YARD_H;
const ROW_H: i32 = 11;
const VALUE_X: i32 = 150;
const VALUE_W: i32 = RIGHT_W - VALUE_X - 8;
const SWATCH: i32 = 12;
const CELL: i32 = 49;

/// The skin sets' ground forms, by set, as the sprite grid groups them.
const SETS: [(&str, &[&str]); 4] = [
    ("BEETLES", &["beetle1", "beetle2", "megabeast"]),
    ("DINOSAURS", &["ostrich", "raptor", "triceratops", "sauropod"]),
    ("AMPHIBIANS", &["toad", "axolotl", "bullfrog", "salamander"]),
    ("ROBOTS", &["robot2", "robot2_buggy"]),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("unit_screen_mock FACTION UNIT OUT.png [TICKS]");
        std::process::exit(2);
    }
    let text_ = std::fs::read_to_string(&args[0]).expect("the faction file");
    let faction = Faction::parse(&text_).expect("a faction");
    let unit = faction.units.iter().find(|u| u.id == args[1]).expect("the unit").clone();
    let ticks: u32 = args.get(3).map_or(60, |t| t.parse().expect("TICKS"));

    // The chrome, in the game's colours and the unit's.
    let mut fb = Framebuffer::new();
    let mut pal = Palette::debug();
    let set = SpriteSet::shared();
    set.set_palette(&mut pal);
    let team_name = faction.faction.team_color.as_deref();
    let team = team_name.and_then(|n| colors::TEAM.iter().find(|(t, _)| *t == n)).map(|(_, c)| *c);
    let main = colors::skin_rgb(unit.skin.as_deref());
    let second = colors::skin_rgb(unit.skin2.as_deref());
    set.set_paint(&mut pal, 0, &Paint { team, main, second });
    fb.fill_rect(0, 0, W, H, palette::PANEL);
    top_bar(&mut fb, &faction, &unit);
    left_column(&mut fb, set, &faction, &unit);
    right_column(&mut fb, &faction, &unit);
    // The yard: a match, drawn as the game draws one, pasted into the middle.
    let (game, art, cam, ours, enemies) = yard(&faction, &unit, ticks);
    let hp = game.fighter(ours).map_or(0, |f| f.hp) as f64 / 1000.0;
    unit_bar(&mut fb, &unit, hp);
    let mut rgb = to_rgb(&fb, &pal);
    let mut yfb = Framebuffer::new();
    draw_match(&mut yfb, &game, cam, None, &art, &[ours]);
    // The enemies' small aggro circles, drawn on the yard (dotted).
    for &e in &enemies {
        if let Some(u) = game.world.unit(e) {
            let (cx, cy) = (u.pos.x / SUB - cam.x, u.pos.y / SUB - cam.y);
            dotted_circle(&mut yfb, cx, cy, 80, palette::WHITE);
        }
    }
    let yrgb = to_rgb(&yfb, &art.palette());
    for y in 0..YARD_H {
        for x in 0..MID_W {
            let s = (y * W + x) as usize * 3;
            let d = ((y + TOP_H) * W + x + MID_X) as usize * 3;
            rgb[d..d + 3].copy_from_slice(&yrgb[s..s + 3]);
        }
    }
    // The yard's own buttons, over its top left, and its frame.
    let mut over = Framebuffer::new();
    over.fill_rect(0, 0, W, H, 255);
    let mut bx = MID_X + 6;
    for (label, on) in [("RESET YARD", false), ("PAUSE", false), ("SPEED 100%", false), ("SHOW AGGRO", true)] {
        let w = text_width(label) + 10;
        over.fill_rect(bx, TOP_H + 6, w, 14, palette::PANEL_DARK);
        over.rect_outline(bx, TOP_H + 6, w, 14, if on { palette::BAR_WORK } else { palette::TEXT_DIM });
        text(&mut over, bx + 5, TOP_H + 10, label, palette::WHITE);
        bx += w + 4;
    }
    over.fill_rect(MID_X, TOP_H, 1, YARD_H, palette::BLACK);
    over.fill_rect(RIGHT_X, TOP_H, 1, H - TOP_H, palette::BLACK);
    let orgb = to_rgb(&over, &pal);
    for i in 0..(W * H) as usize {
        if over.get(i % FB_W, i / FB_W) != 255 {
            rgb[i * 3..i * 3 + 3].copy_from_slice(&orgb[i * 3..i * 3 + 3]);
        }
    }
    write_png(Path::new(&args[2]), W as u32, H as u32, &rgb).expect("the picture");
}

fn to_rgb(fb: &Framebuffer, pal: &Palette) -> Vec<u8> {
    let mut out = vec![0u32; FB_W * FB_H];
    present(fb, pal, &mut out, FB_W, FB_H);
    out.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]).collect()
}

fn dotted_circle(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, c: Index) {
    let n = (r as f64 * std::f64::consts::TAU / 3.0) as i32;
    for i in 0..n {
        if i % 2 == 0 {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            let (x, y) = (cx + (a.cos() * r as f64).round() as i32, cy + (a.sin() * r as f64 * 0.75).round() as i32);
            if (0..MID_W).contains(&x) && (TOP_H..TOP_H + YARD_H).contains(&(y + TOP_H)) {
                fb.set(x, y, c);
            }
        }
    }
}

/// The yard's match: player 1 the unit's faction with nothing at the start but its main
/// building, player 2 Brood War's Terran: three Marines on hold and a Barracks.
fn yard(faction: &Faction, unit: &autorts_sim::data::Unit, ticks: u32) -> (Game, MatchArt, Camera, u32, Vec<u32>) {
    let mut ours = faction.clone();
    let mut theirs = Faction::parse(TERRAN_TOML).unwrap();
    theirs.faction.team_color = Some("blue".into());
    for u in ours.units.iter_mut().chain(theirs.units.iter_mut()) {
        u.start_count = 0;
    }
    let mut g = Game::on_demo_map_with(vec![ours, theirs], &[0, 1]);
    for p in g.players.iter_mut() {
        p.supply_cap2 = 400;
    }
    // On the demo map, round player 1's main (tiles 11 to 14 across, 10 to 12 down), its patches
    // to the west: the unit north-east of it, the Marines apart round it, the Barracks south-east.
    let at = |x: f64, y: f64| Pos::new((x * TILE as f64) as i32, (y * TILE as f64) as i32);
    let k = g.unit_kind_index(0, &unit.id).expect("the unit's kind");
    let us = g.spawn_unit(1, k, at(13.0, 7.5));
    let marine = g.unit_kind_index(1, "marine").unwrap();
    let spots = [(16.5, 6.0), (17.5, 11.0), (9.5, 15.0)];
    let foes: Vec<u32> = spots.iter().map(|&(x, y)| g.spawn_unit(2, marine, at(x, y))).collect();
    g.order_hold(&foes);
    let barracks = g.building_kind_index(1, "barracks").unwrap();
    g.add_building(barracks, 2, 14, 14, true);
    g.order_attack(&[us], Target::Unit(foes[0]));
    let mut art = MatchArt::new(&g);
    for _ in 0..ticks {
        g.step();
        art.update(&g);
    }
    let cam = Camera { x: 118, y: 150 };
    (g, art, cam, us, foes)
}

fn button(fb: &mut Framebuffer, x: i32, y: i32, w: i32, label: &str, edge: Index) {
    fb.fill_rect(x, y, w, 14, palette::PANEL_DARK);
    fb.rect_outline(x, y, w, 14, edge);
    text(fb, x + 4, y + 4, label, palette::WHITE);
}

fn top_bar(fb: &mut Framebuffer, f: &Faction, u: &autorts_sim::data::Unit) {
    fb.fill_rect(0, 0, W, TOP_H, palette::PANEL);
    button(fb, 4, 2, 92, "< TEAM SCREEN", palette::TEXT_DIM);
    let title = format!("{}  >  {}", f.faction.name.to_uppercase(), u.name.to_uppercase());
    text(fb, 104, 6, &title, palette::WHITE);
    text(fb, W - 106 - text_width("SAVED") - 8, 6, "SAVED", palette::TEXT_DIM);
    button(fb, W - 106, 2, 102, "PLAY", palette::BAR_WORK);
    fb.fill_rect(0, TOP_H - 1, W, 1, palette::BLACK);
}

fn header(fb: &mut Framebuffer, x: i32, y: i32, w: i32, label: &str) {
    fb.fill_rect(x, y, w, ROW_H - 1, palette::PANEL_DARK);
    text(fb, x + 5, y + 2, label, palette::WHITE);
}

fn swatches(fb: &mut Framebuffer, x: i32, y: i32, chosen: Option<usize>, team: bool) {
    for i in 0..8 {
        let sx = x + i as i32 * (SWATCH + 2);
        if team {
            fb.fill_rect(sx, y, SWATCH, SWATCH, colors::team_index(i));
        } else {
            let (main, shade) = colors::skin_index(i);
            fb.fill_rect(sx, y, SWATCH, SWATCH, main);
            fb.fill_rect(sx, y + SWATCH / 2, SWATCH, SWATCH - SWATCH / 2, shade);
        }
        let edge = if chosen == Some(i) { palette::WHITE } else { palette::BLACK };
        fb.rect_outline(sx - 1, y - 1, SWATCH + 2, SWATCH + 2, edge);
    }
}

fn left_column(fb: &mut Framebuffer, set: &SpriteSet, f: &Faction, u: &autorts_sim::data::Unit) {
    let x = 4;
    let mut y = TOP_H + 4;
    header(fb, 0, y, LEFT_W, "LOOKS");
    y += 14;
    text(fb, x + 2, y, "SPRITE: WALKS, SO GROUND FORMS", palette::TEXT_DIM);
    y += 11;
    for (name, forms) in SETS {
        text(fb, x + 2, y, name, palette::TEXT_DIM);
        y += 9;
        for (i, form) in forms.iter().enumerate() {
            let cx = x + i as i32 * (CELL + 1);
            let on = *form == u.sprite;
            fb.fill_rect(cx, y, CELL, CELL, palette::PANEL_DARK);
            if let Some(fr) = set.icon(form, false) {
                let (fw, fh) = (fr.w as i32, fr.h as i32);
                set.draw(fb, fr, cx + (CELL - fw) / 2, y + (CELL - fh) / 2, y + CELL);
            }
            fb.rect_outline(cx, y, CELL, CELL, if on { palette::WHITE } else { palette::PANEL_LIGHT });
            if on {
                fb.rect_outline(cx + 1, y + 1, CELL - 2, CELL - 2, palette::WHITE);
            }
        }
        y += CELL + 3;
    }
    let form = autorts_sim::art::form(&u.sprite, false);
    let big = if form.radius as i32 >= autorts_sim::art::BIG_RADIUS { "BIG" } else { "NOT BIG" };
    text(fb, x + 2, y, &format!("{}: RADIUS {} PX, {big}", u.sprite.to_uppercase(), form.radius), palette::MATTER);
    y += 14;
    let chosen = |name: Option<&str>| name.and_then(|n| colors::SKINS.iter().position(|s| s.0 == n));
    let team = f.faction.team_color.as_deref().and_then(|n| colors::TEAM.iter().position(|t| t.0 == n));
    // The colour rows named for what they colour on the raptor (design/art.md: hide, then harness).
    let rows = [
        ("TEAM", team, true),
        ("1: HIDE", chosen(u.skin.as_deref()), false),
        ("2: HARNESS", chosen(u.skin2.as_deref()), false),
    ];
    for (label, which, is_team) in rows {
        text(fb, x + 2, y + 3, label, palette::TEXT_DIM);
        swatches(fb, x + 88, y, which, is_team);
        y += 16;
    }
    text(fb, x + 2, y, "TEAM COLOR IS THE WHOLE TEAM'S.", palette::TEXT_DIM);
    y += 13;
    header(fb, 0, y, LEFT_W, "SET ON THE TEAM SCREEN");
    y += 14;
    let wires = [
        ("TRAINED AT", "HATCHERY"),
        ("REQUIRES", "HYDRALISK DEN"),
        ("TURNS INTO", "LURKER"),
        ("IMPROVED BY", "CARAPACE, GROOVED"),
        ("", "SPINES, MISSILE"),
        ("", "ATTACKS, MUSCULAR"),
        ("", "AUGMENTS"),
        ("UNLOCKED BY", "BURROW, LURKER"),
        ("", "ASPECT"),
        ("SOCKET", "UP TO 45 POINTS"),
    ];
    for (l, v) in wires {
        if y > H - 10 {
            break;
        }
        text(fb, x + 2, y, l, palette::TEXT_DIM);
        text(fb, x + 74, y, v, palette::TEXT_DIM);
        y += 10;
    }
}

fn right_column(fb: &mut Framebuffer, f: &Faction, u: &autorts_sim::data::Unit) {
    let x = RIGHT_X + 6;
    let mut y = TOP_H + 4;
    text(fb, x, y, "UNIT: A SOCKET", palette::TEXT_DIM);
    y += 12;
    let max = u.socket.as_ref().and_then(|s| s.max).unwrap_or(0.0);
    text_scaled(fb, x, y, "7", palette::BAR_BUILD, 2);
    text(fb, x + 18, y + 4, &format!("OF {max:.0} POINTS"), palette::TEXT_DIM);
    fb.fill_rect(x, y + 18, 160, 4, palette::BAR_BACK);
    fb.fill_rect(x, y + 18, (160.0 * 7.0 / max.max(1.0)) as i32, 4, palette::BAR_BUILD);
    y += 28;
    let about = u.socket.as_ref().map(|s| s.about.clone()).unwrap_or_default();
    for l in autorts_client::blueprint::wrap(&about.to_uppercase(), (RIGHT_W - 12) / ADVANCE) {
        text(fb, x, y, &l, palette::WHITE);
        y += 10;
    }
    y += 2;
    text(fb, x, y, "RAW 31 = COMBAT 31 + ABILITIES 0", palette::WHITE);
    y += 10;
    text(fb, x, y, "MINIMUM COST 31 MATTER + 0 ENERGY", palette::WHITE);
    y += 14;
    // The rows the army-building screen shows for it, but the sprite's (on the left).
    let v = Value::try_from(u).expect("the unit as a value");
    let units: Vec<(String, String)> = f.units.iter().map(|u| (u.id.clone(), u.name.clone())).collect();
    let buildings: Vec<(String, String)> = f.buildings.iter().map(|b| (b.id.clone(), b.name.clone())).collect();
    let research: Vec<(String, String)> =
        f.buildings.iter().flat_map(|b| b.research.iter().map(|r| (r.id.clone(), r.name.clone()))).collect();
    let (research_ids, building_ids, unit_ids) = (&research[..], &buildings[..], &units[..]);
    let cx = Context { research_ids, building_ids, unit_ids, upgraded_from: None, sockets: true };
    let rows: Vec<Row> = fields::rows(&v, ItemKind::Unit, &cx)
        .into_iter()
        .filter(|r| r.label != "SPRITE" && !r.label.starts_with("RADIUS:"))
        .collect();
    fb.fill_rect(RIGHT_X + 1, y - 3, RIGHT_W - 1, 1, palette::PANEL_DARK);
    let names: Vec<(String, String)> = research.iter().chain(&buildings).chain(&units).cloned().collect();
    for row in &rows {
        if y + ROW_H > H {
            text(fb, W - 14, H - 9, "V", palette::WHITE);
            break;
        }
        draw_row(fb, row, y, &names);
        y += ROW_H;
    }
}

fn draw_row(fb: &mut Framebuffer, row: &Row, y: i32, names: &[(String, String)]) {
    let lx = RIGHT_X + 6 + row.indent * 8;
    let (bx, by, bw, bh) = (RIGHT_X + VALUE_X, y, VALUE_W, ROW_H - 1);
    let clip = |s: &str, n: i32| s.chars().take(n.max(0) as usize).collect::<String>();
    match &row.field {
        Field::Header { remove } => {
            fb.fill_rect(RIGHT_X + 1, y, RIGHT_W - 1, ROW_H - 1, palette::PANEL_DARK);
            text(fb, lx, y + 2, &row.label, palette::WHITE);
            if remove.is_some() {
                fb.fill_rect(bx + bw - 12, by, 12, bh, palette::PANEL);
                text(fb, bx + bw - 8, by + 1, "X", palette::WHITE);
            }
            return;
        }
        Field::Button(a) => {
            fb.fill_rect(bx, by, bw, bh, palette::PANEL_DARK);
            fb.rect_outline(bx, by, bw, bh, palette::TEXT_DIM);
            text(fb, bx + 4, by + 2, &fields::act_label(a), palette::WHITE);
            return;
        }
        _ => {}
    }
    let room = if row.field == Field::Note { RIGHT_W - 12 - row.indent * 8 } else { VALUE_X - 8 - row.indent * 8 };
    text(fb, lx, y + 2, &clip(&row.label, room / ADVANCE), palette::TEXT_DIM);
    let mut box_ = |s: &str, c: Index| {
        fb.fill_rect(bx, by, bw, bh, palette::PANEL_DARK);
        text(fb, bx + 3, by + 2, &clip(s, (bw - 6) / ADVANCE), c);
    };
    match &row.field {
        Field::Number { spec, value, .. } => {
            box_(&fields::show_number(*value, *spec), palette::WHITE);
            text(fb, bx + bw - 11, by + 2, "<>", palette::TEXT_DIM);
        }
        Field::Text { value, .. } => box_(&value.to_uppercase(), palette::WHITE),
        Field::Choice { options, current, .. } => {
            box_(&fields::option_label(&options[*current], names), palette::MATTER)
        }
        Field::Toggle { on, .. } | Field::Member { on, .. } => {
            box_(if *on { "YES" } else { "NO" }, if *on { palette::BAR_WORK } else { palette::TEXT_DIM })
        }
        _ => {}
    }
}

/// Under the yard, as a match's panel: the unit's health and form, and its buttons.
fn unit_bar(fb: &mut Framebuffer, u: &autorts_sim::data::Unit, hp: f64) {
    fb.fill_rect(MID_X, BAR_Y, MID_W, H - BAR_Y, palette::PANEL);
    fb.fill_rect(MID_X, BAR_Y, MID_W, 1, palette::PANEL_LIGHT);
    let x = MID_X + 8;
    let y = BAR_Y + 8;
    text(fb, x, y, &u.name.to_uppercase(), palette::WHITE);
    text(fb, x, y + 12, "FORM: GROUND", palette::TEXT_DIM);
    text(fb, x, y + 24, &format!("HP {hp:.0}/{:.0}", u.health), palette::TEXT_DIM);
    fb.fill_rect(x + 70, y + 25, 90, 5, palette::BAR_BACK);
    fb.fill_rect(x + 70, y + 25, (90.0 * hp / u.health.max(1.0)) as i32, 5, palette::HP_GOOD);
    text(fb, x, y + 36, "THE YARD'S ENEMIES HOLD,", palette::TEXT_DIM);
    text(fb, x, y + 46, "AND FIGHT WHAT COMES NEAR.", palette::TEXT_DIM);
    let card = [
        ("MOVE", 'M'),
        ("ATTACK", 'A'),
        ("STOP", 'S'),
        ("HOLD", 'H'),
        ("LURKER\nASPECT", 'L'),
        ("BURROW", 'B'),
        ("GATHER", 'G'),
        ("REPAIR", 'R'),
    ];
    let (bw, bh) = (64, 32);
    let cx0 = RIGHT_X - 6 - 4 * bw - 3 * 4;
    for (i, (label, key)) in card.iter().enumerate() {
        let (col, row) = (i as i32 % 4, i as i32 / 4);
        let (bx, by) = (cx0 + col * (bw + 4), BAR_Y + 10 + row * (bh + 4));
        // A worker's buttons, greyed: this unit doesn't gather or repair.
        let blocked = matches!(*label, "GATHER" | "REPAIR");
        fb.fill_rect(bx, by, bw, bh, palette::PANEL_DARK);
        fb.rect_outline(bx, by, bw, bh, if blocked { palette::PANEL } else { palette::TEXT_DIM });
        let c = if blocked { palette::TEXT_DIM } else { palette::WHITE };
        for (n, l) in label.lines().enumerate() {
            text(fb, bx + 3, by + 4 + 11 * n as i32, l, c);
        }
        let k = key.to_string();
        text(fb, bx + bw - 3 - text_width(&k), by + bh - 10, &k, palette::BAR_BUILD);
    }
}
