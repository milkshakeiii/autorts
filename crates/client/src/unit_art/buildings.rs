//! Native-size building pictures, keyed by faction data rather than building names.
//! See art/beetles/buildings/README.md for the sheet layout and anchor convention.
use super::*;
use autorts_sim::data::Targets;
use autorts_sim::game::{Building, BuildingShot};

const FRAMES: usize = 48;
const RELEASE: usize = 21;
type Point = (i32, i32);
type Rgb = [u8; 3];

struct Tower {
    shot: &'static [u8],
    travel: usize,
    muzzle: [Point; 8],
}

struct Spec {
    name: &'static str,
    footprint: Point,
    rows: usize,
    anchor: Point,
    shadow_anchor: Point,
    shadow_frames: usize,
    colour: &'static [u8],
    mask: &'static [u8],
    shadow: &'static [u8],
    tower: Option<Tower>,
    sheet: OnceLock<Sheet>,
}

macro_rules! file {
    ($name:literal, $suffix:literal) => {
        include_bytes!(concat!("../../../../art/beetles/buildings/", $name, $suffix, ".png"))
    };
}

macro_rules! sprite {
    ($name:literal, $size:expr, $rows:literal, $anchor:expr, $shade:expr, $frames:expr, $tower:expr) => {
        Spec {
            name: $name,
            footprint: $size,
            rows: $rows,
            anchor: $anchor,
            shadow_anchor: $shade,
            shadow_frames: $frames,
            colour: file!($name, ""),
            mask: file!($name, ".mask"),
            shadow: file!($name, ".shadow"),
            tower: $tower,
            sheet: OnceLock::new(),
        }
    };
}

#[rustfmt::skip]
static ART: [Spec; 9] = [
    sprite!("great_nest",  (4, 3), 1, (64, 119), (62, 42), 1, None),
    sprite!("supply_pod",  (2, 2), 3, (32, 59),  (25, 30), 1, None),
    sprite!("extractor",   (2, 2), 1, (32, 57),  (28, 27), 1, None),
    sprite!("observatory", (3, 3), 1, (48, 90),  (45, 37), FRAMES, None),
    sprite!("warren",      (3, 2), 1, (48, 62),  (46, 39), FRAMES, None),
    sprite!("roost",       (2, 2), 1, (32, 105), (29, 21), 1, None),
    sprite!("beast_den",   (4, 3), 1, (64, 104), (62, 53), 1, None),
    sprite!("spitter", (2, 2), 8, (48, 100), (29, 14), FRAMES, Some(Tower {
        shot: file!("spitter", ".shot"), travel: 8,
        muzzle: [(0,-28), (23,-37), (27,-51), (23,-65), (0,-74), (-23,-65), (-27,-51), (-23,-37)],
    })),
    sprite!("needle", (2, 2), 8, (48, 100), (29, 14), FRAMES, Some(Tower {
        shot: file!("needle", ".shot"), travel: 6,
        muzzle: [(0,-20), (35,-31), (40,-51), (35,-71), (0,-86), (-35,-71), (-40,-51), (-35,-31)],
    })),
];

/// Only opaque pixels, in coordinates relative to the ground anchor. Cache the
/// geometry once across matches. A match only needs its own colour tables.
struct Dot {
    x: i8,
    y: i8,
    ink: u16,
}
type Frame = Vec<Dot>;

struct Sheet {
    body: Vec<Frame>,
    shade: Vec<Frame>,
    shots: Vec<Frame>,
    inks: Vec<(Rgb, u8)>,
    // Mean and peak luminance of the two recolourable materials.
    light: [(f32, f32); 2],
}

fn decode(bytes: &[u8], format: png::ColorType) -> (usize, usize, Vec<u8>) {
    let mut reader = png::Decoder::new(bytes).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!((info.color_type, info.bit_depth), (format, png::BitDepth::Eight));
    (info.width as usize, info.height as usize, data)
}

fn lum([r, g, b]: Rgb) -> f32 {
    0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32
}

