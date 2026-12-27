//! Native-size building pictures, keyed by faction data rather than building names.
//! See art/beetles/buildings/README.md for the sheet layout and anchor convention.
use super::*;
use autorts_sim::art::{TOWER_FPS, TOWER_FRAMES};
use autorts_sim::game::Building;

mod gaze;

const FRAMES: usize = TOWER_FRAMES as usize;
const TOWER_BASE: i32 = 12;
type Point = (i32, i32);

struct Tower {
    // Lasers are drawn between the sockets and target instead of using a flying sprite.
    shot: Option<&'static [u8]>,
    travel: usize,
    muzzle: [Point; 8],
}

struct Spec {
    site: fn() -> &'static construction::Kit,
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

impl Spec {
    /// Upgraded halls keep the activity and idle rules of the original building.
    fn family(&self) -> &'static str {
        self.name.strip_suffix("_2").or_else(|| self.name.strip_suffix("_3")).unwrap_or(self.name)
    }

    /// Its place in `ART`.
    fn place(&self) -> usize {
        ART.iter().position(|s| s.name == self.name).expect("every spec is in the list")
    }
}

macro_rules! file {
    ($set:ident, $name:literal, $suffix:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"), "/../../art/", stringify!($set), "/buildings/", $name, $suffix, ".png"
        ))
    };
}

mod construction;

macro_rules! sprite {
    ($set:ident, $name:literal, $size:expr, $rows:literal, $anchor:expr, $shade:expr, $frames:expr, $tower:expr) => {
        Spec {
            site: construction::$set,
            name: $name,
            footprint: $size,
            rows: $rows,
            anchor: $anchor,
            shadow_anchor: $shade,
            shadow_frames: $frames,
            colour: file!($set, $name, ""),
            mask: file!($set, $name, ".mask"),
            shadow: file!($set, $name, ".shadow"),
            tower: $tower,
            sheet: OnceLock::new(),
        }
    };
}

