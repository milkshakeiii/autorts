//! Unit sprites: one indexed atlas, and where each frame is in it.
//!
//! The atlas contains the scout and Dinosaur test units, beetles, dinosaurs (the sauropod
//! among them), amphibians and robots. It is exported by
//! `art-tests/nano-banana-sprites/export_demo.py` into `assets/test-sprites`. See
//! `design/sprite-sheets.md` for what the anchors and strides are and how they were
//! measured, and `design/sprite-format.md` for the colour regions a player colours (`Part`)
//! and the icons.
//!
//! An atlas index is a colour of the creature it's drawn on (`SpritePalette`), so a frame is
//! always drawn through a table from its creature's indices to the screen's
//! (`unit_art::Colours::table`).

use autorts_sim::world::TICKS_PER_SECOND;

use crate::colors::{self, Rgb};
use crate::palette::Index;
use crate::present::{FB_W, Framebuffer, LIT};

/// Palette entries from here up are the sprites' colors; below are the game's own.
pub const FIRST_INDEX: usize = 96;

/// The atlas's indices for every creature's team band, dark to light (`colors::TEAM_SHADES`),
/// and for its team's light (`colors::team_glow`); and where the creature's own colours start.
pub const TEAM_FIRST: usize = FIRST_INDEX;
pub const GLOW_FIRST: usize = TEAM_FIRST + colors::TEAM_SHADES.len();
pub const OWN_FIRST: usize = GLOW_FIRST + colors::GLOW_LEN;

/// What each atlas index is drawn with on the screen.
pub type Table = [Index; 256];

/// Facings, in the order a unit's frames are kept: clockwise from south.
pub const FACINGS: [&str; 8] = ["S", "SE", "E", "NE", "N", "NW", "W", "SW"];

const TEST_TXT: &str = include_str!("../assets/test-sprites/sprites.txt");
const TEST_PNG: &[u8] = include_bytes!("../assets/test-sprites/atlas.png");

/// During the last half-second, dissolve a body with a 4x4 Bayer pattern. Use coordinates
/// within the frame so each pixel stays gone as the camera moves.
pub(crate) fn body_fade(ticks_left: u64) -> Option<impl Fn(usize, usize) -> bool> {
    const TICKS: u64 = TICKS_PER_SECOND as u64 / 2;
    const BAYER: [[u64; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    if ticks_left >= TICKS {
        return None;
    }
    let level = (16 * ticks_left).div_ceil(TICKS);
    Some(move |x: usize, y: usize| BAYER[y % 4][x % 4] < level)
}

/// Where a frame's feet are, from its ground point, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feet {
    /// The lowest row left and right of the body's middle, below the ground point:
    /// negative when lifted.
    pub yl: f32,
    pub yr: f32,
    /// The left and right ends of the feet band (the bottom rows).
    pub x0: f32,
    pub x1: f32,
}

/// One frame: its rectangle in the atlas, the point it stands on, and its feet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    /// The ground point (the feet), from the frame's top left.
    pub ax: f32,
    pub ay: f32,
    pub feet: Feet,
}

/// When and where a ranged attack's projectile leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Launch {
    /// The attack's frame it leaves at.
    pub frame: usize,
    /// Its shadow's start, from the ground point, in pixels.
    pub dx: f32,
    pub dy: f32,
    /// How high above its shadow it starts.
    pub lift: f32,
}

/// Ground line across a sprite. X starts at one edge of its feet band and
/// increases inwards. The second coordinate is the setback from the lowest row.
#[derive(Debug)]
pub(crate) struct ContactLine {
    pub from_right: bool,
    pub points: Vec<(f32, f32)>,
}

/// Source rates for ground actions. Matches time attacks from the simulation's swings.
#[derive(Clone, Copy, Debug)]
pub struct GroundFps {
    pub melee: u32,
    pub ranged: u32,
    pub special: u32,
    pub work: u32,
}

impl Default for GroundFps {
    fn default() -> Self {
        Self { melee: 10, ranged: 10, special: 10, work: 10 }
    }
}

/// One unit's frames, per facing.
#[derive(Debug, Default)]
pub struct UnitSprites {
    pub name: String,
    /// Its colours, by their place in `SpriteSet::palettes`: its own, or those of the
    /// creature it turns into in a clip.
    pub(crate) palette: usize,
    pub(crate) contacts: [Option<ContactLine>; 8],
    /// World pixels a second.
    pub speed: f32,
    /// 1 small to 4 huge.
    pub size: u32,
    /// How far the unit moves per walk frame, in pixels, so its feet stay planted.
    pub stride: [f32; 8],
    /// How far above a cliff's top its jumps arc, in pixels: 0 rises just to the top.
    pub apex: f32,
    /// How many of its jump's air frames show a second: 0 for the usual 10.
    pub air_fps: f32,
    /// Clear the south rim with the whole body and add this many pixels at the base.
    pub ledge_clearance: Option<u8>,
    /// For a long body: facing north or south, how far its far feet (the front ones facing
    /// north, the back ones facing south) are from its ground point.
    pub far_feet: Option<u8>,
    /// Extra room at the bottom of east and west cliffs, also keeping the landing tail clear.
    pub side_clearance: Option<u8>,
    /// Use the visible rim for side jumps, with this much room ahead when approaching from below.
    pub rim_clearance: Option<u8>,
    pub ground_fps: GroundFps,
    pub stand: [Frame; 8],
    pub walk: [Vec<Frame>; 8],
    pub jump: [Vec<Frame>; 8],
    /// Its (ranged) attack, played in place: the Megabeast's crystal shot, so far.
    pub attack: [Vec<Frame>; 8],
    /// Its melee attack, played in place: the Megabeast's tusk gore, so far.
    pub melee: [Vec<Frame>; 8],
    /// Its special, played in place: the Megabeast's crest flare, so far.
    pub special: [Vec<Frame>; 8],
    /// Its work, looped in place while it works: the Megabeast's dig, the scout's gathering.
    pub work: [Vec<Frame>; 8],
    /// Its death, played once, the last frame held.
    pub death: [Vec<Frame>; 8],
    /// A ground-to-ground change, drawn on this sprite and played backwards on the way back.
    pub transform_to: Option<String>,
    pub transform: [Vec<Frame>; 8],
    /// Optional ground emplacement clips. Both forms share one sprite and palette.
    pub dig_in: [Vec<Frame>; 8],
    pub dug_in: [Vec<Frame>; 8],
    pub limber: [Vec<Frame>; 8],
    pub siege_fire: [Vec<Frame>; 8],
    pub siege_launch: [Launch; 8],
    pub siege_shot: Vec<Frame>,
    pub siege_hit: Vec<Frame>,
    pub siege_spark: Vec<Frame>,
    /// Its ranged attack's projectile, anchored at its middle: the Megabeast's crystal,
    /// tumbling, each frame a turn on from the last; or, flying straight (`straight`), the
    /// beetle's horn, each frame a turn clockwise from pointing east. Empty for none.
    pub shot: Vec<Frame>,
    /// Where the projectile lands, anchored at the spot: the crystal shattering, the horn's
    /// splinters.
    pub hit: Vec<Frame>,
    /// When and where the projectile leaves in its ranged attack, per facing, on the ground
    /// and in the air.
    pub launch: [Launch; 8],
    pub air_launch: [Launch; 8],
    /// Every place its ranged attack's projectiles leave from, per facing, on the ground and
    /// in the air, the n-th projectile from the n-th, round and round: `launch` alone, a
    /// burst's two by turns, or one or two places for each listed launch frame.
    pub places: [Vec<Launch>; 8],
    pub air_places: [Vec<Launch>; 8],
    /// A projectile that flies straight, point-first: px a tick, ticks a hit frame, and how
    /// high over the spot it strikes. None for one that's lobbed, tumbling.
    pub straight: Option<(f32, u32, f32)>,
    /// How many attack frames feed a continuous flame, starting at launch. Zero for ordinary shots.
    pub stream_frames: u32,
    /// A flier's speed in the air, world pixels a second; 0 for a unit that doesn't fly.
    pub fly_speed: f32,
    /// A flier's flying form, held by the ground point under it: its wing beats, looped; its
    /// landing (played backwards, its take-off); its attacks and special in the air; its work
    /// there, looped (empty for one that doesn't work in the air); its death there.
    pub fly: [Vec<Frame>; 8],
    pub land: [Vec<Frame>; 8],
    pub air_attack: [Vec<Frame>; 8],
    pub air_melee: [Vec<Frame>; 8],
    pub air_special: [Vec<Frame>; 8],
    pub air_work: [Vec<Frame>; 8],
    pub air_death: [Vec<Frame>; 8],
}

