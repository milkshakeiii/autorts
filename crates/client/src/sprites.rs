//! Unit sprites: one indexed atlas, and where each frame is in it.
//!
//! For now the only set is the sprite test's three units (scout, Dinosaur,
//! Megabeast), exported by `art-tests/nano-banana-sprites/export_demo.py` into
//! `assets/test-sprites`. See `design/sprite-sheets.md` for what the anchors and
//! strides are and how they were measured.

use crate::palette::{Index, Palette};
use crate::present::{FB_W, Framebuffer};

/// Palette entries from here up are the sprites' colors; below are the game's own.
pub const FIRST_INDEX: usize = 56;

/// Facings, in the order a unit's frames are kept: clockwise from south.
pub const FACINGS: [&str; 8] = ["S", "SE", "E", "NE", "N", "NW", "W", "SW"];

const TEST_TXT: &str = include_str!("../assets/test-sprites/sprites.txt");
const TEST_PNG: &[u8] = include_bytes!("../assets/test-sprites/atlas.png");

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

/// One unit's frames, per facing.
#[derive(Debug, Default)]
pub struct UnitSprites {
    pub name: String,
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
    /// A projectile that flies straight, point-first: px a tick, ticks a hit frame, and how
    /// high over the spot it strikes. None for one that's lobbed, tumbling.
    pub straight: Option<(f32, u32, f32)>,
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
    pub fn flies(&self) -> bool {
        self.fly_speed > 0.0
    }
}

/// The team band's palette entries: the first, how many, and the first of their red twins,
/// which a unit on the second side is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeamBand {
    pub blue: Index,
    pub n: usize,
    pub red: Index,
}

/// A set of unit sprites and the atlas they're drawn from.
pub struct SpriteSet {
    pub units: Vec<UnitSprites>,
    /// Things on the map, by name: the matter patch.
    pub props: Vec<(String, Frame)>,
    pub team: Option<TeamBand>,
    atlas_w: usize,
    atlas: Vec<Index>,
    /// The atlas's palette: 256 colors, of which entries from `FIRST_INDEX` are used.
    colors: Vec<[u8; 3]>,
}

fn facing_index(s: &str) -> Result<usize, String> {
    FACINGS.iter().position(|&f| f == s).ok_or_else(|| format!("unknown facing {s}"))
}

impl SpriteSet {
    /// The sprite test's units.
    pub fn test_units() -> SpriteSet {
        SpriteSet::parse(TEST_TXT, TEST_PNG).expect("the test sprites in assets/test-sprites")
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
        let plte = info.palette.as_ref().ok_or("the atlas has no palette")?;
        let mut colors = vec![[0u8; 3]; 256];
        for (i, c) in plte.chunks_exact(3).take(256).enumerate() {
            colors[i] = [c[0], c[1], c[2]];
        }
        let mut atlas = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut atlas).map_err(|e| e.to_string())?;
        let atlas_w = frame.width as usize;
        let atlas_h = frame.height as usize;
        atlas.truncate(atlas_w * atlas_h);