impl Sheet {
    fn load(spec: &Spec) -> Self {
        use png::ColorType::{Grayscale, Rgba};
        let mut inks = Vec::new();
        let mut keys = std::collections::HashMap::new();
        let mut stats = [(0.0f64, 0u64, 0.0f32); 2];
        let mut frames = |bytes: &[u8], mask: Option<&[u8]>, cols: usize, anchor: Point, shadow: bool| {
            let (w, h, pix) = decode(bytes, if shadow { Grayscale } else { Rgba });
            let masks = mask.map(|bytes| {
                let (mw, mh, m) = decode(bytes, Grayscale);
                assert_eq!((mw, mh), (w, h));
                m
            });
            assert_eq!((w % cols, h % spec.rows), (0, 0));
            let (cw, ch) = (w / cols, h / spec.rows);
            let mut cells = (0..cols * spec.rows).map(|_| Vec::new()).collect::<Vec<Frame>>();
            for (i, p) in pix.chunks_exact(if shadow { 1 } else { 4 }).enumerate() {
                let part = masks.as_ref().map_or(0, |m| m[i]);
                if p[p.len() - 1] == 0 {
                    assert_eq!(part, 0);
                    continue;
                }
                let ink = if shadow {
                    0
                } else {
                    let rgb = [p[0], p[1], p[2]];
                    if part >= 2 {
                        let (sum, n, max) = &mut stats[part as usize - 2];
                        let v = lum(rgb);
                        *sum += v as f64;
                        *n += 1;
                        *max = max.max(v);
                    }
                    *keys.entry((rgb, part)).or_insert_with(|| {
                        inks.push((rgb, part));
                        u16::try_from(inks.len() - 1).unwrap()
                    })
                };
                let (x, y) = (i % w, i / w);
                cells[y / ch * cols + x / cw].push(Dot {
                    x: ((x % cw) as i32 - anchor.0).try_into().unwrap(),
                    y: ((y % ch) as i32 - anchor.1).try_into().unwrap(),
                    ink,
                });
            }
            cells
        };
        let body = frames(spec.colour, Some(spec.mask), FRAMES, spec.anchor, false);
        let shade = frames(spec.shadow, None, spec.shadow_frames, spec.shadow_anchor, true);
        let shots = spec.tower.as_ref().map_or_else(Vec::new, |t| frames(t.shot, None, t.travel * 2, (40, 40), false));
        let light = stats.map(|(sum, n, max)| ((sum / n.max(1) as f64).max(1.) as f32, max));
        Self { body, shade, shots, inks, light }
    }

    fn tables(&self, skins: [Option<Rgb>; 2]) -> [Vec<Index>; 2] {
        let c = colours();
        let blue: Vec<_> = c.band([40, 80, 220]).into_iter().map(lab).collect();
        std::array::from_fn(|side| {
            self.inks
                .iter()
                .map(|&(rgb, part)| {
                    if part == 1 {
                        // Match the original blue shade independently of the chosen team colour.
                        let l = lab(rgb);
                        let i = (0..blue.len()).min_by(|&a, &b| d2(l, blue[a]).total_cmp(&d2(l, blue[b]))).unwrap();
                        return (c.band + side * blue.len() + i) as Index;
                    }
                    if part >= 2 {
                        let k = part as usize - 2;
                        if let Some(base) = skins[k] {
                            let (mean, peak) = self.light[k];
                            return c.nearest(colors::shade(base, lum(rgb) / mean, peak / mean));
                        }
                    }
                    c.nearest(rgb)
                })
                .collect()
        })
    }
}

// All rosters share this set until more building sets exist. Use the wired
// production lists (including upgrades), never a faction or translated name.
fn role(g: &Game, kind: usize) -> &'static str {
    let k = &g.building_kinds[kind];
    let attacks = &g.building_combat[kind].attacks;
    if k.on_node.is_some() {
        "extractor"
    } else if !attacks.is_empty() {
        if attacks.iter().all(|a| matches!(a.targets, Targets::Air)) { "needle" } else { "spitter" }
    } else if k.counts_as.iter().any(|&i| !g.building_kinds[i].dropoff.is_empty()) {
        "great_nest"
    } else if !k.trains.is_empty() {
        if k.trains.iter().all(|&i| g.combat_kinds[i].flies) {
            "roost"
        } else if k.w >= 4
            && k.trains
                .iter()
                .any(|&i| !g.combat_kinds[i].flies && g.world.kinds[i].radius >= autorts_sim::art::BIG_RADIUS * SUB)
        {
            "beast_den"
        } else {
            "warren"
        }
    } else if k.supply_provided2 > 0 {
        "supply_pod"
    } else {
        "observatory"
    }
}