impl UnitSprites {
    /// The selection ellipse spans 80% of the average width and clears the collision circle.
    pub(crate) fn selection_ring(&self, width: f32, radius: i32, air: bool) -> (i32, i32) {
        let mut rx = ((0.4 * width).round() as i32).max(radius + 2);
        // The walker's narrow side views hide how far its ankle wheels extend (28 px either side).
        if !air && self.name == "robot2" {
            rx = rx.max(33);
        }
        (rx, rx / 2 + 1)
    }

    pub fn work_frame(&self, ticks: u64) -> usize {
        (ticks * u64::from(self.ground_fps.work) / u64::from(TICKS_PER_SECOND)) as usize
    }

    pub fn flies(&self) -> bool {
        self.fly_speed > 0.0
    }

    /// Every picture it's drawn in, on the ground and in the air, and its projectile's.
    pub fn frames(&self) -> impl Iterator<Item = &Frame> + '_ {
        let anims = [&self.walk, &self.jump, &self.attack, &self.melee, &self.special, &self.work, &self.death, &self.transform];
        let siege = [&self.dig_in, &self.dug_in, &self.limber, &self.siege_fire];
        let air = [&self.fly, &self.land, &self.air_attack, &self.air_melee, &self.air_special, &self.air_work, &self.air_death];
        let effects = [&self.shot, &self.hit, &self.siege_shot, &self.siege_hit, &self.siege_spark];
        self.stand.iter().chain(anims.into_iter().chain(siege).chain(air).flat_map(|a| a.iter().flatten()))
            .chain(effects.into_iter().flatten())
    }

    /// A flier that never lands has no ground form.
    pub fn walks(&self) -> bool {
        self.stand.iter().any(|f| f.w > 0) || self.walk.iter().any(|w| !w.is_empty())
    }

    /// Its circle's radius in the game, in pixels: two thirds as wide as its standing
    /// pictures on average over the eight facings, or its flying loop's in the air (Henry,
    /// 2026-12-11: "about 2/3rds of the drawn body"). The manifests' `radius`, which the
    /// sim uses, is worked out the same way. (A frame is as wide as what's drawn in it.)
    pub fn radius(&self, air: bool) -> i32 {
        let frames: Vec<&Frame> = if air { self.fly.iter().flatten().collect() } else { self.stand.iter().collect() };
        if frames.is_empty() {
            return 8;
        }
        let mean = frames.iter().map(|f| f.w as f64).sum::<f64>() / frames.len() as f64;
        (mean / 3.0).round() as i32
    }
}

/// What a creature's own colour is of (design/sprite-format.md's mask regions, besides the
/// team band and its light): kept as drawn, main color 1 (the beetles' shells) or main color
/// 2 (their crystals and wings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Fixed,
    Main,
    Second,
}

/// One of a creature's own colours, as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnColour {
    pub part: Part,
    pub rgb: Rgb,
    /// Its brightness against its part's mean, which shades a chosen color (`colors::shade`).
    pub shade: f32,
    /// How much of the part it is: the square root of its pixels.
    pub weight: f32,
}

/// A creature's own colours: the atlas's indices from `OWN_FIRST`, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpritePalette {
    pub name: String,
    pub colours: Vec<OwnColour>,
}

impl SpritePalette {
    /// The shade of a part's lightest colour.
    pub fn top(&self, part: Part) -> f32 {
        self.colours.iter().filter(|c| c.part == part).map(|c| c.shade).fold(1.0, f32::max)
    }
}

/// An optional sprite drawn at a work site. The two ends of its light trail
/// are offsets from the unit's ground point and the tool's contact point.
pub(crate) struct WorkTool {
    pub frame: Frame,
    pub source: (i32, i32),
    pub grip: (i32, i32),
    pub phase: usize,
}

/// A set of unit sprites and the atlas they're drawn from.
pub struct SpriteSet {
    pub units: Vec<UnitSprites>,
    /// Things on the map, by name: the matter patch.
    pub props: Vec<(String, Frame)>,
    /// The creatures' colours, and the matter patches' (`TERRAIN`).
    pub(crate) palettes: Vec<SpritePalette>,
    /// Each unit form's icon, by unit name and whether it's the flying form: a square cut from
    /// its first standing (or flying) picture facing south.
    pub icons: Vec<(String, bool, Frame)>,
    atlas_w: usize,
    atlas: Vec<Index>,
    /// Optional height rasters keyed by the sprite's atlas rectangle.
    pub(crate) casts: std::collections::HashMap<(usize, usize), Frame>,
    /// Indexed by the worker frame, so animation timing and facing stay in sync.
    pub(crate) work_tools: std::collections::HashMap<(usize, usize), WorkTool>,
}

/// The matter patches' colours, among the creatures'.
const TERRAIN: &str = "terrain";

fn facing_index(s: &str) -> Result<usize, String> {
    FACINGS.iter().position(|&f| f == s).ok_or_else(|| format!("unknown facing {s}"))
}

impl SpriteSet {
    /// The sprite test's units.
    pub fn test_units() -> SpriteSet {
        SpriteSet::parse(TEST_TXT, TEST_PNG).expect("the test sprites in assets/test-sprites")
    }