#[rustfmt::skip]
static ART: [Spec; 41] = [
    sprite!(beetles, "great_nest",  (4, 3), 1, (64, 119), (62, 42), 1, None),
    sprite!(beetles, "supply_pod",  (2, 2), 3, (32, 59),  (25, 30), 1, None),
    sprite!(beetles, "extractor",   (2, 2), 1, (32, 57),  (28, 27), 1, None),
    sprite!(beetles, "observatory", (3, 3), 1, (48, 90),  (45, 37), FRAMES, None),
    sprite!(beetles, "warren",      (3, 2), 1, (48, 62),  (46, 39), FRAMES, None),
    sprite!(beetles, "roost",       (2, 2), 1, (32, 105), (29, 21), 1, None),
    sprite!(beetles, "beast_den",   (4, 3), 1, (64, 104), (62, 53), 1, None),
    sprite!(beetles, "spitter", (2, 2), 8, (48, 100), (29, 14), FRAMES, Some(Tower {
        shot: Some(file!(beetles, "spitter", ".shot")), travel: 8,
        muzzle: [(0,-28), (23,-37), (27,-51), (23,-65), (0,-74), (-23,-65), (-27,-51), (-23,-37)],
    })),
    sprite!(beetles, "needle", (2, 2), 8, (48, 100), (29, 14), FRAMES, Some(Tower {
        shot: Some(file!(beetles, "needle", ".shot")), travel: 6,
        muzzle: [(0,-20), (35,-31), (40,-51), (35,-71), (0,-86), (-35,-71), (-40,-51), (-35,-31)],
    })),
    sprite!(amphibians, "lotus_hall",      (4, 3), 1, (64, 123), (59, 62), 1, None),
    sprite!(amphibians, "lily_pond",       (2, 2), 4, (32, 59),  (30, 48), 1, None),
    sprite!(amphibians, "springwheel",     (2, 2), 1, (32, 62),  (30, 34), 1, None),
    sprite!(amphibians, "marsh_alchemist", (3, 3), 1, (48, 110), (48, 54), 1, None),
    sprite!(amphibians, "reedguard",       (3, 2), 1, (48, 86),  (45, 47), 1, None),
    sprite!(amphibians, "nursery",         (2, 2), 1, (32, 105), (28, 16), FRAMES, None),
    sprite!(amphibians, "drum_lodge",      (4, 3), 1, (64, 108), (63, 47), 1, None),
    sprite!(amphibians, "pearl_sling", (2, 2), 8, (48, 100), (29, 27), FRAMES, Some(Tower {
        shot: Some(file!(amphibians, "pearl_sling", ".shot")), travel: 8,
        muzzle: [(0,-65), (12,-68), (15,-77), (11,-84), (0,-87), (-11,-84), (-15,-77), (-12,-68)],
    })),
    sprite!(dinosaurs, "sun_gate",       (4, 3), 1, (64, 122), (63, 41), 1, None),
    sprite!(dinosaurs, "clutch_vault",   (2, 2), 2, (32, 59),  (31, 32), FRAMES, None),
    sprite!(dinosaurs, "deepwell",       (2, 2), 1, (32, 59),  (31, 19), 1, None),
    sprite!(dinosaurs, "fossil_archive", (3, 3), 1, (48, 105), (47, 59), 1, None),
    sprite!(dinosaurs, "horn_guard",     (3, 2), 1, (48, 105), (47, 67), 1, None),
    sprite!(dinosaurs, "ember_eye",      (2, 2), 1, (32, 105), (31, 40), 1, None),
    sprite!(dinosaurs, "titan_works",    (4, 3), 1, (64, 144), (60, 72), 1, None),
    sprite!(dinosaurs, "stone_gaze", (2, 2), 8, (48, 100), (31, 29), FRAMES, Some(Tower {
        shot: None, travel: 10, muzzle: gaze::CENTRES,
    })),
    sprite!(robots, "turbine", (2, 2), 1, (32, 60), (31, 33), 1, None),
    sprite!(robots, "relay", (3, 3), 1, (48, 107), (42, 47), FRAMES, None),
    sprite!(robots, "works", (4, 3), 1, (64, 121), (60, 59), 1, None),
    sprite!(aliens, "cube_cache", (2, 2), 1, (32, 73), (28, 26), 1, None),
    sprite!(aliens, "phase_gate", (3, 3), 1, (48, 103), (42, 38), 1, None),
    sprite!(aliens, "player_hub", (4, 3), 1, (64, 126), (61, 61), 1, None),
    // Hall upgrades are designer choices, outside the draft's pool of starting pictures.
    sprite!(beetles, "great_nest_2",       (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(beetles, "great_nest_3",       (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(amphibians, "lotus_hall_2",    (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(amphibians, "lotus_hall_3",    (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(dinosaurs, "sun_gate_2",       (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(dinosaurs, "sun_gate_3",       (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(aliens, "player_hub_2",        (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(aliens, "player_hub_3",        (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(robots, "works_2",             (4, 3), 1, (64, 164), (64, 80), 1, None),
    sprite!(robots, "works_3",             (4, 3), 1, (64, 164), (64, 80), 1, None),
];

/// Only opaque pixels, in coordinates relative to the ground anchor. Cache the
/// geometry once across matches. A match only needs its own colour tables.
#[derive(Clone, Copy)]
struct Dot {
    x: i8,
    y: i16, // Titan Works rises more than 128 pixels above its anchor.
    ink: u16,
}
type Frame = Vec<Dot>;

struct Sheet {
    body: Vec<Frame>,
    projections: Vec<OnceLock<construction::Projection>>,
    idle: Option<Frame>,
    lanterns: Vec<Frame>,
    /// One fixed target per variant or facing, relative to the drawn anchor.
    targets: Vec<Point>,
    shade: Vec<Frame>,
    shots: Vec<Frame>,
    inks: Vec<(Rgb, u8)>,
    /// How many pixels each is.
    uses: Vec<u32>,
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

// Match the original blue shade independently of the chosen team colour.
fn team_inks(rgb: Rgb) -> [Index; 2] {
    let blue = colors::team_band(colors::TEAM_AS_DRAWN).map(lab);
    let l = lab(rgb);
    let i = (0..blue.len()).min_by(|&a, &b| d2(l, blue[a]).total_cmp(&d2(l, blue[b]))).unwrap();
    std::array::from_fn(|side| (colours::band(side).start + i) as Index)
}

impl Sheet {
    fn load(spec: &Spec) -> Self {
        use png::ColorType::{Grayscale, Rgba};
        let (mut inks, mut uses) = (Vec::new(), Vec::new());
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
                    let ink = *keys.entry((rgb, part)).or_insert_with(|| {
                        inks.push((rgb, part));
                        uses.push(0);
                        u16::try_from(inks.len() - 1).unwrap()
                    });
                    uses[ink as usize] += 1;
                    ink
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
        let shots = match &spec.tower {
            Some(Tower { shot: Some(sheet), travel, .. }) => frames(sheet, None, travel * 2, (40, 40), false),
            _ => Vec::new(),
        };
        let idle = if spec.name == "marsh_alchemist" {
            frames(
                file!(amphibians, "marsh_alchemist", ".idle"),
                Some(file!(amphibians, "marsh_alchemist", ".idle.mask")),
                1, spec.anchor, false,
            ).pop()
        } else {
            None
        };
        // These two 5x3 insets keep flickering even when the hall is idle.
        let mut lanterns = Vec::new();
        if spec.family() == "lotus_hall" {
            for frame in &body {
                lanterns.push(frame.iter().filter(|p| {
                    matches!(p.x as i32 + spec.anchor.0, 40..=44 | 83..=87)
                        && (-20..=-18).contains(&p.y)
                }).copied().collect());
            }
        }
        let light = stats.map(|(sum, n, max)| ((sum / n.max(1) as f64).max(1.) as f32, max));
        let projections = (0..spec.rows).map(|_| OnceLock::new()).collect();
        Self { body, projections, idle, lanterns, targets, shade, shots, inks, uses, light }
    }

    /// The colour an ink is drawn in, in the building's skins.
    fn worn(&self, (rgb, part): (Rgb, u8), skins: Skins) -> Rgb {
        let Some(k) = (part as usize).checked_sub(2) else { return rgb };
        let (mean, peak) = self.light[k];
        skins[k].map_or(rgb, |base| colors::shade(base, lum(rgb) / mean, peak / mean))
    }

    fn tables(&self, c: &Colours, skins: Skins) -> [Vec<Index>; 2] {
        let inks: Vec<[Index; 2]> = self.inks.iter()
            .map(|&(rgb, part)| if part == 1 { team_inks(rgb) } else { [c.nearest(self.worn((rgb, part), skins)); 2] })
            .collect();
        std::array::from_fn(|side| inks.iter().map(|i| i[side]).collect())
    }
}

/// A building's colours in its skins, for a match's to be fitted to: its fixed materials and
/// its two recolourable ones, near shades together, each weighing the square root of its
/// pixels, as a creature's do.
pub(super) fn colours_of(art: usize, skins: Skins) -> Vec<colours::Group> {
    let sheet = ART[art].sheet.get_or_init(|| Sheet::load(&ART[art]));
    let mut parts: [BTreeMap<[u8; 3], ([f32; 3], f32)>; 3] = Default::default();
    for (&(rgb, part), &n) in sheet.inks.iter().zip(&sheet.uses).filter(|(i, _)| i.1 != 1) {
        let c = sheet.worn((rgb, part), skins);
        let (sum, all) = parts[(part as usize).saturating_sub(1)].entry(c.map(|v| v >> 3)).or_default();
        for (s, v) in sum.iter_mut().zip(c) {
            *s += v as f32 * n as f32;
        }
        *all += n as f32;
    }
    parts.map(|p| p.into_values().map(|(sum, n)| (sum.map(|s| (s / n).round() as u8), n.sqrt())).collect()).into()
}

pub(crate) fn sprite_names(armed: bool) -> impl Iterator<Item = &'static str> {
    ART.iter().filter(move |s| s.tower.is_some() == armed).map(|s| s.name)
}

fn selected(name: Option<&str>, armed: bool) -> Option<&'static Spec> {
    let name = name?;
    ART.iter().find(|s| s.name == name && s.tower.is_some() == armed)
}

/// Adds a building's chosen art to what a screen shows. False if it has none.
pub(crate) fn show(shown: &mut Shown, def: &autorts_sim::data::Building) -> bool {
    let Some(spec) = selected(def.sprite.as_deref(), !def.attacks.is_empty()) else { return false };
    shown.building(spec.place(), skins_of(def.skin.as_deref(), def.skin2.as_deref()));
    true
}

/// A thumbnail in the designer, using the same two materials and team ramp as a match, in the
/// screen's colours (`show`).
pub(crate) fn preview(
    fb: &mut Framebuffer, c: &Colours, def: &autorts_sim::data::Building, x: i32, y: i32, size: i32,
) -> bool {
    let Some(spec) = selected(def.sprite.as_deref(), !def.attacks.is_empty()) else { return false };
    let sheet = spec.sheet.get_or_init(|| Sheet::load(spec));
    let frame = sheet.idle.as_ref().unwrap_or(&sheet.body[0]);
    let tables = sheet.tables(c, skins_of(def.skin.as_deref(), def.skin2.as_deref()));
    let bounds = |coord: fn(&Dot) -> i32| {
        let lo = frame.iter().map(coord).min().unwrap();
        (lo, frame.iter().map(coord).max().unwrap() - lo + 1)
    };
    let (left, w) = bounds(|p| p.x as i32);
    let (top, h) = bounds(|p| p.y as i32);
    let scale = |d: i32| d * (size - 4) / w.max(h).max(size - 4);
    let ox = x + (size - scale(w)) / 2;
    let oy = y + (size - scale(h)) / 2;
    for p in frame {
        let xx = ox + scale(p.x as i32 - left);
        let yy = oy + scale(p.y as i32 - top);
        fb.px[yy as usize * FB_W + xx as usize] = tables[0][p.ink as usize];
    }
    true
}

/// Adds a picture to what a screen shows, by its name.
pub(crate) fn show_picture(shown: &mut Shown, name: &str) {
    if let Some(spec) = selected(Some(name), false) {
        shown.building(spec.place(), [None; 2]);
    }
}

/// A picture's colour tables, in a screen's colours, for `stand`.
pub(crate) fn table_of(c: &Colours, name: &str) -> Vec<Index> {
    let Some(spec) = selected(Some(name), false) else { return Vec::new() };
    let [mine, _] = spec.sheet.get_or_init(|| Sheet::load(spec)).tables(c, [None; 2]);
    mine
}

/// How far a picture reaches left, right and up from the middle of its footprint's near side.
#[cfg(test)]
pub(crate) fn reach(name: &str) -> (i32, i32, i32) {
    let spec = selected(Some(name), false).expect("a picture");
    let sheet = spec.sheet.get_or_init(|| Sheet::load(spec));
    let frame = sheet.idle.as_ref().unwrap_or(&sheet.body[0]);
    let far = |of: fn(&Dot) -> i32| frame.iter().map(of).max().unwrap();
    (far(|p| -(p.x as i32)), far(|p| p.x as i32) + 1, far(|p| -(p.y as i32)))
}

/// A building on a screen as it stands in a match, idle and full size, with its shadow: `at`
/// is the middle of its footprint's near side, and only what's in `within` (its left, top,
/// right and bottom) is drawn.
pub(crate) fn stand(fb: &mut Framebuffer, name: &str, table: &[Index], at: (i32, i32), within: (i32, i32, i32, i32)) {
    let Some(spec) = selected(Some(name), false) else { return };
    let sheet = spec.sheet.get_or_init(|| Sheet::load(spec));
    paint_in(fb, &sheet.shade[0], at, None, within);
    paint_in(fb, sheet.idle.as_ref().unwrap_or(&sheet.body[0]), at, Some(table), within);
}

// Automatic choice for buildings without a selected sprite. Use the wired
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

/// A building's picture: which of its sheet's rows, and how far along it.
pub(crate) type Pose = (usize, usize);

struct Kind {
    spec: &'static Spec,
    sheet: &'static Sheet,
    tables: [Vec<Index>; 2],
    /// Its set's building site, painted when it's first drawn.
    site: OnceLock<construction::Painted>,
    // Only Sun Gates and Clutch Vaults need history. Units are 1/TICKS_PER_SECOND of a frame.
    motion: BTreeMap<u32, u64>,
}

pub(crate) struct Buildings {
    kinds: Vec<Option<Kind>>,
    colours: Arc<Colours>,
    /// The site of a building with no art of its own.
    site: OnceLock<construction::Painted>,
    /// The Stone Gaze's beam.
    heat: [Index; 5],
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
    /// The ground it passes over, from the tower's middle to its target's spot.
    ground: (Point, Point),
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
    fn advance(&mut self, b: &Building, ticks: u64) {
        let rate = TICKS_PER_SECOND as u64;
        match self.spec.family() {
            "sun_gate" => {
                let t = self.motion.entry(b.id).or_default();
                let open = 16 * rate;
                let cycle = (FRAMES as u64 - 16) * rate;
                if b.active.is_empty() {
                    *t = (*t).min(open).saturating_sub(18 * ticks);
                } else {
                    *t += 18 * ticks;
                    if *t >= open {
                        *t = open + (*t - open) % cycle;
                    }
                }
            }
            "clutch_vault" => {
                // Existing vaults start closed. On completion show cells 1..=16 just once.
                self.motion.entry(b.id)
                    .and_modify(|t| *t = (*t + 12 * ticks).min(17 * rate))
                    .or_insert(if ticks == 0 { 17 * rate } else { rate });
            }
            _ => {}
        }
    }

    fn position(&self, g: &Game, b: &Building, cam: Camera) -> Point {
        let centre = g.building_center(b);
        let bottom = if self.spec.tower.is_some() { TOWER_BASE } else { self.spec.footprint.1 * TILE_PX / 2 };
        (centre.x / SUB - cam.x, centre.y / SUB + bottom - cam.y)
    }

    fn pose(&self, g: &Game, b: &Building) -> Pose {
        if self.spec.tower.is_some() {
            let origin = g.building_center(b);
            let latest =
                b.swings.iter().enumerate().filter_map(|(i, s)| s.map(|sw| (i, sw))).max_by_key(|(_, sw)| sw.started);
            if let Some((i, sw)) = latest {
                let row = facing_to(origin, sw.aim);
                let action = Act::new(&g.building_combat[b.kind].attacks[i], sw.started, sw.at, row);
                let clock = g.world.tick.saturating_sub(1);
                let frame = if self.spec.name == "stone_gaze" && clock >= sw.at {
                    // Only compress the windup. The sockets stay lit while the beams are firing.
                    autorts_sim::art::TOWER_LAUNCH as usize
                        + ((clock - sw.at) * TOWER_FPS as u64 / TICKS_PER_SECOND as u64) as usize
                } else {
                    action.frame(clock)
                };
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
        let fps = if matches!(self.spec.family(), "great_nest" | "lotus_hall") { 18 } else { 12 };
        let time = |ticks: u64| ticks * fps / TICKS_PER_SECOND as u64;
        let frame = if let Some(t) = self.motion.get(&b.id) {
            let frame = t / TICKS_PER_SECOND as u64;
            if self.spec.name == "clutch_vault" && frame >= 17 { 0 } else { frame }
        } else if matches!(self.spec.name, "supply_pod" | "lily_pond") {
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

/// Each kind of building's art and skins, None for one drawn without any.
pub(super) type Chosen = Vec<Option<(usize, Skins)>>;

pub(super) fn chosen(g: &Game) -> Chosen {
    g.building_kinds
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let def = g.factions[k.faction].buildings.iter().find(|d| d.id == k.id)?;
            let chosen = selected(def.sprite.as_deref(), !g.building_combat[i].attacks.is_empty());
            if chosen.is_none() && (k.w < 2 || k.h < 2) { return None; }
            // Compact buildings (e.g. a 2x2 technology annex) use the narrow
            // spire. Never resample a sprite to fit another team's footprint.
            let name = match (role(g, i), k.w) {
                ("observatory" | "warren", 2) => "roost",
                ("great_nest", 2..=3) => "supply_pod",
                (name, _) => name,
            };
            // Auto follows the most recent explicit hall in this upgrade line. Each
            // counts_as chain runs from the original building to the current kind.
            let upgrade = || {
                if name != "great_nest" || k.counts_as.len() < 2 { return None; }
                let family = k.counts_as.iter().rev().skip(1).find_map(|&prior| {
                    let old = &g.building_kinds[prior];
                    let d = g.factions[old.faction].buildings.iter().find(|d| d.id == old.id)?;
                    selected(d.sprite.as_deref(), false).map(Spec::family)
                }).unwrap_or(name);
                let tier = k.counts_as.len().min(3);
                selected(Some(&format!("{family}_{tier}")), false)
                    .or_else(|| selected(Some(&format!("great_nest_{tier}")), false))
            };
            let spec = chosen.or_else(upgrade).or_else(|| ART.iter().find(|s| s.name == name))?;
            Some((spec.place(), skins_of(def.skin.as_deref(), def.skin2.as_deref())))
        })
        .collect()
}

/// The colours the buildings' effects are drawn in, for the match's to be fitted to.
pub(super) fn hues(chosen: &Chosen) -> impl Iterator<Item = Rgb> {
    let gazes = chosen.iter().flatten().any(|&(art, _)| ART[art].name == "stone_gaze");
    gaze::HEAT.into_iter().filter(move |_| gazes)
}

impl Buildings {
    pub(super) fn new(g: &Game, chosen: &Chosen, c: &Arc<Colours>) -> Self {
        let kind = |&(art, skins): &(usize, Skins)| {
            let spec = &ART[art];
            let sheet = spec.sheet.get_or_init(|| Sheet::load(spec));
            Kind { spec, sheet, tables: sheet.tables(c, skins), site: OnceLock::new(), motion: BTreeMap::new() }
        };
        let mut art = Self {
            shots: BTreeMap::new(),
            kinds: chosen.iter().map(|k| k.as_ref().map(kind)).collect(),
            colours: c.clone(),
            site: OnceLock::new(),
            heat: gaze::HEAT.map(|rgb| c.nearest(rgb)),
        };
        art.advance(g, 0);
        art
    }

    pub(super) fn advance(&mut self, g: &Game, ticks: u32) {
        // Playback must not depend on the camera or how often a frame is painted.
        for (i, kind) in self.kinds.iter_mut().enumerate() {
            if let Some(k) = kind {
                k.motion.retain(|&id, _| g.building(id).is_some_and(|b| b.complete && b.kind == i));
            }
        }
        for b in &g.buildings {
            if b.complete && let Some(k) = &mut self.kinds[b.kind] {
                k.advance(b, ticks as u64);
            }
        }
    }

    pub(crate) fn has(&self, b: &Building) -> bool {
        !b.complete || self.kinds[b.kind].is_some()
    }

    /// Which of its pictures a building shows now, if it has any.
    pub(crate) fn pose(&self, g: &Game, b: &Building) -> Option<Pose> {
        self.kinds[b.kind].as_ref().map(|k| k.pose(g, b))
    }

    /// Draws the buildings, or with someone looking, those they see and those they remember.
    pub(crate) fn draw(&self, fb: &mut Framebuffer, g: &Game, cam: Camera, seen: Option<&fog::Seen>) {
        let mut visible = Vec::with_capacity(g.buildings.len());
        for (b, glimpse) in fog::buildings(g, seen) {
            let kind = self.kinds[b.kind].as_ref();
            let reveal = if !b.complete {
                let def = &g.building_kinds[b.kind];
                let (slot, kit) = kind.map_or((&self.site, construction::beetles as fn() -> _), |k| (&k.site, k.spec.site));
                let site = slot.get_or_init(|| kit().painted(&self.colours));
                let Some(phase) = construction::draw_site(fb, b, def, cam, site, kind.is_some()) else { continue };
                Some(phase)
            } else {
                None
            };
            let Some(k) = kind else { continue };
            let at = k.position(g, b, cam);
            if at.0 < -128 || at.0 >= VIEW_W + 128 || at.1 < -128 || at.1 >= VIEW_H + k.spec.anchor.1 {
                continue;
            }
            let (row, f) = glimpse.and_then(|s| s.pose).unwrap_or_else(|| k.pose(g, b));
            let n = k.spec.shadow_frames;
            let shade = &k.sheet.shade[row * n + f % n];
            if let Some(phase) = reveal {
                construction::shadow(fb, shade, at, phase);
            } else {
                paint(fb, shade, at, None);
            }
            let idle = k.sheet.idle.as_ref().filter(|_| b.active.is_empty());
            let frame = idle.unwrap_or(&k.sheet.body[row * FRAMES + f]);
            visible.push((at, k, row, frame, side(b.owner), reveal, glimpse.map_or(g.world.tick, |s| s.tick)));
        }
        visible.sort_by_key(|(at, ..)| at.1);
        for (at, k, row, frame, owner, reveal, tick) in visible {
            let table = &k.tables[owner];
            if let Some(phase) = reveal {
                // A moving idle loop must keep the same silhouette throughout the scan.
                let first = k.sheet.idle.as_ref().unwrap_or(&k.sheet.body[row * FRAMES]);
                let scan = k.sheet.projections[row].get_or_init(|| construction::Projection::new(first, k));
                scan.paint(fb, at, first, table, owner, phase);
                continue;
            }
            paint(fb, frame, at, Some(table));
            if !k.sheet.lanterns.is_empty() {
                let f = tick * 18 / TICKS_PER_SECOND as u64;
                paint(fb, &k.sheet.lanterns[f as usize % FRAMES], at, Some(table));
            }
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
        for (&(id, launched, _), shot) in &self.shots {
            let clock = g.world.tick.saturating_sub(1);
            let Some(((x, y), i)) = shot.pose(clock) else { continue };
            let spot = |(x, y): Point| (x as f32, y as f32);
            let ends = fog::Ends { owner: shot.owner, from: Target::Building(id), to: shot.target };
            let shows = fog::shows(g, player, ends, spot(shot.ground.0), spot(shot.ground.1));
            let k = self.kinds[shot.kind].as_ref().unwrap();
            if k.sheet.shots.is_empty() {
                let aligned = g.building(id).is_some_and(|b| {
                    b.kind == shot.kind && b.swings.iter().flatten().any(|sw| sw.at == launched)
                        && k.pose(g, b).0 == shot.row
                });
                gaze::draw(fb, cam, shot, clock, aligned, k.sheet, self.heat, shows);
                continue;
            }
            let gone = clock.saturating_sub(shot.launched) as f32 / (shot.arrives - shot.launched).max(1) as f32;
            if !shows.contains(&gone.min(1.0)) {
                continue;
            }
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
            let spot = |p: Pos| (p.x / SUB, p.y / SUB);
            let shot = shots.entry((id, s.launched, s.shot)).or_insert_with(|| {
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
                    to: spot(s.aim),
                    ground: (spot(s.from), spot(s.aim)),
                    travel: tower.travel,
                }
            });
            shot.ground.1 = spot(s.aim);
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

fn paint(fb: &mut Framebuffer, frame: &Frame, at: Point, table: Option<&[Index]>) {
    paint_in(fb, frame, at, table, (0, 0, VIEW_W, VIEW_H));
}

/// The same, in a part of the screen: its left, top, right and bottom.
fn paint_in(fb: &mut Framebuffer, frame: &Frame, (x, y): Point, table: Option<&[Index]>, (left, top, right, end): (i32, i32, i32, i32)) {
    for p in frame {
        let (x, y) = (x + p.x as i32, y + p.y as i32);
        if (left..right).contains(&x) && (top..end).contains(&y) {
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
            let tables = sheet.tables(&Colours::of(&Shown::default()), [None; 2]);
            for f in &sheet.body {
                assert!(f.iter().any(|p| tables[0][p.ink as usize] != tables[1][p.ink as usize]), "{}", s.name);
            }
            if let Some(t) = &s.tower && t.shot.is_some() {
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
        let buildings = MatchArt::new(&g).buildings;
        for (k, kind) in g.building_kinds.iter().zip(&buildings.kinds) {
            assert!(kind.is_some(), "{}", k.id);
        }
    }

    /// Every building of a drafted deck takes the room of the picture it's drawn as, in every
    /// setup, whichever of its pictures is chosen.
    #[test]
    fn a_decks_buildings_are_the_size_of_their_pictures() {
        use autorts_sim::cards::{Deck, faction, pictures, setups};
        use autorts_sim::data::{RULES_TOML, Rules};
        use autorts_sim::game::MapResources;
        use autorts_sim::map::Map;
        let mut drawn = BTreeSet::new();
        let decks = (1..=20).flat_map(|seed| (0..setups().len()).map(move |setup| (seed, setup)));
        for (seed, setup) in decks {
            // (A deck's buildings in the first pictures they can have, or the next ones each time.)
            let deck = Deck::drafted_on(setup, seed);
            let plain = faction(&deck).unwrap();
            let look = plain.buildings.iter().map(|b| {
                let can = pictures(&plain, b);
                (b.id.clone(), can[seed as usize % can.len()].name.to_string())
            });
            let f = faction(&Deck { look: look.collect(), ..deck.clone() }).unwrap();
            let wears: Vec<String> = f.buildings.iter().map(|b| b.sprite.clone().unwrap()).collect();
            let g = Game::new(
                Map::parse(&vec![".".repeat(32); 24].join("\n")).unwrap(),
                MapResources { matter_per_patch: 0, energy_per_node: 0 },
                Rules::parse(RULES_TOML).unwrap(),
                vec![f],
                &[0, 0],
            );
            for ((k, art), wears) in g.building_kinds.iter().zip(chosen(&g)).zip(wears) {
                let spec = &ART[art.unwrap().0];
                let (name, (w, h)) = (spec.name, spec.footprint);
                assert_eq!((k.w, k.h), (w, h), "{}, seed {seed}: {} is drawn as the {name}", setups()[setup].name, k.id);
                assert_eq!(name, wears);
                drawn.insert(name.to_string());
            }
        }
        // (No unit of a deck's is a Holoplayer yet, so none of theirs came up.)
        let never: Vec<_> = ART.iter().filter(|s| s.tower.is_none() && s.name == s.family() && !drawn.contains(s.name)).map(|s| s.name).collect();
        assert_eq!(never, ["cube_cache", "phase_gate", "player_hub"]);
    }

    /// Decks draw from the base pictures, excluding towers and upgraded halls.
    #[test]
    fn a_decks_pictures_are_the_size_they_say() {
        use autorts_sim::art::BUILDING_PICTURES;
        assert_eq!(ART.iter().filter(|s| s.tower.is_none() && s.name == s.family()).count(), BUILDING_PICTURES.len());
        for p in &BUILDING_PICTURES {
            let (w, h) = selected(Some(p.name), false).unwrap_or_else(|| panic!("no {}", p.name)).footprint;
            assert_eq!(p.role.size(), [w as u32, h as u32], "{}", p.name);
        }
    }

    #[test]
    fn hall_art_follows_upgrades_unless_the_designer_chooses_a_picture() {
        use autorts_sim::data::{Faction, RULES_TOML, Rules};
        use autorts_sim::game::MapResources;
        use autorts_sim::map::Map;

        let f = Faction::parse(include_str!("../../../../data/templates/tiered_hall.toml")).unwrap();
        let mut g = Game::new(
            Map::parse(&vec![".".repeat(32); 24].join("\n")).unwrap(),
            MapResources { matter_per_patch: 0, energy_per_node: 0 },
            Rules::parse(RULES_TOML).unwrap(),
            vec![f],
            &[0, 0],
        );
        let pictures = |g: &Game| {
            let art = chosen(g);
            ["hall", "hall_ii", "hall_iii"].map(|id| ART[art[g.building_kind_index(0, id).unwrap()].unwrap().0].name)
        };
        assert_eq!(pictures(&g), ["great_nest", "great_nest_2", "great_nest_3"]);
        for family in ["lotus_hall", "sun_gate", "works", "player_hub"] {
            g.factions[0].buildings.iter_mut().find(|b| b.id == "hall").unwrap().sprite = Some(family.into());
            let [base, second, third] = pictures(&g);
            assert_eq!(base, family);
            assert_eq!(second, format!("{family}_2"));
            assert_eq!(third, format!("{family}_3"));
        }
        g.factions[0].buildings.iter_mut().find(|b| b.id == "hall_ii").unwrap().sprite = Some("sun_gate".into());
        assert_eq!(pictures(&g), ["player_hub", "sun_gate", "sun_gate_3"]);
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
        assert_eq!(names.len(), 9);
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        let hall = g.building_kind_index(0, "command_center").unwrap();
        let id = g.add_building(hall, 1, 2, 2, false);
        let art = MatchArt::new(&g).buildings;
        assert!(art.has(g.building(id).unwrap()));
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
            let changed = k.sheet.tables(&art.colours, skin);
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
    fn gate_reverses_without_a_restart_and_vaults_only_close_on_completion() {
        use autorts_sim::game::{Active, Job};
        let mut g = flat_game(48, 32);
        let hall = g.building_kind_index(0, "command_center").unwrap();
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        for (id, sprite) in [("command_center", "sun_gate"), ("supply_depot", "clutch_vault")] {
            g.factions[0].buildings.iter_mut().find(|b| b.id == id).unwrap().sprite = Some(sprite.into());
        }
        let gate = g.add_building(hall, 1, 1, 1, true);
        let old = g.add_building(depot, 1, 7, 1, true);
        let vault = g.add_building(depot, 1, 10, 1, false);
        let mut art = MatchArt::new(&g).buildings;
        let pose = |art: &Buildings, g: &Game, id| {
            let b = g.building(id).unwrap();
            art.kinds[b.kind].as_ref().unwrap().pose(g, b)
        };
        assert_eq!(pose(&art, &g, old).1, 0);
        let job = Active { job: Job::Train { kind: g.unit_kind_index(0, "scv").unwrap(), gather: None }, ticks_left: 8 };
        g.buildings[0].active.push(job.clone());
        g.buildings[2].complete = true;
        art.advance(&g, 1);
        let row = pose(&art, &g, vault).0;
        assert_eq!(pose(&art, &g, vault).1, 1);
        art.advance(&g, 11);
        assert_eq!(pose(&art, &g, gate).1, 9);
        g.buildings[0].active.clear();
        art.advance(&g, 4);
        assert_eq!(pose(&art, &g, gate).1, 6);
        g.buildings[0].active.push(job);
        art.advance(&g, 16);
        assert_eq!(pose(&art, &g, gate).1, 18);
        assert_eq!(pose(&art, &g, vault), (row, 16));
        art.advance(&g, 1);
        assert_eq!(pose(&art, &g, vault), (row, 0));
        for _ in 0..150 {
            art.advance(&g, 1);
            assert!(pose(&art, &g, gate).1 >= 16);
            assert_eq!(pose(&art, &g, vault), (row, 0));
        }
        g.buildings[0].active.clear();
        art.advance(&g, 24);
        assert_eq!(pose(&art, &g, gate).1, 0);
    }

    #[test]
    fn chosen_towers_follow_the_same_damage_schedule_and_render_their_own_shots() {
        let mut reference = None;
        for name in ["spitter", "pearl_sling", "stone_gaze"] {
            let mut g = flat_game(32, 24);
            let k = g.building_kind_index(1, "sunken_colony").unwrap();
            let def = g.factions[1].buildings.iter_mut().find(|b| b.id == "sunken_colony").unwrap();
            def.sprite = Some(name.into());
            let tower = g.add_building(k, 2, 4, 7, true);
            let victim = place(&mut g, 1, "scv", 1, (11, 8))[0];
            g.order_hold(&[victim]);
            let mut art = MatchArt::new(&g);
            let mut fb = Framebuffer::new();
            assert_eq!(art.buildings.kinds[k].as_ref().unwrap().spec.name, name);
            let mut hp = Vec::new();
            let mut hit = false;
            for _ in 0..40 {
                g.step();
                art.update(&g);
                hp.push(g.fighter(victim).map_or(0, |u| u.hp));
                fb.px.fill(0);
                art.buildings.draw_shots(&mut fb, &g, Camera { x: 0, y: 0 }, None);
                if let Some(shot) = art.buildings.shots.values().next() {
                    assert!(shot.to.1 < g.world.unit(victim).unwrap().pos.y / SUB);
                    if art.clock() == shot.arrives {
                        hit = true;
                        assert!(fb.px.iter().any(|&x| x != 0));
                        assert!(hp.last() < hp.first());
                        assert!(!g.shots.iter().any(|s| s.source == Target::Building(tower)));
                    }
                }
            }
            assert!(hit);
            assert_eq!(reference.get_or_insert(hp.clone()), &hp);
        }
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
        art.buildings.draw(&mut fb, &g, Camera { x: 288, y: 256 - VIEW_H }, None);
        assert!(fb.px[..VIEW_H as usize * FB_W].iter().any(|&c| c != 0));
        assert!(fb.px[VIEW_H as usize * FB_W..].iter().all(|&c| c == 0));
    }

    /// Shots from out of sight show only over ground the player sees: a beam, a thrown thing, a
    /// breath of fire, a tower's shot and its rays, all from a cliff's top at a unit below that
    /// can't see up it.
    #[test]
    fn shots_dont_point_at_whoever_fired_from_out_of_sight() {
        use autorts_sim::fights::game_drawn_as;
        let map: Vec<String> = (0..24).map(|y| if y < 8 { "'" } else if y == 8 { "#" } else { "." }.repeat(32)).collect();
        for from in ["raptor", "beetle1", "salamander", "tower", "stone_gaze"] {
            let unit = !matches!(from, "tower" | "stone_gaze");
            let mut g = game_drawn_as(&map.join("\n"), &[("hydralisk", if unit { from } else { "raptor" })]);
            if unit {
                place(&mut g, 2, "hydralisk", 1, (10, 6));
            } else {
                if from == "stone_gaze" {
                    g.factions[1].buildings.iter_mut().find(|b| b.id == "sunken_colony").unwrap().sprite = Some(from.into());
                }
                let k = g.building_kind_index(1, "sunken_colony").unwrap();
                g.add_building(k, 2, 9, 4, true);
            }
            let victim = place(&mut g, 1, "goliath", 1, (10, 10));
            g.order_hold(&victim);
            let mut art = MatchArt::new(&g);
            // How high up the screen the shots reach, for player 1 and for anyone.
            let mut top = [VIEW_H; 2];
            for _ in 0..4 * TICKS_PER_SECOND {
                g.step();
                art.update(&g);
                let draw = |art: &MatchArt, player| {
                    let mut fb = Framebuffer::new();
                    crate::view::draw_match(&mut fb, &g, Camera { x: 0, y: 0 }, player, art, &[]);
                    fb
                };
                if art.shots.is_empty() && art.beams.is_empty() && art.buildings.shots.is_empty() && art.hits.is_empty() {
                    continue;
                }
                let with = [Some(1), None].map(|p| draw(&art, p));
                let kept = (std::mem::take(&mut art.shots), std::mem::take(&mut art.beams), std::mem::take(&mut art.buildings.shots), std::mem::take(&mut art.hits));
                let without = [Some(1), None].map(|p| draw(&art, p));
                (art.shots, art.beams, art.buildings.shots, art.hits) = kept;
                for (top, (a, b)) in top.iter_mut().zip(with.iter().zip(&without)) {
                    if let Some(i) = (0..VIEW_H as usize * FB_W).find(|&i| a.px[i] != b.px[i]) {
                        *top = (*top).min((i / FB_W) as i32);
                    }
                }
            }
            assert!(!g.can_see(1, g.fighters.keys().find(|k| !victim.contains(k)).map_or(Target::Building(g.buildings.first().map_or(0, |b| b.id)), |&u| Target::Unit(u))), "{from} is out of sight");
            // The first ground player 1 sees is under the cliff, 288 px down; a shot flies over it.
            assert!(top[1] < 210, "{from} fires from up there: {top:?}");
            assert!((225..VIEW_H).contains(&top[0]), "{from}: {top:?}");
        }
    }

    /// A player's own shots show whole: over a cliff they can't see up, and at a hall with only
    /// its near side in sight.
    #[test]
    fn a_players_own_shots_show_whole() {
        use autorts_sim::fights::game_drawn_as;
        // Low ground, with a wall across it.
        let map = vec![format!("{}#{}", ".".repeat(12), ".".repeat(35)); 24].join("\n");
        for from in ["raptor", "beetle1", "salamander", "tower", "stone_gaze"] {
            let unit = !matches!(from, "tower" | "stone_gaze");
            let mut g = game_drawn_as(&map, &[("hydralisk", if unit { from } else { "raptor" })]);
            let (me, foe) = (2, 1);
            let sight = 5 * autorts_sim::terrain::TILE as i64;
            if unit {
                let ids = place(&mut g, me, "hydralisk", 1, (11, 8));
                g.order_hold(&ids);
                let kind = g.world.units.iter().find(|u| u.id == ids[0]).unwrap().kind;
                g.combat_kinds[kind].sight = sight;
            } else {
                let colony = g.factions[1].buildings.iter_mut().find(|b| b.id == "sunken_colony").unwrap();
                colony.sprite = (from == "stone_gaze").then(|| from.into());
                let k = g.building_kind_index(1, "sunken_colony").unwrap();
                let id = g.add_building(k, me, 10, 7, true);
                let kind = g.building(id).unwrap().kind;
                g.building_combat[kind].sight = sight;
            }
            let hall = g.add_building(g.building_kind_index(0, "command_center").unwrap(), foe, 15, 7, true);
            let mut art = MatchArt::new(&g);
            let mut drawn = 0;
            for _ in 0..5 * TICKS_PER_SECOND {
                g.step();
                art.update(&g);
                assert!(g.can_see(me, Target::Building(hall)) && !g.visible(me, 12, 8) && !g.visible(me, 17, 8), "{from}");
                let draw = |art: &MatchArt, player| {
                    let mut fb = Framebuffer::new();
                    crate::view::draw_match(&mut fb, &g, Camera { x: 0, y: 0 }, player, art, &[]);
                    fb
                };
                let [mine, all] = [Some(me), None].map(|p| draw(&art, p));
                let kept = (std::mem::take(&mut art.shots), std::mem::take(&mut art.beams), std::mem::take(&mut art.buildings.shots), std::mem::take(&mut art.hits));
                let without = draw(&art, None);
                (art.shots, art.beams, art.buildings.shots, art.hits) = kept;
                for i in (0..VIEW_H as usize * FB_W).filter(|&i| all.px[i] != without.px[i]) {
                    drawn += 1;
                    assert!(mine.px[i] == all.px[i], "{from} at {}: {} {}", art.clock(), i % FB_W, i / FB_W);
                }
            }
            assert!(drawn > 500, "{from}: {drawn}");
        }
    }

    /// A player's own tower's shot shows from its muzzle to the end of its impact, at the end of
    /// its range with nothing past it in sight.
    #[test]
    fn a_players_tower_shot_shows_to_the_end() {
        for sprite in [None, Some("stone_gaze")] {
            let mut g = flat_game(32, 24);
            g.factions[1].buildings.iter_mut().find(|b| b.id == "sunken_colony").unwrap().sprite = sprite.map(String::from);
            let k = g.building_kind_index(1, "sunken_colony").unwrap();
            g.add_building(k, 2, 4, 7, true);
            let target = place(&mut g, 1, "goliath", 1, (13, 8));
            g.order_hold(&target);
            let mut art = MatchArt::new(&g);
            let mut landed = 0;
            for _ in 0..4 * TICKS_PER_SECOND {
                g.step();
                art.update(&g);
                assert!(g.can_see(2, Target::Unit(target[0])));
                let [own, all] = [Some(2), None].map(|p| {
                    let mut fb = Framebuffer::new();
                    art.buildings.draw_shots(&mut fb, &g, Camera { x: 0, y: 0 }, p);
                    fb
                });
                assert!(own.px == all.px, "{sprite:?} at {}", art.clock());
                landed += art.buildings.shots.values().filter(|s| art.clock() > s.arrives).count();
            }
            assert!(landed > 5);
        }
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