struct Kind {
    spec: &'static Spec,
    sheet: &'static Sheet,
    tables: [Vec<Index>; 2],
}

pub(crate) struct Buildings(Vec<Option<Kind>>);

/// A tower plays through one cycle per cooldown, capped at its authored duration.
/// The simulation's instant hit does not depend on this visual clock.
fn firing(g: &Game, b: &Building) -> Option<(BuildingShot, usize)> {
    let shot = b.last_shot?;
    let elapsed = g.world.tick.saturating_sub(shot.tick + 1);
    let ticks = shot.cooldown.max(1).min((FRAMES as u32 * TICKS_PER_SECOND).div_ceil(20)) as u64;
    (elapsed < ticks).then(|| (shot, (elapsed * FRAMES as u64 / ticks) as usize))
}

impl Kind {
    fn position(&self, g: &Game, b: &Building, cam: Camera) -> Point {
        let centre = g.building_center(b);
        let bottom = if self.spec.tower.is_some() { 12 } else { self.spec.footprint.1 * TILE_PX / 2 };
        (centre.x / SUB - cam.x, centre.y / SUB + bottom - cam.y)
    }

    fn pose(&self, g: &Game, b: &Building) -> (usize, usize) {
        if self.spec.tower.is_some() {
            let origin = g.building_center(b);
            if let Some((shot, f)) = firing(g, b) {
                return (facing_to(origin, shot.aim), f);
            }
            let target = b.target.and_then(|t| spot(g, t)).or_else(|| b.last_shot.map(|s| s.aim));
            return (target.map_or(0, |p| facing_to(origin, p)), 0);
        }
        // The preview's SplitMix64 choice, stable across redraws and replays.
        let key = b.id as u64 | ((b.x as u16 as u64) << 32) | ((b.y as u16 as u64) << 48);
        let mut z = key.wrapping_add(0x9e3779b97f4a7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^= z >> 31;
        let row = (z % self.spec.rows as u64) as usize;
        let fps = if self.spec.name == "great_nest" { 18 } else { 12 };
        let time = |ticks: u64| ticks * fps / TICKS_PER_SECOND as u64;
        let frame = if self.spec.name == "supply_pod" {
            time(g.world.tick) + (z >> 32)
        } else if let Some(job) = b.active.first() {
            time(g.job_ticks(b.kind, &job.job).saturating_sub(job.ticks_left) as u64)
        } else if b.inside.is_some() || b.node.is_some_and(|n| g.nodes[n].harvesters > 0) {
            time(g.world.tick)
        } else {
            0
        };
        (row, frame as usize % FRAMES)
    }
}

impl Buildings {
    pub(super) fn new(g: &Game) -> Self {
        Self(
            g.building_kinds
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    if k.w < 2 || k.h < 2 {
                        return None;
                    }
                    // Compact buildings (e.g. a 2x2 technology annex) use the narrow
                    // spire. Never resample a sprite to fit another team's footprint.
                    let name = match (role(g, i), k.w) {
                        ("observatory" | "warren", 2) => "roost",
                        ("great_nest", 2..=3) => "supply_pod",
                        (name, _) => name,
                    };
                    let spec = ART.iter().find(|s| s.name == name)?;
                    let def = g.factions[k.faction].buildings.iter().find(|d| d.id == k.id)?;
                    let skins = [colors::skin_rgb(def.skin.as_deref()), colors::skin_rgb(def.skin2.as_deref())];
                    let sheet = spec.sheet.get_or_init(|| Sheet::load(spec));
                    Some(Kind { spec, sheet, tables: sheet.tables(skins) })
                })
                .collect(),
        )
    }

    pub(crate) fn has(&self, b: &Building) -> bool {
        b.complete && self.0[b.kind].is_some()
    }

    pub(crate) fn draw(&self, fb: &mut Framebuffer, g: &Game, cam: Camera) {
        let mut visible = Vec::with_capacity(g.buildings.len());
        for b in &g.buildings {
            if !self.has(b) {
                continue;
            }
            let k = self.0[b.kind].as_ref().unwrap();
            let at = k.position(g, b, cam);
            if at.0 < -128 || at.0 >= VIEW_W + 128 || at.1 < -128 || at.1 >= VIEW_H + 128 {
                continue;
            }
            let (row, f) = k.pose(g, b);
            let n = k.spec.shadow_frames;
            let shade = &k.sheet.shade[row * n + f % n];
            paint(fb, shade, at, None);
            visible.push((at, &k.sheet.body[row * FRAMES + f], &k.tables[side(b.owner)]));
        }
        visible.sort_by_key(|(at, _, _)| at.1);
        for (at, frame, table) in visible {
            paint(fb, frame, at, Some(table));
        }
    }

    pub(super) fn shots(&self, fb: &mut Framebuffer, g: &Game, cam: Camera, art: &MatchArt, player: Option<u8>) {
        for b in &g.buildings {
            let Some((shot, f)) = firing(g, b) else { continue };
            let Some(k) = &self.0[b.kind] else { continue };
            let Some(tower) = &k.spec.tower else { continue };
            let Some(i) = f.checked_sub(RELEASE).filter(|&i| i < tower.travel * 2) else { continue };
            if player
                .is_some_and(|p| b.owner != p && !g.can_see(p, Target::Building(b.id)) && !g.can_see(p, shot.target))
            {
                continue;
            }
            let row = facing_to(g.building_center(b), shot.aim);
            let origin = k.position(g, b, cam);
            let muzzle = tower.muzzle[row];
            let lift = match shot.target {
                Target::Unit(id) => art.looks.get(&id).map_or(0, |l| art.kinds[l.kind].body[l.facing].round() as i32),
                Target::Building(_) => 0,
            };
            let t = (i + 1).min(tower.travel) as i32;
            let lerp = |a: i32, b: i32| a + (b - a) * t / tower.travel as i32;
            let x = lerp(origin.0 + muzzle.0, shot.aim.x / SUB - cam.x);
            let y = lerp(origin.1 + muzzle.1, shot.aim.y / SUB - cam.y - lift);
            paint(fb, &k.sheet.shots[row * tower.travel * 2 + i], (x, y), Some(&k.tables[side(b.owner)]));
        }
    }
}