    /// The sprite test's units, read once and shared: for the screens that only show icons.
    pub fn shared() -> &'static SpriteSet {
        static SET: std::sync::OnceLock<SpriteSet> = std::sync::OnceLock::new();
        SET.get_or_init(SpriteSet::test_units)
    }

    /// Reads a sprite list and its atlas, an 8-bit indexed PNG.
    pub fn parse(text: &str, png_bytes: &[u8]) -> Result<SpriteSet, String> {
        let mut decoder = png::Decoder::new(png_bytes);
        decoder.set_transformations(png::Transformations::IDENTITY);
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let info = reader.info();
        if info.color_type != png::ColorType::Indexed || info.bit_depth != png::BitDepth::Eight {
            return Err("the atlas must be an 8-bit indexed PNG".into());
        }
        let mut atlas = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut atlas).map_err(|e| e.to_string())?;
        let atlas_w = frame.width as usize;
        let atlas_h = frame.height as usize;
        atlas.truncate(atlas_w * atlas_h);

        let mut units: Vec<UnitSprites> = Vec::new();
        let mut props = Vec::new();
        let mut palettes: Vec<SpritePalette> = Vec::new();
        let mut icons = Vec::new();
        let mut casts = std::collections::HashMap::new();
        let mut work_tools = std::collections::HashMap::new();
        let find = |units: &mut Vec<UnitSprites>, name: &str| units.iter().position(|u| u.name == name).ok_or_else(|| format!("unit {name} isn't declared"));
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("line {}: {what}", n + 1);
            let p: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| -> Result<f32, String> { p.get(i).and_then(|s| s.parse().ok()).ok_or_else(|| bad("expected a number")) };
            match p[0] {
                "unit" if p.len() == 4 => units.push(UnitSprites { name: p[1].into(), speed: num(2)?, size: num(3)? as u32, ..Default::default() }),
                // The indices every creature shares are the game's to say; the atlas must be
                // packed by the same ones.
                "team" => {
                    let shades = (2..p.len()).map(num).collect::<Result<Vec<f32>, String>>()?;
                    if num(1)? as usize != TEAM_FIRST || shades != colors::TEAM_SHADES {
                        return Err(bad("the atlas is packed for other team shades"));
                    }
                }
                "glow" if p.len() == 2 => {
                    if num(1)? as usize != GLOW_FIRST {
                        return Err(bad("the atlas is packed for another team light"));
                    }
                }
                "palette" if p.len() == 2 => {
                    if palettes.iter().any(|q| q.name == p[1]) {
                        return Err(bad("duplicate palette"));
                    }
                    palettes.push(SpritePalette { name: p[1].into(), colours: Vec::new() });
                }
                "colour" if p.len() == 5 => {
                    let part = match p[1] {
                        "fixed" => Part::Fixed,
                        "main" => Part::Main,
                        "second" => Part::Second,
                        other => return Err(bad(&format!("unknown part {other}"))),
                    };
                    let hex = u32::from_str_radix(p[2], 16).ok().filter(|_| p[2].len() == 6).ok_or_else(|| bad("expected a colour, RRGGBB"))?;
                    let [_, r, g, b] = hex.to_be_bytes();
                    let own = &mut palettes.last_mut().ok_or_else(|| bad("a colour needs a palette before it"))?.colours;
                    if OWN_FIRST + own.len() >= 256 {
                        return Err(bad("too many colours for one palette"));
                    }
                    own.push(OwnColour { part, rgb: [r, g, b], shade: num(3)?, weight: num(4)? });
                }
                "wears" if p.len() == 3 => {
                    let u = find(&mut units, p[1])?;
                    units[u].palette = palettes.iter().position(|q| q.name == p[2]).ok_or_else(|| bad("unknown palette"))?;
                }
                "icon" if p.len() == 7 => {
                    let f = Frame { x: num(3)? as usize, y: num(4)? as usize, w: num(5)? as usize, h: num(6)? as usize, ..Default::default() };
                    if f.x + f.w > atlas_w || f.y + f.h > atlas_h {
                        return Err(bad("the icon is outside the atlas"));
                    }
                    let air = match p[2] {
                        "ground" => false,
                        "air" => true,
                        other => return Err(bad(&format!("unknown form {other}"))),
                    };
                    icons.push((p[1].to_string(), air, f));
                }
                "prop" if p.len() == 8 => {
                    let f = Frame { x: num(2)? as usize, y: num(3)? as usize, w: num(4)? as usize, h: num(5)? as usize, ax: num(6)?, ay: num(7)?, feet: Feet::default() };
                    if f.x + f.w > atlas_w || f.y + f.h > atlas_h {
                        return Err(bad("the frame is outside the atlas"));
                    }
                    props.push((p[1].to_string(), f));
                }
                "launch" if p.len() == 8 => {
                    let u = find(&mut units, p[1])?;
                    let l = Launch { frame: num(4)? as usize, dx: num(5)?, dy: num(6)?, lift: num(7)? };
                    let fi = facing_index(p[3])?;
                    let us = &mut units[u];
                    if p[2] == "siege_fire" {
                        us.siege_launch[fi] = l;
                        continue;
                    }
                    let (first, all) = match p[2] {
                        "attack" => (&mut us.launch[fi], &mut us.places[fi]),
                        "air_attack" => (&mut us.air_launch[fi], &mut us.air_places[fi]),
                        other => return Err(bad(&format!("no projectile leaves in {other}"))),
                    };
                    // The first line is where its first projectile leaves; each is a place.
                    if all.is_empty() {
                        *first = l;
                    }
                    all.push(l);
                }
                "straight" if p.len() == 5 => {
                    let u = find(&mut units, p[1])?;
                    units[u].straight = Some((num(2)?, num(3)? as u32, num(4)?));
                }
                "stream" if p.len() == 3 => {
                    let u = find(&mut units, p[1])?;
                    units[u].stream_frames = num(2)? as u32;
                }
                "flier" if p.len() == 3 => {
                    let u = find(&mut units, p[1])?;
                    units[u].fly_speed = num(2)?;
                }
                "effect" if p.len() == 10 => {
                    let u = find(&mut units, p[1])?;
                    let index = num(3)? as usize;
                    let f = Frame { x: num(4)? as usize, y: num(5)? as usize, w: num(6)? as usize, h: num(7)? as usize, ax: num(8)?, ay: num(9)?, feet: Feet::default() };
                    if f.x + f.w > atlas_w || f.y + f.h > atlas_h {
                        return Err(bad("the frame is outside the atlas"));
                    }
                    let list = match p[2] {
                        "shot" => &mut units[u].shot,
                        "hit" => &mut units[u].hit,
                        "siege_shot" => &mut units[u].siege_shot,
                        "siege_hit" => &mut units[u].siege_hit,
                        "siege_spark" => &mut units[u].siege_spark,
                        other => return Err(bad(&format!("unknown effect {other}"))),
                    };
                    if index != list.len() {
                        return Err(bad("frames must come in order"));
                    }
                    list.push(f);
                }
                "transform" if p.len() == 3 => {
                    let u = find(&mut units, p[1])?;
                    if units[u].transform_to.replace(p[2].into()).is_some() {
                        return Err(bad("duplicate transformation"));
                    }
                }
                "arc" if p.len() == 4 => {
                    let u = find(&mut units, p[1])?;
                    units[u].apex = num(2)?;
                    units[u].air_fps = num(3)?;
                }
                "ground_fps" if p.len() == 6 => {
                    let u = find(&mut units, p[1])?;
                    let rate = |i: usize| p[i].parse::<u32>().ok().filter(|&n| n > 0)
                        .ok_or_else(|| bad("invalid ground frame rate"));
                    units[u].ground_fps = GroundFps {
                        melee: rate(2)?, ranged: rate(3)?, special: rate(4)?, work: rate(5)?,
                    };
                }
                "ledge" | "far_feet" | "side_clearance" | "rim_clearance" if p.len() == 3 => {
                    let u = find(&mut units, p[1])?;
                    let px = p[2].parse().map_err(|_| bad("invalid ledge clearance"))?;
                    let field = match p[0] {
                        "ledge" => &mut units[u].ledge_clearance,
                        "far_feet" => &mut units[u].far_feet,
                        "side_clearance" => &mut units[u].side_clearance,
                        _ => &mut units[u].rim_clearance,
                    };
                    if field.replace(px).is_some() {
                        return Err(bad("duplicate ledge clearance"));
                    }
                }
                "stride" if p.len() == 4 => {
                    let u = find(&mut units, p[1])?;
                    units[u].stride[facing_index(p[2])?] = num(3)?;
                }
                "contact" if p.len() >= 8 && p.len() % 2 == 0 => {
                    let u = find(&mut units, p[1])?;
                    let slot = &mut units[u].contacts[facing_index(p[2])?];
                    let from_right = match p[3] {
                        "left" => false,
                        "right" => true,
                        _ => return Err(bad("unknown feet band edge")),
                    };
                    let mut points = Vec::new();
                    for i in (4..p.len()).step_by(2) {
                        let (x, y) = (num(i)?, num(i + 1)?);
                        let out_of_order = points.last().is_some_and(|&(prev, _)| x <= prev);
                        if !x.is_finite() || !y.is_finite() || y < 0.0 || out_of_order {
                            return Err(bad("expected increasing contact offsets and nonnegative setbacks"));
                        }
                        points.push((x, y));
                    }
                    if slot.replace(ContactLine { from_right, points }).is_some() {
                        return Err(bad("duplicate contact line"));
                    }
                }
                "work_tool" if p.len() == 15 => {
                    let u = find(&mut units, p[1])?;
                    let fi = facing_index(p[2])?;
                    let clip = match p[3] {
                        "work" => &units[u].work[fi],
                        "air_work" => &units[u].air_work[fi],
                        _ => return Err(bad("a tool needs a work animation")),
                    };
                    let coord = |i: usize| p[i].parse::<usize>().map_err(|_| bad("invalid tool rectangle"));
                    let delta = |i: usize| p[i].parse::<i16>().map(i32::from).map_err(|_| bad("invalid tool offset"));
                    let phase = coord(4)?;
                    let owner = clip.get(phase).ok_or_else(|| bad("missing worker frame"))?;
                    let frame = Frame {
                        x: coord(5)?, y: coord(6)?, w: coord(7)?, h: coord(8)?,
                        ax: delta(9)? as f32, ay: delta(10)? as f32, ..Default::default()
                    };
                    if frame.w == 0 || frame.h == 0 || frame.w > atlas_w || frame.h > atlas_h
                        || frame.x > atlas_w - frame.w || frame.y > atlas_h - frame.h {
                        return Err(bad("tool outside the atlas"));
                    }
                    let tool = WorkTool { frame, source: (delta(11)?, delta(12)?), grip: (delta(13)?, delta(14)?), phase };
                    if work_tools.insert((owner.x, owner.y), tool).is_some() {
                        return Err(bad("duplicate work tool"));
                    }
                }
                "frame" if p.len() == 15 || (p.len() == 22 && p[15] == "cast") => {
                    let u = find(&mut units, p[1])?;
                    let fi = facing_index(p[2])?;
                    let index = num(4)? as usize;
                    let f = Frame {
                        x: num(5)? as usize,
                        y: num(6)? as usize,
                        w: num(7)? as usize,
                        h: num(8)? as usize,
                        ax: num(9)?,
                        ay: num(10)?,
                        feet: Feet { yl: num(11)?, yr: num(12)?, x0: num(13)?, x1: num(14)? },
                    };
                    if f.x + f.w > atlas_w || f.y + f.h > atlas_h {
                        return Err(bad("the frame is outside the atlas"));
                    }
                    if p.len() == 22 {
                        let coord = |i: usize| p[i].parse::<usize>().map_err(|_| bad("invalid cast rectangle"));
                        let anchor = |i: usize| p[i].parse::<i16>().map_err(|_| bad("invalid cast anchor"));
                        let cast = Frame {
                            x: coord(16)?, y: coord(17)?, w: coord(18)?, h: coord(19)?,
                            ax: anchor(20)? as f32, ay: anchor(21)? as f32, ..Default::default()
                        };
                        if cast.w == 0 || cast.h == 0 || cast.w > atlas_w || cast.h > atlas_h
                            || cast.x > atlas_w - cast.w || cast.y > atlas_h - cast.h {
                            return Err(bad("the cast is outside the atlas"));
                        }
                        if casts.insert((f.x, f.y), cast).is_some() {
                            return Err(bad("duplicate frame cast"));
                        }
                    }
                    let list = match p[3] {
                        "stand" => {
                            units[u].stand[fi] = f;
                            continue;
                        }
                        "walk" => &mut units[u].walk[fi],
                        "jump" => &mut units[u].jump[fi],
                        "attack" => &mut units[u].attack[fi],
                        "melee" => &mut units[u].melee[fi],
                        "special" => &mut units[u].special[fi],
                        "work" => &mut units[u].work[fi],
                        "death" => &mut units[u].death[fi],
                        "transform" => &mut units[u].transform[fi],
                        "dig_in" => &mut units[u].dig_in[fi],
                        "dug_in" => &mut units[u].dug_in[fi],
                        "limber" => &mut units[u].limber[fi],
                        "siege_fire" => &mut units[u].siege_fire[fi],
                        "fly" => &mut units[u].fly[fi],
                        "land" => &mut units[u].land[fi],
                        "air_attack" => &mut units[u].air_attack[fi],
                        "air_melee" => &mut units[u].air_melee[fi],
                        "air_special" => &mut units[u].air_special[fi],
                        "air_work" => &mut units[u].air_work[fi],
                        "air_death" => &mut units[u].air_death[fi],
                        other => return Err(bad(&format!("unknown animation {other}"))),
                    };
                    if index != list.len() {
                        return Err(bad("frames must come in order"));
                    }
                    list.push(f);
                }
                _ => return Err(bad("unknown line")),
            }
        }
        for u in &units {
            if let Some(target) = &u.transform_to {
                if target == &u.name || !u.walks() || !units.iter().any(|v| v.name == *target && v.walks()) {
                    return Err(format!("{} needs a different ground sprite to transform into", u.name));
                }
            }
            let siege = [&u.dig_in, &u.dug_in, &u.limber, &u.siege_fire];
            if siege.iter().any(|clip| clip.iter().any(|row| !row.is_empty()))
                && siege.iter().any(|clip| clip.iter().any(Vec::is_empty))
            {
                return Err(format!("{} needs all siege clips in every facing", u.name));
            }
            if !u.siege_fire[0].is_empty()
                && (u.siege_shot.is_empty() || u.siege_shot.len() % 6 != 0 || u.siege_hit.is_empty()
                    || u.siege_spark.len() != 3 || u.siege_launch.iter().enumerate().any(|(d, l)| {
                        l.lift <= 0.0 || l.frame < 3 || l.frame >= u.siege_fire[d].len()
                    }))
            {
                return Err(format!("{} has incomplete siege missile art", u.name));
            }
            if u.stream_frames > 0 && (u.straight.is_none() || u.shot.len() != 1 || u.shot[0].w != 8 || u.shot[0].h != 1) {
                return Err(format!("{} needs a straight shot with an eight-colour flame strip", u.name));
            }
            for (fi, facing) in FACINGS.iter().enumerate() {
                if u.transform_to.is_some() != !u.transform[fi].is_empty() {
                    return Err(format!("{} has an incomplete transformation facing {facing}", u.name));
                }
                // A flier that never lands needs only its flying form.
                if !u.walks() {
                    if !u.flies() || u.fly[fi].is_empty() {
                        return Err(format!("{} has no ground form, and no wing beats facing {facing}", u.name));
                    }
                    continue;
                }
                if u.walk[fi].is_empty() || u.stand[fi].w == 0 || u.stride[fi] <= 0.0 {
                    return Err(format!("{} has no stand, walk or stride facing {facing}", u.name));
                }
                if u.flies() && (u.fly[fi].is_empty() || u.land[fi].is_empty()) {
                    return Err(format!("{} flies, but has no wing beats or landing facing {facing}", u.name));
                }
            }
        }
        Ok(SpriteSet { units, props, palettes, icons, atlas_w, atlas, casts, work_tools })
    }

    /// A unit form's icon.
    pub fn icon(&self, unit: &str, air: bool) -> Option<&Frame> {
        self.icons.iter().find(|(n, a, _)| n == unit && *a == air).map(|(.., f)| f)
    }

    /// A prop's frame, by name.
    pub fn prop(&self, name: &str) -> Option<&Frame> {
        self.props.iter().find(|(n, _)| n == name).map(|(_, f)| f)
    }

    /// The unit whose sprite this is, by its place in `units`: a form's, by its name on the
    /// ground or in the air.
    pub fn unit_of(&self, form: &str) -> Option<usize> {
        let name = form.trim_end_matches("_air");
        self.units.iter().position(|u| u.name == name)
    }

    /// The matter patches' colours, by their place in `palettes`.
    pub(crate) fn terrain(&self) -> usize {
        self.palettes.iter().position(|p| p.name == TERRAIN).unwrap_or(0)
    }

    /// The atlas index at a frame's pixel; 0 is transparent.
    pub fn pixel(&self, f: &Frame, x: usize, y: usize) -> Index {
        self.atlas[(f.y + y) * self.atlas_w + f.x + x]
    }

    /// A frame's opaque pixels, each as its x from the ground point and its height above
    /// it, at the pixel's middle.
    pub fn outline(&self, f: &Frame) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        for y in 0..f.h {
            for x in 0..f.w {
                if self.pixel(f, x, y) != 0 {
                    out.push((x as f32 + 0.5 - f.ax, f.ay - y as f32 - 0.5));
                }
            }
        }
        out
    }

    /// Draws a frame through a table with its top-left corner at a screen point, clipped to
    /// the screen's top `clip_h` rows.
    pub fn draw(&self, fb: &mut Framebuffer, f: &Frame, at: (i32, i32), clip_h: i32, table: &Table) {
        self.draw_where(fb, f, at, clip_h, table, |_, _| true);
    }

    /// As `draw`, keeping only the specified pixels within the frame.
    pub(crate) fn draw_where(
        &self, fb: &mut Framebuffer, f: &Frame, (left, top): (i32, i32), clip_h: i32, table: &Table,
        keep: impl Fn(usize, usize) -> bool,
    ) {
        for r in 0..f.h as i32 {
            let sy = top + r;
            if sy < 0 || sy >= clip_h {
                continue;
            }
            let src = &self.atlas[(f.y + r as usize) * self.atlas_w + f.x..][..f.w];
            let row = sy as usize * FB_W;
            for (c, &i) in src.iter().enumerate() {
                let sx = left + c as i32;
                if i != 0 && sx >= 0 && (sx as usize) < FB_W && keep(c, r as usize) {
                    fb.px[row + sx as usize] = table[i as usize];
                    fb.light[row + sx as usize] = LIT;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The team band's indices, and the light's.
    const BAND: std::ops::Range<usize> = TEAM_FIRST..TEAM_FIRST + colors::TEAM_SHADES.len();
    const LIGHTS: std::ops::Range<usize> = GLOW_FIRST..GLOW_FIRST + colors::GLOW_LEN;

    #[test]
    fn body_fade_only_removes_pixels() {
        let duration = TICKS_PER_SECOND as u64 / 2;
        assert!(body_fade(duration).is_none());
        let mut visible = [true; 16];
        for left in (0..duration).rev() {
            let keep = body_fade(left).unwrap();
            for (p, shown) in visible.iter_mut().enumerate() {
                let next = keep(p % 4, p / 4);
                assert!(!next || *shown);
                *shown = next;
            }
            let count = visible.iter().filter(|&&v| v).count();
            assert_eq!(count as u64, (16 * left).div_ceil(duration));
        }
    }

    #[test]
    fn walker_ring_clears_both_ankle_wheels_only_on_the_ground() {
        let set = SpriteSet::shared();
        let walker = set.units.iter().find(|u| u.name == "robot2").unwrap();
        let width = walker.stand.iter().map(|f| f.w as f32).sum::<f32>() / 8.0;
        let radius = walker.radius(false);
        assert_eq!(radius, 19);
        assert_eq!(walker.selection_ring(width, radius, false), (33, 17));
        assert_eq!(walker.selection_ring(width, radius, true), (23, 12));
    }

    #[test]
    fn ground_robots_fire_from_a_lit_muzzle_in_every_direction() {
        let set = SpriteSet::shared();
        for name in ["robot2", "robot2_buggy"] {
            let u = set.units.iter().find(|u| u.name == name).unwrap();
            for d in 0..8 {
                let shot = &u.launch[d];
                let f = &u.attack[d][shot.frame];
                let x = (f.ax + shot.dx).round() as usize;
                let y = (f.ay + shot.dy - shot.lift).round() as usize;
                assert!(x < f.w && y < f.h && LIGHTS.contains(&(set.pixel(f, x, y) as usize)), "{name} {d}");
            }
        }
    }

    #[test]
    fn robot_forms_keep_their_approved_loops_and_glow() {
        let s = SpriteSet::shared();
        let walker = s.units.iter().find(|u| u.name == "robot2").unwrap();
        let buggy = s.units.iter().find(|u| u.name == "robot2_buggy").unwrap();
        assert!(walker.walks() && walker.flies() && buggy.walks() && !buggy.flies());
        let lit = |f: &Frame| (0..f.h).any(|y| (0..f.w).any(|x| LIGHTS.contains(&(s.pixel(f, x, y) as usize))));
        for u in [walker, buggy] {
            assert_eq!((u.shot.len(), u.hit.len()), (32, 6));
            assert!(u.shot.iter().chain(&u.hit).all(|f| {
                (0..f.h).all(|y| (0..f.w).all(|x| {
                    let i = s.pixel(f, x, y);
                    i == 0 || LIGHTS.contains(&(i as usize))
                }))
            }));
        }
        for (d, land) in [12, 12, 11, 11, 12, 11, 11, 12].into_iter().enumerate() {
            assert_eq!(walker.land[d].len(), land);
            assert_eq!(walker.melee[d].len(), 8);
            assert_eq!(walker.work[d].len(), 7);
            assert_eq!(walker.air_melee[d].len(), 7);
            assert_eq!(buggy.melee[d].len(), 7);
            // Half a turn of the 28 px rear tyre, one full turn of the front.
            assert_eq!(buggy.walk[d].len(), 16);
            assert_eq!(buggy.stride[d] * buggy.walk[d].len() as f32, 44.0);
            for anim in [&walker.walk, &walker.fly, &walker.special, &walker.death,
                         &walker.air_special, &walker.air_work, &walker.air_death,
                         &buggy.special, &buggy.work, &buggy.death] {
                assert_eq!(anim[d].len(), 8);
            }
            for attack in [&walker.attack, &walker.air_attack, &buggy.attack] {
                assert_eq!(attack[d].len(), 8);
                assert!(lit(&attack[d][3]));
                assert!(!lit(&attack[d][7]));
            }
            assert!(!lit(&walker.fly[d][0]));
            let last = &walker.air_death[d][7];
            assert!((0..last.h).all(|y| (0..last.w).all(|x| s.pixel(last, x, y) == 0)));
        }
    }

    #[test]
    fn the_tank_unfolds_from_the_two_wheeler_in_every_facing() {
        let s = SpriteSet::shared();
        let bot = s.units.iter().find(|u| u.name == "robot1").unwrap();
        let tank = s.units.iter().find(|u| u.name == "robot3").unwrap();
        assert_eq!(bot.transform_to.as_deref(), Some("robot3"));
        // (They share a palette, so the unfolding is in the colours of both.)
        assert_eq!(bot.palette, tank.palette);
        let pixels = |f: &Frame| {
            (0..f.h).flat_map(|y| (0..f.w).map(move |x| s.pixel(f, x, y) as usize)).collect::<Vec<_>>()
        };
        for d in 0..8 {
            let clip = &bot.transform[d];
            assert_eq!(clip.len(), 12);
            for (unit, endpoint) in [(bot, &clip[0]), (tank, &clip[11])] {
                let stand = &unit.stand[d];
                assert_eq!((stand.w, stand.h, stand.ax, stand.ay), (endpoint.w, endpoint.h, endpoint.ax, endpoint.ay));
                assert_eq!(pixels(stand), pixels(endpoint));
                let timing = crate::jumps::Timing::with_air(&unit.jump[d], unit.air_fps);
                assert_eq!((timing.a0, timing.a1), (2, 5));
                assert!(pixels(stand).iter().any(|i| BAND.contains(i)));
                for frame in &unit.special[d][3..=5] {
                    let charged = pixels(frame);
                    assert!(charged.iter().any(|i| LIGHTS.contains(i)));
                    assert!(!charged.iter().any(|i| BAND.contains(i)));
                }
            }
        }
    }

    #[test]
    fn the_caecilian_fires_from_the_flash_between_its_antennae() {
        let set = SpriteSet::shared();
        let unit = set.units.iter().find(|u| u.name == "caecilian").unwrap();
        let brightest = (LIGHTS.end - 1) as Index;
        for (i, facing) in FACINGS.iter().enumerate() {
            let shot = unit.launch[i];
            assert_eq!(shot.frame, 4);
            let f = &unit.attack[i][shot.frame];
            let x = (f.ax + shot.dx).round() as usize;
            let y = (f.ay + shot.dy - shot.lift).round() as usize;
            assert!(x < f.w && y < f.h, "{facing}");
            assert_eq!(set.pixel(f, x, y), brightest, "{facing}");
        }
    }

    #[test]
    fn kentrosaurus_has_a_cast_for_every_pose_and_two_lit_quill_origins() {
        let set = SpriteSet::shared();
        let u = set.units.iter().find(|u| u.name == "kentrosaurus").unwrap();
        assert_eq!((u.shot.len(), u.hit.len(), u.straight), (16, 4, Some((20., 1, 12.))));
        assert_eq!(u.work_frame(24), 12);
        for d in 0..8 {
            let clips = [&u.walk, &u.jump, &u.melee, &u.attack, &u.special, &u.work, &u.death];
            assert_eq!(clips.map(|clip| clip[d].len()), [8, 15, 16, 10, 16, 14, 10]);
            for f in std::iter::once(&u.stand[d]).chain(clips.into_iter().flat_map(|clip| &clip[d])) {
                assert!(set.casts.contains_key(&(f.x, f.y)));
            }
            assert_eq!(u.places[d].iter().map(|p| p.frame).collect::<Vec<_>>(), [5, 6]);
            for p in &u.places[d] {
                let f = &u.attack[d][p.frame];
                let x = (f.ax + p.dx).round() as usize;
                let y = (f.ay + p.dy - p.lift).round() as usize;
                assert!(x < f.w && y < f.h);
                let i = set.pixel(f, x, y);
                let own = &set.palettes[u.palette].colours;
                assert!((i as usize).checked_sub(OWN_FIRST).is_some_and(|k| own[k].rgb[0] > 200));
            }
        }
    }

    #[test]
    fn straight_shots_start_their_impact_at_the_target_pixel() {
        let set = SpriteSet::shared();
        for u in &set.units {
            let Some((_, _, height)) = u.straight else { continue };
            // Flight ends at the target pixel. Impact art is drawn from the ground
            // point below it. Allow a one-pixel border for sparks with a hollow centre.
            let f = &u.hit[0];
            let x = f.ax.round() as i32;
            let y = (f.ay - height).round() as i32;
            let touches = (0..f.h).any(|j| {
                (j as i32 - y).abs() <= 1 && (0..f.w).any(|i| {
                    (i as i32 - x).abs() <= 1 && set.pixel(f, i, j) != 0
                })
            });
            assert!(touches, "{} misses the strike point ({x}, {y}) in its first hit frame", u.name);
        }
    }

    /// A creature's pictures use its own colours, every one of them, and the team's; and the
    /// matter patches the game's two for matter besides their own.
    #[test]
    fn each_creature_is_drawn_in_its_own_colours() {
        let set = SpriteSet::shared();
        let mut worn = vec![std::collections::BTreeSet::new(); set.palettes.len()];
        let mut look = |palette: usize, f: &Frame| {
            for i in (0..f.h).flat_map(|y| (0..f.w).map(move |x| set.pixel(f, x, y))) {
                worn[palette].insert(i as usize);
            }
        };
        for u in &set.units {
            u.frames().for_each(|f| look(u.palette, f));
        }
        for (name, _, f) in &set.icons {
            look(set.units[set.unit_of(name).unwrap()].palette, f);
        }
        let terrain = set.terrain();
        set.props.iter().for_each(|(_, f)| look(terrain, f));
        for (p, worn) in set.palettes.iter().zip(worn) {
            let own = OWN_FIRST..OWN_FIRST + p.colours.len();
            let matter = [crate::palette::MATTER as usize, crate::palette::MATTER_EDGE as usize];
            for &i in worn.iter().filter(|&&i| i != 0) {
                let patches = p.name == TERRAIN;
                assert!(own.contains(&i) || (!patches && (BAND.contains(&i) || LIGHTS.contains(&i))) || (patches && matter.contains(&i)), "{} {i}", p.name);
            }
            assert!(own.clone().all(|i| worn.contains(&i)), "{} has colours it isn't drawn in", p.name);
            // Each part's go from dark to light, round the mean.
            for part in [Part::Fixed, Part::Main, Part::Second] {
                let shades: Vec<f32> = p.colours.iter().filter(|c| c.part == part).map(|c| c.shade).collect();
                assert!(shades.windows(2).all(|w| w[0] <= w[1]), "{} {part:?}", p.name);
                if part != Part::Fixed && shades.len() > 1 {
                    assert!(shades[0] < 1.0 && *shades.last().unwrap() > 1.0, "{} {part:?}", p.name);
                }
            }
        }
    }

    #[test]
    fn aliens_wear_every_shade_of_the_team_band() {
        let set = SpriteSet::shared();
        for name in ["cube_worker", "oct_skirmisher", "ico_mage", "dod_guard", "tetra_rider"] {
            let u = set.units.iter().find(|u| u.name == name).unwrap();
            check_team_ramp(set, u);
        }
    }

    fn check_team_ramp(set: &SpriteSet, u: &UnitSprites) {
        let mut worn = std::collections::BTreeSet::new();
        for f in u.frames() {
            for y in 0..f.h {
                for x in 0..f.w {
                    let i = set.pixel(f, x, y);
                    if BAND.contains(&(i as usize)) {
                        worn.insert(i);
                    }
                }
            }
        }
        assert_eq!(worn.len(), 8);
    }

    #[test]
    fn alien_holograms_disappear_on_the_last_death_frame() {
        let set = SpriteSet::shared();
        for name in ["cube_worker", "oct_skirmisher", "ico_mage", "dod_guard", "tetra_rider"] {
            let u = set.units.iter().find(|u| u.name == name).unwrap();
            for clip in if u.walks() { &u.death } else { &u.air_death } {
                for (k, f) in clip.iter().enumerate() {
                    let visible = (0..f.h).any(|y| (0..f.w).any(|x| set.pixel(f, x, y) != 0));
                    assert_eq!(visible, k + 1 < clip.len(), "{name} death frame {k}");
                }
            }
        }
    }

    #[test]
    fn rider_has_flying_poses_darts_and_projected_hammers_in_all_facings() {
        let set = SpriteSet::shared();
        let u = set.units.iter().find(|u| u.name == "tetra_rider").unwrap();
        assert!(!u.walks() && u.flies());
        assert_eq!((u.shot.len(), u.hit.len(), u.straight), (16, 6, Some((15., 1, 18.))));
        for d in 0..8 {
            for (clip, len) in [(&u.fly, 32), (&u.air_melee, 8), (&u.air_attack, 8),
                (&u.air_special, 8), (&u.air_work, 8), (&u.air_death, 14)] {
                assert_eq!(clip[d].len(), len);
                for f in &clip[d] {
                    assert!(set.casts.contains_key(&(f.x, f.y)));
                }
            }
            let launch = &u.air_launch[d];
            assert_eq!(launch.frame, 4);
            let f = &u.air_attack[d][launch.frame];
            let x = (f.ax + launch.dx).round() as usize;
            let y = (f.ay + launch.dy - launch.lift).round() as usize;
            assert!(x < f.w && y < f.h && set.pixel(f, x, y) != 0);
            for (k, f) in u.air_work[d].iter().enumerate() {
                let tool = &set.work_tools[&(f.x, f.y)];
                assert_eq!(tool.phase, k);
                if k == 4 || k == 6 {
                    let t = &tool.frame;
                    let (x, y) = (t.ax as usize, t.ay as usize);
                    assert!(x < t.w && y < t.h && set.pixel(t, x, y) != 0);
                }
            }
        }
    }

    #[test]
    fn aliens_launch_from_a_drawn_pixel_in_every_facing() {
        let set = SpriteSet::shared();
        for (name, hits, speed, height) in [
            ("cube_worker", 7, 13., 15.), ("oct_skirmisher", 6, 15., 17.), ("ico_mage", 7, 14., 18.),
            ("dod_guard", 8, 13., 18.),
        ] {
            let u = set.units.iter().find(|u| u.name == name).unwrap();
            assert_eq!((u.shot.len(), u.hit.len(), u.straight), (16, hits, Some((speed, 1, height))));
            check_alien_launch(set, u);
        }
    }

    fn check_alien_launch(set: &SpriteSet, u: &UnitSprites) {
        for d in 0..8 {
            assert_eq!(u.walk[d].len(), if u.name == "ico_mage" { 48 } else { 8 });
            for clip in [&u.jump, &u.melee, &u.attack, &u.special, &u.work, &u.death] {
                assert_eq!(clip[d].len(), 8);
            }
            let timing = crate::jumps::Timing::with_air(&u.jump[d], u.air_fps);
            assert_eq!((timing.a0, timing.a1), (2, 5));
            let launch = &u.launch[d];
            assert_eq!(launch.frame, 4);
            let f = &u.attack[d][launch.frame];
            let x = (f.ax + launch.dx).round() as usize;
            let y = (f.ay + launch.dy - launch.lift).round() as usize;
            assert!(x < f.w && y < f.h && set.pixel(f, x, y) != 0, "facing {d}");
        }
    }

    #[test]
    fn giraffe_beetle_has_consistent_jump_timing_and_fires_from_the_crossbow_rail() {
        let set = SpriteSet::shared();
        let u = set.units.iter().find(|u| u.name == "giraffe_beetle").unwrap();
        assert_eq!((u.shot.len(), u.hit.len(), u.straight), (16, 4, Some((36., 1, 12.))));
        for d in 0..8 {
            let clips = [&u.walk, &u.jump, &u.melee, &u.attack, &u.special, &u.work, &u.death];
            assert_eq!(clips.map(|clip| clip[d].len()), [8, 15, 12, 12, 16, 16, 12]);
            let timing = crate::jumps::Timing::with_air(&u.jump[d], u.air_fps);
            assert_eq!((timing.a0, timing.a1), (4, 8));
            let p = &u.launch[d];
            assert_eq!(p.frame, 5);
            let f = &u.attack[d][p.frame];
            let x = (f.ax + p.dx).round() as usize;
            let y = (f.ay + p.dy - p.lift).round() as usize;
            assert!(x < f.w && y < f.h && set.pixel(f, x, y) != 0);
        }
    }

    #[test]
    fn test_units_load_with_every_facing() {
        let s = SpriteSet::test_units();
        let names: Vec<&str> = s.units.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, [
            "scout", "dinosaur", "megabeast", "beetle2", "beetle1", "raptor", "ostrich", "pterosaur", "triceratops",
            "sauropod", "toad", "axolotl", "bullfrog", "treefrog", "salamander",
            "robot2", "robot2_buggy", "robot1", "robot3", "caecilian", "kentrosaurus", "giraffe_beetle",
            "cube_worker", "oct_skirmisher", "ico_mage", "dod_guard", "tetra_rider",
        ]);
        for u in s.units.iter().filter(|u| u.walks()) {
            for (fi, facing) in FACINGS.iter().enumerate() {
                // Each walk is a loop of several frames, and every frame has pixels.
                assert!(u.walk[fi].len() >= 4, "{} {facing}", u.name);
                for f in u.walk[fi].iter().chain(u.jump[fi].iter()).chain([&u.stand[fi]]) {
                    let opaque = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).filter(|&(x, y)| s.pixel(f, x, y) != 0).count();
                    assert!(opaque > 0, "{} {facing} has an empty frame", u.name);
                    for (x, y) in (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))) {
                        let i = s.pixel(f, x, y);
                        assert!(i == 0 || i as usize >= FIRST_INDEX, "a sprite pixel uses one of the game's own colors");
                    }
                }
            }
        }
        // The matter patch is there.
        assert!(s.prop("patch").is_some_and(|f| f.w > 0 && f.w <= 32 && f.h <= 32));
        // Check the beetle, amphibian and robot icons and the colour regions they use.
        for (unit, air) in [
            ("megabeast", false), ("beetle2", false), ("beetle2", true), ("beetle1", false), ("beetle1", true),
            ("toad", false), ("axolotl", false), ("bullfrog", false), ("treefrog", true), ("salamander", false),
            ("caecilian", false), ("kentrosaurus", false), ("giraffe_beetle", false),
            ("cube_worker", false), ("oct_skirmisher", false), ("ico_mage", false), ("dod_guard", false), ("tetra_rider", true),
            ("robot2", false), ("robot2", true), ("robot2_buggy", false), ("robot1", false), ("robot3", false),
        ] {
            let f = s.icon(unit, air).unwrap_or_else(|| panic!("{unit} {air}"));
            assert_eq!((f.w, f.h), (48, 48));
            let own = &s.palettes[s.units[s.unit_of(unit).unwrap()].palette].colours;
            let has = |of: &dyn Fn(usize) -> bool| (0..f.h).any(|y| (0..f.w).any(|x| of(s.pixel(f, x, y) as usize)));
            assert!(has(&|i| BAND.contains(&i)), "{unit} {air} team band");
            for part in [Part::Main, Part::Second] {
                let shown = has(&|i| i.checked_sub(OWN_FIRST).is_some_and(|k| own[k].part == part));
                assert!(shown || (part == Part::Second && !air && matches!(unit, "beetle1" | "beetle2")), "{unit} {air} {part:?}");
            }
        }
        assert!(s.icon("megabeast", true).is_none() && s.icon("scout", false).is_none());
        // Every unit dies, on the ground or, for a flier that never lands, in the air.
        assert!(s.units.iter().all(|u| (if u.walks() { &u.death } else { &u.air_death }).iter().all(|d| !d.is_empty())));
        // The scout, the Dinosaur and the Megabeast jump; the beetles fly over cliffs instead.
        assert!(s.units[..3].iter().all(|u| u.jump.iter().all(|j| !j.is_empty())));
        assert!(s.units[3..5].iter().all(|u| u.jump.iter().all(|j| j.is_empty())));
        // Both beetles beat their wings, land, attack, glow and die in the air. The
        // 2x2's horn flies straight, in 16 turns; the 1x1's stone flies straight too, one
        // frame for every heading.
        assert!(s.units[..3].iter().all(|u| !u.flies()));
        for b in &s.units[3..5] {
            assert!(b.flies(), "{}", b.name);
            for anims in [&b.fly, &b.land, &b.air_attack, &b.air_melee, &b.air_special, &b.air_death] {
                assert!(anims.iter().all(|a| a.len() >= 4), "{}", b.name);
            }
            assert!(b.straight.is_some() && !b.hit.is_empty(), "{}", b.name);
            // Its projectile leaves from above the ground: higher in the air.
            for fi in 0..8 {
                assert!(b.launch[fi].lift > 0.0 && b.air_launch[fi].lift > b.launch[fi].lift, "{} {fi}", b.name);
            }
        }
        assert_eq!(s.units[3].shot.len(), 16);
        assert_eq!(s.units[4].shot.len(), 1);
        assert!(s.units[2].straight.is_none() && !s.units[2].shot.is_empty());
        for (name, size) in [("toad", 1), ("axolotl", 1), ("bullfrog", 2), ("salamander", 2), ("caecilian", 2)] {
            let u = s.units.iter().find(|u| u.name == name).unwrap();
            assert_eq!(u.size, size, "{name}");
            assert!(u.walks() && !u.flies() && !u.shot.is_empty() && !u.hit.is_empty());
            for anims in [&u.walk, &u.jump, &u.attack, &u.melee, &u.special, &u.work, &u.death] {
                assert!(anims.iter().all(|a| a.len() == 8), "{}", u.name);
            }
        }
        // The ground dinosaurs walk and jump. The pterosaur only flies.
        let (raptor, ostrich, ptero, trike, sauropod) = (&s.units[5], &s.units[6], &s.units[7], &s.units[8], &s.units[9]);
        for d in [raptor, ostrich, trike, sauropod] {
            assert!(d.walks() && !d.flies() && d.jump.iter().all(|j| !j.is_empty()), "{}", d.name);
            let lengths = if d.name == "sauropod" { [8, 10, 10, 18, 13] } else { [8; 5] };
            for (anims, n) in [&d.attack, &d.melee, &d.special, &d.work, &d.death].into_iter().zip(lengths) {
                assert!(anims.iter().all(|a| a.len() == n), "{}", d.name);
            }
            assert!(s.icon(&d.name, false).is_some_and(|f| (f.w, f.h) == (48, 48)) && s.icon(&d.name, true).is_none());
        }
        let frog = s.units.iter().find(|u| u.name == "treefrog").unwrap();
        for u in [ptero, frog] {
            assert!(!u.walks() && u.flies() && u.land.iter().all(|l| l.is_empty()));
            for anims in [&u.fly, &u.air_attack, &u.air_melee, &u.air_special, &u.air_work, &u.air_death] {
                assert!(anims.iter().all(|a| a.len() == 8), "{}", u.name);
            }
            assert!(s.icon(&u.name, true).is_some_and(|f| (f.w, f.h) == (48, 48)) && s.icon(&u.name, false).is_none());
        }
        assert_eq!(frog.size, 1);
        assert_eq!((frog.shot.len(), frog.hit.len()), (16, 6));
        // The game holds the last death frame. All the sparks must have disappeared by then.
        for death in &frog.air_death {
            let last = death.last().unwrap();
            assert!((0..last.h).all(|y| (0..last.w).all(|x| s.pixel(last, x, y) == 0)));
        }
        // The raptor's beam is three cross-sections and a two-frame spark; it flies no picture.
        assert_eq!((raptor.shot.len(), raptor.hit.len(), raptor.straight), (3, 2, None));
        // The ostrich's pellets leave its two wing tips by turns; the pterosaur's bolts its two
        // eyes at once, at each of two frames, a turn of 16 each.
        assert_eq!((ostrich.shot.len(), ostrich.straight), (1, Some((32.0, 1, 12.0))));
        assert_eq!(ptero.shot.len(), 16);
        assert_eq!((trike.shot.len(), trike.straight), (16, Some((32.0, 1, 12.0))));
        assert_eq!(trike.launch[2].dx, -trike.launch[6].dx);
        for fi in 0..8 {
            assert_eq!((sauropod.walk[fi].len(), sauropod.jump[fi].len()), (16, 8));
            assert_eq!(sauropod.places[fi].iter().map(|l| l.frame).collect::<Vec<_>>(), [2, 4]);
            assert_eq!(trike.places[fi].len(), 1);
            assert_eq!(trike.places[fi][0].frame, 2);
            assert_eq!(raptor.places[fi].len(), 1);
            assert_eq!(ostrich.places[fi].len(), 2);
            assert!(ostrich.places[fi].iter().all(|l| l.frame == 1 && l.lift > 15.0));
            let frames: Vec<usize> = ptero.air_places[fi].iter().map(|l| l.frame).collect();
            assert_eq!(frames, [3, 3, 5, 5]);
            assert!(ptero.air_places[fi].iter().all(|l| l.lift > 70.0));
            assert_eq!(ptero.air_launch[fi], ptero.air_places[fi][0]);
        }
        // The west side's places mirror the east's.
        assert_eq!(ostrich.places[2][1].dx, -ostrich.places[6][1].dx);
        for fi in 1..=3 {
            for (east, west) in sauropod.places[fi].iter().zip(&sauropod.places[8 - fi]) {
                assert_eq!((east.dx, east.lift), (-west.dx, west.lift));
            }
        }
    }

    /// The west side is the east side mirrored: same sizes, and the ground point
    /// mirrored across the frame.
    #[test]
    fn west_mirrors_east() {
        let s = SpriteSet::test_units();
        for u in &s.units {
            for (e, w) in [(1, 7), (2, 6), (3, 5)] {
                for (fe, fw) in u.walk[e].iter().zip(&u.walk[w]) {
                    assert_eq!((fe.w, fe.h), (fw.w, fw.h));
                    assert!((fe.ax - (fw.w as f32 - 1.0 - fw.ax)).abs() < 0.11, "{} {}", u.name, FACINGS[w]);
                    for y in 0..fe.h {
                        for x in 0..fe.w {
                            assert_eq!(s.pixel(fe, x, y), s.pixel(fw, fe.w - 1 - x, y));
                        }
                    }
                }
                assert_eq!(u.stride[e], u.stride[w]);
            }
        }
    }
    /// The game's own colors are below the sprites', so a screen can show both: the blueprint
    /// screen's skins, the last of them, too.
    #[test]
    fn the_games_own_colors_are_below_the_sprites() {
        let last = crate::palette::ED_SKIN as usize + 2 * colors::SKINS.len() - 1;
        assert!(last < FIRST_INDEX);
    }

    /// The atlas has to be packed by the game's team shades and light, and a palette has room
    /// for only so many colours.
    #[test]
    fn a_list_packed_for_other_shared_colours_is_refused() {
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 1, 1);
            enc.set_color(png::ColorType::Indexed);
            enc.set_palette(vec![0; 256 * 3]);
            enc.write_header().unwrap().write_image_data(&[0]).unwrap();
        }
        let mut text = "team 96 0.488 0.688 0.841 0.975 1.066 1.205 1.320 1.417
            glow 104
            unit frog 20 1
            palette frog
            colour main 50a040 1.0 3
            wears frog frog\n".to_string();
        for facing in FACINGS {
            text += &format!("stride frog {facing} 1\nframe frog {facing} stand 0 0 0 1 1 0 0 0 0 0 0\nframe frog {facing} walk 0 0 0 1 1 0 0 0 0 0 0\n");
        }
        let set = SpriteSet::parse(&text, &png).unwrap();
        assert_eq!(set.palettes[0].colours, [OwnColour { part: Part::Main, rgb: [80, 160, 64], shade: 1.0, weight: 3.0 }]);
        let full = format!("palette frog\n{}", "colour main 50a040 1.0 3\n".repeat(256 - OWN_FIRST));
        for (from, to) in [
            ("team 96", "team 97"), ("0.688", "0.689"), (" 1.417", ""), ("glow 104", "glow 105"),
            ("colour main 50a040", "colour main 50a04"), ("colour main", "colour team"), ("wears frog frog", "wears frog toad"),
            ("glow 104", "colour main 50a040 1.0 3"), ("wears", "palette frog\nwears"), ("palette frog\n", full.as_str()),
        ] {
            assert!(text.contains(from), "{from}");
            assert!(SpriteSet::parse(&text.replace(from, to), &png).is_err(), "{from} to {to}");
        }
    }
}