        let mut units: Vec<UnitSprites> = Vec::new();
        let mut props = Vec::new();
        let mut team = None;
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
                "team" if p.len() == 4 => {
                    let (blue, n, red) = (num(1)? as usize, num(2)? as usize, num(3)? as usize);
                    if blue < FIRST_INDEX || blue + n > 256 || red < FIRST_INDEX || red + n > 256 {
                        return Err(bad("the team band is outside the sprites' colors"));
                    }
                    team = Some(TeamBand { blue: blue as Index, n, red: red as Index });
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
                    match p[2] {
                        "attack" => units[u].launch[facing_index(p[3])?] = l,
                        "air_attack" => units[u].air_launch[facing_index(p[3])?] = l,
                        other => return Err(bad(&format!("no projectile leaves in {other}"))),
                    }
                }
                "straight" if p.len() == 5 => {
                    let u = find(&mut units, p[1])?;
                    units[u].straight = Some((num(2)?, num(3)? as u32, num(4)?));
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
                        other => return Err(bad(&format!("unknown effect {other}"))),
                    };
                    if index != list.len() {
                        return Err(bad("frames must come in order"));
                    }
                    list.push(f);
                }
                "arc" if p.len() == 4 => {
                    let u = find(&mut units, p[1])?;
                    units[u].apex = num(2)?;
                    units[u].air_fps = num(3)?;
                }
                "stride" if p.len() == 4 => {
                    let u = find(&mut units, p[1])?;
                    units[u].stride[facing_index(p[2])?] = num(3)?;
                }
                "frame" if p.len() == 15 => {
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
            for (fi, facing) in FACINGS.iter().enumerate() {
                if u.walk[fi].is_empty() || u.stand[fi].w == 0 || u.stride[fi] <= 0.0 {
                    return Err(format!("{} has no stand, walk or stride facing {facing}", u.name));
                }
                if u.flies() && (u.fly[fi].is_empty() || u.land[fi].is_empty()) {
                    return Err(format!("{} flies, but has no wing beats or landing facing {facing}", u.name));
                }
            }
        }
        Ok(SpriteSet { units, props, team, atlas_w, atlas, colors })
    }

    /// A prop's frame, by name.
    pub fn prop(&self, name: &str) -> Option<&Frame> {
        self.props.iter().find(|(n, _)| n == name).map(|(_, f)| f)
    }

    /// Puts the sprites' colors into the palette, from `FIRST_INDEX` up.
    pub fn set_palette(&self, pal: &mut Palette) {
        for i in FIRST_INDEX..256 {
            pal.set(i as Index, self.colors[i]);
        }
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

    /// Draws a frame with its top-left corner at a screen point, clipped to the
    /// screen's top `clip_h` rows.
    pub fn draw(&self, fb: &mut Framebuffer, f: &Frame, left: i32, top: i32, clip_h: i32) {
        self.draw_side(fb, f, left, top, clip_h, false);
    }

    /// Draws a frame as `draw` does, its team band in red for the second side.
    pub fn draw_side(&self, fb: &mut Framebuffer, f: &Frame, left: i32, top: i32, clip_h: i32, red: bool) {
        let band = self.team.filter(|_| red);
        for r in 0..f.h as i32 {
            let sy = top + r;
            if sy < 0 || sy >= clip_h {
                continue;
            }
            let src = &self.atlas[(f.y + r as usize) * self.atlas_w + f.x..][..f.w];
            let row = sy as usize * FB_W;
            for (c, &i) in src.iter().enumerate() {
                let sx = left + c as i32;
                if i != 0 && sx >= 0 && (sx as usize) < FB_W {
                    fb.px[row + sx as usize] = match band {
                        Some(b) if (b.blue..b.blue + b.n as Index).contains(&i) => b.red + (i - b.blue),
                        _ => i,
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_units_load_with_every_facing() {
        let s = SpriteSet::test_units();
        let names: Vec<&str> = s.units.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["scout", "dinosaur", "megabeast", "beetle2", "beetle1"]);
        for u in &s.units {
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
        // The team band and its red twin are sprite colors of their own, and the matter
        // patch is there.
        let band = s.team.expect("a team band");
        assert!(band.n > 0 && band.blue as usize >= FIRST_INDEX && band.red >= band.blue + band.n as Index);
        assert!(s.prop("patch").is_some_and(|f| f.w > 0 && f.w <= 32 && f.h <= 32));
        // Every unit dies.
        assert!(s.units.iter().all(|u| u.death.iter().all(|d| !d.is_empty())));
        // The scout, the Dinosaur and the Megabeast jump; the beetles fly over cliffs instead.
        assert!(s.units[..3].iter().all(|u| u.jump.iter().all(|j| !j.is_empty())));
        assert!(s.units[3..].iter().all(|u| u.jump.iter().all(|j| j.is_empty())));
        // Only the beetles fly: they beat their wings, land, attack, glow and die in the air. The
        // 2x2's horn flies straight, in 16 turns; the 1x1's stone flies straight too, one
        // frame for every heading.
        assert!(s.units[..3].iter().all(|u| !u.flies()));
        for b in &s.units[3..] {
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
}
