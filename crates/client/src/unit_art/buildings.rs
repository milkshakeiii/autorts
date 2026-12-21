//! Native-size building pictures, keyed by faction data rather than building names.
//! See art/beetles/buildings/README.md for the sheet layout and anchor convention.
use super::*;
use autorts_sim::art::{TOWER_FPS, TOWER_FRAMES};
use autorts_sim::game::Building;

const FRAMES: usize = TOWER_FRAMES as usize;
const TOWER_BASE: i32 = 12;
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
    /// One fixed target per variant or facing, relative to the drawn anchor.
    targets: Vec<Point>,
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
        let mut targets = Vec::new();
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
            if masks.is_some() {
                // Use only silhouette pixels shared by all poses of this building.
                for row in 0..spec.rows {
                    let (x, y) = targets::interior(cw, ch, |x, y| {
                        let i = (row * ch + y) * w + x;
                        (0..cols).all(|col| pix[4 * (i + col * cw) + 3] != 0)
                    }).expect("building has a solid core");
                    targets.push((x as i32 - anchor.0, y as i32 - anchor.1));
                }
            }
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
        Self { body, targets, shade, shots, inks, light }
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
fn role(g: &Game, kind: usize) -> &str {
    let k = &g.building_kinds[kind];
    let attacks = &g.building_combat[kind].attacks;
    if let Some((name, _)) = attacks.first().and_then(|a| a.swing.as_ref()).and_then(|s| s.projectile.as_ref()) {
        name
    } else if k.on_node.is_some() {
        "extractor"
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

pub(crate) struct Buildings {
    kinds: Vec<Option<Kind>>,
    // Tower id, launch tick and weapon slot. A fast tower can have several shots in flight.
    shots: BTreeMap<(u32, u64, u32), TowerShot>,
}

struct TowerShot {
    target: Target,
    kind: usize,
    owner: u8,
    row: usize,
    from: Point,
    to: Point,
    launched: u64,
    arrives: u64,
    travel: usize,
}

impl TowerShot {
    /// The first impact cell is travel - 1. Stretch only the airborne cells,
    /// then play the impact once at the authored rate, independent of the cooldown.
    fn pose(&self, clock: u64) -> Option<(Point, usize)> {
        let impact = self.travel - 1;
        if clock >= self.arrives {
            let age = (clock - self.arrives) * TOWER_FPS as u64 / TICKS_PER_SECOND as u64;
            let i = impact + age as usize;
            return (i < self.travel * 2).then_some((self.to, i));
        }
        let t = clock.saturating_sub(self.launched);
        let span = self.arrives - self.launched;
        let lerp = |a: i32, b: i32| a + ((b - a) as i64 * t as i64 / span as i64) as i32;
        let at = (lerp(self.from.0, self.to.0), lerp(self.from.1, self.to.1));
        Some((at, (t * impact as u64 / span) as usize))
    }
}

impl Kind {
    fn position(&self, g: &Game, b: &Building, cam: Camera) -> Point {
        let centre = g.building_center(b);
        let bottom = if self.spec.tower.is_some() { TOWER_BASE } else { self.spec.footprint.1 * TILE_PX / 2 };
        (centre.x / SUB - cam.x, centre.y / SUB + bottom - cam.y)
    }

    fn pose(&self, g: &Game, b: &Building) -> (usize, usize) {
        if self.spec.tower.is_some() {
            let origin = g.building_center(b);
            let latest =
                b.swings.iter().enumerate().filter_map(|(i, s)| s.map(|sw| (i, sw))).max_by_key(|(_, sw)| sw.started);
            if let Some((i, sw)) = latest {
                let row = facing_to(origin, sw.aim);
                let action = Act::new(&g.building_combat[b.kind].attacks[i], sw.started, sw.at, row);
                let frame = action.frame(g.world.tick.saturating_sub(1));
                if frame < FRAMES {
                    return (row, frame);
                }
            }
            let target = b.target.and_then(|t| spot(g, t)).or_else(|| latest.map(|(_, sw)| sw.aim));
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
        Self {
            shots: BTreeMap::new(),
            kinds: g
                .building_kinds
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
        }
    }

    pub(crate) fn has(&self, b: &Building) -> bool {
        b.complete && self.kinds[b.kind].is_some()
    }

    pub(crate) fn draw(&self, fb: &mut Framebuffer, g: &Game, cam: Camera) {
        let mut visible = Vec::with_capacity(g.buildings.len());
        for b in &g.buildings {
            if !self.has(b) {
                continue;
            }
            let k = self.kinds[b.kind].as_ref().unwrap();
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

    pub(super) fn target_pixel(&self, g: &Game, b: &Building) -> Point {
        let Some(k) = self.kinds[b.kind].as_ref().filter(|_| b.complete) else {
            let pos = g.building_center(b);
            return (pos.x / SUB, pos.y / SUB);
        };
        let (x, y) = k.position(g, b, Camera { x: 0, y: 0 });
        let (dx, dy) = k.sheet.targets[k.pose(g, b).0];
        (x + dx, y + dy)
    }

    pub(super) fn draw_shots(&self, fb: &mut Framebuffer, g: &Game, cam: Camera, player: Option<u8>) {
        for shot in self.shots.values() {
            let Some(((x, y), i)) = shot.pose(g.world.tick.saturating_sub(1)) else { continue };
            if let Some(p) = player {
                let sees = |(x, y): Point| g.visible(p, x.div_euclid(TILE_PX), y.div_euclid(TILE_PX));
                if p != shot.owner && !sees(shot.from) && !sees(shot.to) {
                    continue;
                }
            }
            let k = self.kinds[shot.kind].as_ref().unwrap();
            let frame = &k.sheet.shots[shot.row * shot.travel * 2 + i];
            paint(fb, frame, (x - cam.x, y - cam.y), Some(&k.tables[side(shot.owner)]));
        }
    }
}

impl MatchArt {
    pub(super) fn update_tower_shots(&mut self, g: &Game) {
        let clock = self.clock();
        let mut shots = std::mem::take(&mut self.buildings.shots);
        for s in &g.shots {
            let Target::Building(id) = s.source else { continue };
            let Some(tower) = self.buildings.kinds[s.kind].as_ref().and_then(|k| k.spec.tower.as_ref()) else { continue };
            shots.entry((id, s.launched, s.shot)).or_insert_with(|| {
                let row = facing_to(s.from, s.aim);
                let (dx, dy) = tower.muzzle[row];
                TowerShot {
                    target: s.target,
                    kind: s.kind,
                    owner: s.owner,
                    row,
                    launched: s.launched,
                    arrives: s.arrives,
                    from: (s.from.x / SUB + dx, s.from.y / SUB + TOWER_BASE + dy),
                    to: (s.aim.x / SUB, s.aim.y / SUB),
                    travel: tower.travel,
                }
            });
        }
        shots.retain(|_, shot| {
            // Include the arrival tick. A killing blow keeps the last live pixel.
            if clock <= shot.arrives && let Some(point) = self.target_pixel(g, shot.target) {
                shot.to = point;
            }
            shot.pose(clock).is_some()
        });
        self.buildings.shots = shots;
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
            for (i, frame) in sheet.body.iter().enumerate() {
                let p = sheet.targets[i / FRAMES];
                assert!(frame.iter().any(|d| (d.x as i32, d.y as i32) == p), "{} frame {i}", s.name);
            }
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
        for (k, kind) in g.building_kinds.iter().zip(&buildings.kinds) {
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
        let k = art.kinds[hall].as_ref().unwrap();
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
        let pod = art.kinds[depot].as_ref().unwrap();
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
        let target = place(&mut g, 2, "overlord", 1, (14, 8))[0];
        let mut art = MatchArt::new(&g);
        let mut fb = Framebuffer::new();
        let full = g.max_hp(g.world.unit(target).unwrap().kind);
        let mut saw_launch = false;
        let mut saw_hit = false;
        for _ in 0..g.building_combat[turret].attacks[0].cooldown {
            g.step();
            art.update(&g);
            let clock = art.clock();
            let b = g.building(id).unwrap();
            let sw = b.swings[0].unwrap();
            let (face, frame) = art.buildings.kinds[turret].as_ref().unwrap().pose(&g, b);
            assert_eq!(face, 2);
            if clock < sw.at {
                assert!(frame < autorts_sim::art::TOWER_LAUNCH as usize);
                assert!(art.buildings.shots.is_empty());
                continue;
            }
            let shot = art.buildings.shots.get(&(id, sw.at, 0)).unwrap();
            let (at, cell) = shot.pose(clock).unwrap();
            if clock == sw.at {
                assert_eq!(frame, autorts_sim::art::TOWER_LAUNCH as usize);
                assert_eq!(at, shot.from);
                assert_eq!(cell, 0);
                saw_launch = true;
            }
            if clock < shot.arrives {
                assert!(cell < shot.travel - 1);
                assert_eq!(g.fighter(target).unwrap().hp, full);
            } else if clock == shot.arrives {
                assert_eq!(at, shot.to);
                assert_eq!(cell, shot.travel - 1);
                assert!(g.fighter(target).unwrap().hp < full);
                assert!(g.shots.iter().all(|s| s.source != Target::Building(id)));
                fb.px.fill(0);
                art.buildings.draw_shots(&mut fb, &g, Camera { x: 0, y: 0 }, None);
                assert!(fb.px.iter().any(|&c| c != 0));
                saw_hit = true;
            }
        }
        assert!(saw_launch && saw_hit);
        fb.px.fill(0);
        art.buildings.draw(&mut fb, &g, Camera { x: 288, y: 256 - VIEW_H });
        assert!(fb.px[..VIEW_H as usize * FB_W].iter().any(|&c| c != 0));
        assert!(fb.px[VIEW_H as usize * FB_W..].iter().all(|&c| c == 0));
    }

    #[test]
    fn spitter_hits_the_megabeasts_shell_and_the_spark_stays_where_it_landed() {
        let mut g = flat_game(32, 24);
        let k = g.building_kind_index(1, "sunken_colony").unwrap();
        let tower = g.add_building(k, 2, 4, 7, true);
        let u = place(&mut g, 1, "goliath", 1, (11, 8))[0];
        g.order_hold(&[u]);
        let mut art = MatchArt::new(&g);
        let hp = g.fighter(u).unwrap().hp;
        for _ in 0..2 * TICKS_PER_SECOND {
            g.step();
            art.update(&g);
            if g.fighter(u).unwrap().hp == hp {
                continue;
            }
            let shot = art.buildings.shots.iter().find(|(key, _)| key.0 == tower).unwrap().1;
            let (at, frame) = shot.pose(art.clock()).unwrap();
            assert_eq!(frame, shot.travel - 1);
            assert_eq!(Some(at), art.target_pixel(&g, Target::Unit(u)));
            let feet = g.world.unit(u).unwrap().pos;
            assert!((feet.x / SUB - at.0).abs() < 10);
            assert!((30..55).contains(&(feet.y / SUB - at.1)), "shell hit at {at:?}");
            let key = (tower, shot.launched, 0);
            g.world.unit_mut(u).unwrap().pos = Pos::tile_center(11, 10);
            g.step();
            art.update(&g);
            assert_eq!(art.buildings.shots[&key].to, at);
            return;
        }
        panic!("no Spitter impact");
    }

    #[test]
    fn fast_tower_tracks_a_moving_target_and_keeps_both_shots_after_destruction() {
        let mut g = flat_game(32, 24);
        let k = g.building_kind_index(1, "sunken_colony").unwrap();
        g.building_combat[k].attacks[0].cooldown = 4;
        let tower = g.add_building(k, 2, 4, 7, true);
        let u = place(&mut g, 1, "scv", 1, (12, 8))[0];
        g.order_hold(&[u]);
        let mut art = MatchArt::new(&g);
        let advance = |g: &mut Game, art: &mut MatchArt| {
            g.step();
            art.update(g);
        };
        for _ in 0..6 {
            advance(&mut g, &mut art);
        }
        assert_eq!(art.buildings.shots.len(), 2);
        let key = (tower, 1, 0);
        let first = &art.buildings.shots[&key];
        let (was, arrives) = (first.to, first.arrives);
        g.world.unit_mut(u).unwrap().pos = Pos::tile_center(12, 9);
        g.buildings[0].hp = 0;
        advance(&mut g, &mut art);
        assert!(g.building(tower).is_none());
        assert_ne!(art.buildings.shots[&key].to, was);
        assert_eq!(art.buildings.shots[&key].arrives, arrives);
        while art.clock() < arrives {
            advance(&mut g, &mut art);
        }
        assert_eq!(art.buildings.shots.len(), 2);
        assert_eq!(g.shots.len(), 1);
        assert!(g.fighter(u).unwrap().hp < g.max_hp(g.world.unit(u).unwrap().kind));
        for _ in 0..TICKS_PER_SECOND {
            advance(&mut g, &mut art);
        }
        assert!(art.buildings.shots.is_empty());
    }
}