fn paint(fb: &mut Framebuffer, frame: &Frame, (x, y): Point, table: Option<&[Index]>) {
    for p in frame {
        let (x, y) = (x + p.x as i32, y + p.y as i32);
        if (0..VIEW_W).contains(&x) && (0..VIEW_H).contains(&y) {
            let dst = &mut fb.px[y as usize * FB_W + x as usize];
            if let Some(table) = table {
                *dst = table[p.ink as usize];
            } else {
                shadows::shade(std::slice::from_mut(dst));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::fights::{flat_game, place};

    #[test]
    fn sheets_have_every_pose_shadow_and_team_band() {
        for s in &ART {
            let sheet = s.sheet.get_or_init(|| Sheet::load(s));
            assert_eq!(sheet.body.len(), s.rows * FRAMES);
            assert_eq!(sheet.shade.len(), s.rows * s.shadow_frames);
            assert!(sheet.shade.iter().all(|f| !f.is_empty()), "{}", s.name);
            let tables = sheet.tables([None, None]);
            for f in &sheet.body {
                assert!(f.iter().any(|p| tables[0][p.ink as usize] != tables[1][p.ink as usize]), "{}", s.name);
            }
            if let Some(t) = &s.tower {
                assert_eq!(sheet.shots.len(), 8 * 2 * t.travel);
                for row in sheet.shots.chunks_exact(2 * t.travel) {
                    assert!(row[..t.travel].iter().any(|f| !f.is_empty()));
                    assert!(row[t.travel..].iter().any(|f| !f.is_empty()));
                }
            }
        }
    }

    #[test]
    fn every_shipped_roster_has_art_including_mixed_teams() {
        use autorts_sim::data::{Faction, RULES_TOML, Rules};
        use autorts_sim::game::MapResources;
        use autorts_sim::map::Map;
        use std::{fs, path::Path};

        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/teams");
        let factions: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .map(|p| Faction::parse(&fs::read_to_string(&p).unwrap()).unwrap())
            .collect();
        assert!(factions.len() >= 2);
        let g = Game::new(
            Map::parse(&vec![".".repeat(32); 24].join("\n")).unwrap(),
            MapResources { matter_per_patch: 0, energy_per_node: 0 },
            Rules::parse(RULES_TOML).unwrap(),
            factions,
            &[0, 1],
        );
        let buildings = Buildings::new(&g);
        for (k, kind) in g.building_kinds.iter().zip(&buildings.0) {
            assert!(kind.is_some(), "{}", k.id);
        }
    }

    #[test]
    fn roles_construction_activity_and_recolouring() {
        let mut g = flat_game(64, 32);
        let mut names = BTreeSet::new();
        for (i, k) in g.building_kinds.iter().enumerate() {
            let name = role(&g, i);
            names.insert(name);
            match k.id.as_str() {
                "command_center" | "hatchery" => assert_eq!(name, "great_nest"),
                "lair" | "hive" => assert_eq!(name, "observatory"),
                "barracks" => assert_eq!(name, "warren"),
                "factory" => assert_eq!(name, "beast_den"),
                "starport" => assert_eq!(name, "roost"),
                _ => {}
            }
        }
        assert_eq!(names.len(), ART.len());
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        let hall = g.building_kind_index(0, "command_center").unwrap();
        let id = g.add_building(hall, 1, 2, 2, false);
        let art = Buildings::new(&g);
        assert!(!art.has(g.building(id).unwrap()));
        g.buildings[0].complete = true;
        let k = art.0[hall].as_ref().unwrap();
        assert_eq!(k.pose(&g, &g.buildings[0]), (0, 0));
        g.players[0].matter_milli = 1000000;
        g.queue_train(id, g.unit_kind_index(0, "scv").unwrap(), None).unwrap();
        g.step();
        assert!(art.has(&g.buildings[0]));
        assert!(!g.buildings[0].active.is_empty());
        let pose = k.pose(&g, &g.buildings[0]);
        for _ in 0..4 {
            g.step();
        }
        assert_ne!(pose, k.pose(&g, &g.buildings[0]));
        for skin in [[Some([72, 168, 120]), None], [None, Some([216, 176, 72])]] {
            let changed = k.sheet.tables(skin);
            assert_ne!(k.tables[0], changed[0]);
            for (i, &(_, part)) in k.sheet.inks.iter().enumerate() {
                if part <= 1 {
                    assert_eq!(k.tables[0][i], changed[0][i]);
                }
            }
        }
        let pod = art.0[depot].as_ref().unwrap();
        let mut variants = BTreeSet::new();
        for x in (0..60).step_by(3) {
            let id = g.add_building(depot, 1, x, 10, true);
            let row = pod.pose(&g, g.building(id).unwrap()).0;
            g.world.tick += 91;
            assert_eq!(row, pod.pose(&g, g.building(id).unwrap()).0);
            variants.insert(row);
        }
        assert_eq!(variants.len(), 3);
    }

    #[test]
    fn live_tower_shots_follow_their_own_cooldown_and_clip_to_the_viewport() {
        let mut g = flat_game(32, 24);
        let turret = g.building_kind_index(0, "missile_turret").unwrap();
        let id = g.add_building(turret, 1, 8, 7, true);
        let target = place(&mut g, 2, "mutalisk", 1, (14, 8))[0];
        let mut art = MatchArt::new(&g);
        let mut fb = Framebuffer::new();
        let mut seen = false;
        for _ in 0..g.building_combat[turret].attacks[0].cooldown {
            g.step();
            art.update(&g);
            let b = g.building(id).unwrap();
            let (s, _) = firing(&g, b).unwrap();
            assert_eq!(s.target, Target::Unit(target));
            assert_eq!(art.buildings.0[turret].as_ref().unwrap().pose(&g, b).0, 2);
            fb.px.fill(0);
            art.buildings.shots(&mut fb, &g, Camera { x: 0, y: 0 }, &art, None);
            seen |= fb.px.iter().any(|&c| c != 0);
        }
        assert!(seen);
        fb.px.fill(0);
        art.buildings.draw(&mut fb, &g, Camera { x: 288, y: 256 - VIEW_H });
        assert!(fb.px[..VIEW_H as usize * FB_W].iter().any(|&c| c != 0));
        assert!(fb.px[VIEW_H as usize * FB_W..].iter().all(|&c| c == 0));
    }
}
