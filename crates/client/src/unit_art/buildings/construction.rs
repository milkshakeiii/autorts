//! Native-size foundations. The last 2.5 seconds of actual build progress
//! project the chosen sprite, then replace the scan lines with its materials.
use super::*;
use autorts_sim::game::BuildingKind;

const FRAMES_TO_BUILD: i32 = 30;
const STRIDE: usize = 336;
const PAD: i32 = 4;

#[derive(Clone, Copy)]
enum Pixel {
    Clear,
    Shade,
    /// By its place in the kit's inks.
    Ink(u16),
}

pub(super) struct Kit {
    pixels: Vec<Pixel>,
    inks: Vec<(Rgb, u8)>,
    projectors: bool,
}

/// A kit in a match's colours, for each side.
pub(super) type Painted = (&'static Kit, [Vec<Index>; 2]);

// A match only loads the kits it uses. The preview in the team designer
// and fully built starting bases don't need any of them.
macro_rules! kits {
    ($($set:ident),*) => {$(
        pub(super) fn $set() -> &'static Kit {
            static SITE: OnceLock<Kit> = OnceLock::new();
            SITE.get_or_init(|| Kit::load(
                file!($set, "site", ""),
                file!($set, "site", ".mask"),
                file!($set, "site", ".shadow"),
                stringify!($set) == "aliens",
            ))
        }
    )*};
}
kits!(beetles, amphibians, dinosaurs, robots, aliens);

fn band(side: usize) -> [Index; 8] {
    std::array::from_fn(|i| (colours::band(side).start + i) as Index)
}

impl Kit {
    fn load(body: &[u8], mask: &[u8], shadow: &[u8], projectors: bool) -> Self {
        use png::ColorType::{Grayscale, Rgba};
        let read = |bytes, format| {
            let (w, h, pixels) = decode(bytes, format);
            assert_eq!((w, h), (STRIDE, STRIDE));
            pixels
        };
        let body = read(body, Rgba);
        let mask = read(mask, Grayscale);
        let shadow = read(shadow, Grayscale);
        let mut inks = Vec::new();
        let mut keys = BTreeMap::new();
        let pixels = body
            .chunks_exact(4)
            .enumerate()
            .map(|(i, p)| {
                if p[3] == 0 {
                    return if shadow[i] == 0 { Pixel::Clear } else { Pixel::Shade };
                }
                let ink = ([p[0], p[1], p[2]], mask[i]);
                Pixel::Ink(*keys.entry(ink).or_insert_with(|| {
                    inks.push(ink);
                    u16::try_from(inks.len() - 1).unwrap()
                }))
            })
            .collect();
        Self { pixels, inks, projectors }
    }

    pub(super) fn painted(&'static self, c: &Colours) -> Painted {
        let inks: Vec<[Index; 2]> = self.inks.iter()
            .map(|&(rgb, part)| if part == 0 { [c.nearest(rgb); 2] } else { team_inks(rgb) }).collect();
        (self, std::array::from_fn(|side| inks.iter().map(|i| i[side]).collect()))
    }
}

// Each axis has strips of 1, 2, 3 and 4 tiles, each followed by the shadow
// margin. For longer sides repeat two interior bands in the 4-tile strip,
// keeping both end caps and exactly one central emblem.
fn source(u: i32, len: i32) -> usize {
    let n = (len / TILE_PX).min(4);
    let start = (n - 1) * (n * TILE_PX / 2 + PAD);
    let extra = (len - 4 * TILE_PX).max(0) / 2;
    let p = if u < 28 {
        u
    } else if u < 28 + extra {
        28 + (u - 28) % 16
    } else if u < 100 + extra {
        u - extra
    } else if u < 100 + 2 * extra {
        84 + (u - 100 - extra) % 16
    } else {
        u - 2 * extra
    };
    (start + p) as usize
}

fn phase(total: u32, left: u32) -> i32 {
    let duration = total.min(5 * TICKS_PER_SECOND / 2).max(1);
    if left > duration {
        return -1;
    }
    ((duration - left) * FRAMES_TO_BUILD as u32 / duration) as i32
}

fn dither(x: i32, y: i32) -> i32 {
    const ORDER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    ORDER[(y & 3) as usize][(x & 3) as usize]
}

fn dot(fb: &mut Framebuffer, x: i32, y: i32, c: Index) {
    if (0..VIEW_W).contains(&x) && (0..VIEW_H).contains(&y) {
        fb.px[y as usize * FB_W + x as usize] = c;
    }
}

/// Return the reveal frame only when the final building should be drawn.
/// Tying both animations to work done keeps interrupted construction still.
pub(super) fn draw_site(
    fb: &mut Framebuffer,
    b: &Building,
    def: &BuildingKind,
    cam: Camera,
    (kit, inks): &Painted,
    projects: bool,
) -> Option<i32> {
    // An unassigned one-tile building has a label but no art to project.
    let t = if projects {
        phase(def.build_ticks, b.build_ticks_left)
    } else {
        -1
    };
    let (x, y) = (b.x * TILE_PX - cam.x, b.y * TILE_PX - cam.y);
    let (w, h) = (def.w * TILE_PX, def.h * TILE_PX);
    let cols = (-x).max(0)..(w + PAD).min(VIEW_W - x);
    let rows = (-y).max(0)..(h + PAD).min(VIEW_H - y);
    if t < 24 && !cols.is_empty() && !rows.is_empty() {
        let owner = side(b.owner);
        for j in rows {
            let dst = (y + j) as usize * FB_W;
            let src = source(j, h) * STRIDE;
            for i in cols.clone() {
                if dither(i, j) * 7 >= 16 * (24 - t) {
                    continue;
                }
                let px = &mut fb.px[dst + (x + i) as usize];
                match kit.pixels[src + source(i, w)] {
                    Pixel::Clear => {}
                    Pixel::Shade => shadows::shade(std::slice::from_mut(px)),
                    Pixel::Ink(i) => *px = inks[owner][i as usize],
                }
            }
        }
        if kit.projectors && w >= 64 && h >= 64 {
            let colours = band(owner);
            let clock = (def.build_ticks.saturating_sub(b.build_ticks_left) / 2 % 24) as i32;
            let pulse = [5, 5, 5, 5, 4, 4, 4, 3, 3, 2, 2, 2, 2, 2, 2, 2, 3, 3, 4, 4, 4, 5, 5, 5][clock as usize];
            let mut light = |i, j, c| {
                if dither(i, j) * 7 < 16 * (24 - t) {
                    dot(fb, x + i, y + j, colours[c]);
                }
            };
            for i in [7, w - 8] {
                for j in [18, h - 7] {
                    for dx in -2..=2 {
                        light(i + dx, j, pulse);
                    }
                }
            }
            for (i, dx) in [-4, 6, -1, 3, -6].into_iter().enumerate() {
                let age = (clock + 9 * i as i32) % 24;
                let (u, v) = (w / 2 + dx, h / 2 - 1 - age * 59 / 100);
                light(u, v, if age < 14 { 7 } else { 5 });
                if age < 14 {
                    light(u, v + 1, 7);
                }
            }
        }
    }
    (t >= 0).then_some(t)
}

pub(super) fn shadow(fb: &mut Framebuffer, frame: &Frame, at: Point, phase: i32) {
    for p in frame {
        let (x, y) = (p.x as i32, p.y as i32);
        if dither(x, y) >= phase - 12 {
            continue;
        }
        let (x, y) = (at.0 + x, at.1 + y);
        if (0..VIEW_W).contains(&x) && (0..VIEW_H).contains(&y) {
            shadows::shade(std::slice::from_mut(&mut fb.px[y as usize * FB_W + x as usize]));
        }
    }
}

// Cache the outline and internal contours of just the selected idle pose.
// No extra frames are stored for the 48-frame active loops.
pub(super) struct Projection {
    dots: Vec<Scan>,
    bottom: i32,
    height: i32,
}

struct Scan {
    offset: i32,
    colour: u8,
    edge: bool,
}

fn noise(x: i32, y: i32) -> i32 {
    let n = (x + 1031) * 15737 ^ (y + 731) * 57137 ^ (x * y).wrapping_mul(35111);
    ((n as u32 >> 5) % 31) as i32
}

impl Projection {
    pub(super) fn new(frame: &Frame, k: &Kind) -> Self {
        let bounds = |f: fn(&Dot) -> i32| {
            let it = frame.iter().map(f);
            (it.clone().min().unwrap(), it.max().unwrap())
        };
        let (left, right) = bounds(|p| p.x as i32);
        let (top, bottom) = bounds(|p| p.y as i32);
        let stride = (right - left + 3) as usize;
        let pos = |p: &Dot| (p.y as i32 - top + 1) as usize * stride + (p.x as i32 - left + 1) as usize;
        let mut grid = vec![None; stride * (bottom - top + 3) as usize];
        for p in frame {
            grid[pos(p)] = Some(lum(k.sheet.inks[p.ink as usize].0) as u8);
        }
        let dots = frame
            .iter()
            .map(|p| {
                let i = pos(p);
                let l = grid[i].unwrap();
                let edge = [i - 1, i + 1, i - stride, i + stride]
                    .iter()
                    .any(|&n| grid[n].is_none());
                let colour = if edge || l < 54 && (grid[i - stride] > Some(90) || grid[i - 1] > Some(120)) {
                    5
                } else if (p.y as i32 - top) % 4 == 0 {
                    if l > 140 { 5 } else { 2 }
                } else if dither(p.x as i32, p.y as i32) < 5 {
                    match l {
                        0..=64 => 0,
                        65..=119 => 1,
                        120..=179 => 2,
                        _ => 4,
                    }
                } else {
                    8 // Transparent space between scan lines.
                };
                let offset = noise((p.x as i32 - left) / 3, (p.y as i32 - top) / 2) - 12;
                Scan { offset, colour, edge }
            })
            .collect();
        Self {
            dots,
            bottom,
            height: bottom - top + 1,
        }
    }

    pub(super) fn paint(&self, fb: &mut Framebuffer, at: Point, frame: &Frame, table: &[Index], owner: usize, t: i32) {
        let band = band(owner);
        let trace = self.bottom + 4 - (self.height + 12) * t / 11;
        let sweep = self.bottom + 7 - (self.height + 20) * (t - 12) / 17;
        for (p, scan) in frame.iter().zip(&self.dots) {
            let (x, y) = (p.x as i32, p.y as i32);
            let first = y - trace + scan.offset.div_euclid(5);
            if first < 0 {
                continue;
            }
            let last = y - sweep + scan.offset.div_euclid(4);
            let c = if last >= 5 || last >= 3 && dither(x, y) >= 8 {
                table[p.ink as usize]
            } else if last >= 0 || first == 0 {
                palette::WHITE
            } else if last >= -3 || first < 3 {
                band[6]
            } else if scan.edge && (y + t).rem_euclid(20) < 4 {
                band[7]
            } else if scan.colour < 8 {
                band[scan.colour as usize]
            } else {
                continue;
            };
            dot(fb, at.0 + x, at.1 + y, c);
            if (10..=28).contains(&t) && x % 3 == 0 && y == sweep + 6 - (noise(x, 1) + t * 2) % 15 && noise(x, y) <= 14
            {
                dot(fb, at.0 + x, at.1 + y - 6, band[7]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::fights::flat_game;

    #[test]
    fn every_site_fits_all_designer_sizes_and_keeps_its_team_colours() {
        for kit in [beetles(), amphibians(), dinosaurs(), robots(), aliens()] {
            for w in 1..=8 {
                for h in 1..=8 {
                    let (w, h) = (w * TILE_PX, h * TILE_PX);
                    let mut corners = [false; 4];
                    let mut team = false;
                    for y in 0..h + PAD {
                        let row = source(y, h) * STRIDE;
                        for x in 0..w + PAD {
                            if let Pixel::Ink(i) = kit.pixels[row + source(x, w)] {
                                assert!(x < w && y < h);
                                team |= kit.inks[i as usize].1 != 0;
                                if x.min(w - 1 - x) < 12 && y.min(h - 1 - y) < 12 {
                                    corners[(x >= w / 2) as usize + 2 * (y >= h / 2) as usize] = true;
                                }
                            }
                        }
                    }
                    assert!(team && corners.iter().all(|&c| c), "{w}x{h}");
                }
            }
        }
    }

    #[test]
    fn reveal_follows_work_done_including_fast_and_paused_builds() {
        assert_eq!(phase(600, 61), -1);
        assert_eq!(phase(600, 60), 0);
        assert_eq!(phase(600, 30), 15);
        assert_eq!(phase(12, 6), 15);
        assert_eq!(phase(600, 1), 29);

        let mut g = flat_game(32, 32);
        let b = g.building_kind_index(0, "barracks").unwrap();
        g.factions[0]
            .buildings
            .iter_mut()
            .find(|d| d.id == "barracks")
            .unwrap()
            .sprite = Some("phase_gate".into());
        g.add_building(b, 1, 2, 2, false);
        let art = MatchArt::new(&g).buildings;
        let draw = |g: &Game, cam: Camera| {
            let mut fb = Framebuffer::new();
            fb.px.fill(palette::GROUND);
            art.draw(&mut fb, g, cam, None);
            fb.px
        };
        let cam = Camera { x: 0, y: 0 };
        let start = draw(&g, cam);
        assert!(start.iter().any(|&c| band(0).contains(&c)));
        g.buildings[0].build_ticks_left = 30;
        let mid = draw(&g, cam);
        assert!(start != mid);
        g.world.tick += 120;
        assert!(mid == draw(&g, cam));
        let clipped = draw(&g, Camera { x: 100, y: 104 });
        for y in 0..80 {
            assert_eq!(
                &clipped[y * FB_W..y * FB_W + 140],
                &mid[(y + 104) * FB_W + 100..(y + 104) * FB_W + 240]
            );
        }
        g.buildings[0].build_ticks_left = 1;
        let final_scan = draw(&g, cam);
        g.buildings[0].complete = true;
        g.buildings[0].build_ticks_left = 0;
        assert!(final_scan == draw(&g, cam));
    }

    #[test]
    fn both_new_trios_animate_and_recolour_their_two_materials_independently() {
        for name in ["turbine", "relay", "works", "cube_cache", "phase_gate", "player_hub"] {
            let spec = selected(Some(name), false).unwrap();
            let sheet = spec.sheet.get_or_init(|| Sheet::load(spec));
            let art = ART.iter().position(|s| s.name == name).unwrap();
            let mut shown = Shown::default();
            shown.building(art, [None; 2]);
            let original = sheet.tables(&Colours::of(&shown), [None; 2]);
            for part in 0..2 {
                let mut skins = [None; 2];
                skins[part] = Some([221, 48, 89]);
                // In the same colours, so only a skin changes a shade's entry.
                let mut shown = Shown::default();
                shown.building(art, [None; 2]);
                shown.building(art, skins);
                let c = Colours::of(&shown);
                let (plain, changed) = (sheet.tables(&c, [None; 2]), sheet.tables(&c, skins));
                let mut changed_shades = BTreeSet::new();
                for (i, (_, material)) in sheet.inks.iter().enumerate() {
                    if plain[0][i] != changed[0][i] {
                        assert_eq!(*material, 2 + part as u8);
                        changed_shades.insert(changed[0][i]);
                    }
                }
                assert!(changed_shades.len() > 1, "{name} material {part}");
            }
            let pixels = |frame: &Frame| {
                frame
                    .iter()
                    .map(|p| (p.x, p.y, original[0][p.ink as usize]))
                    .collect::<Vec<_>>()
            };
            let still = pixels(&sheet.body[0]);
            assert!(sheet.body.iter().skip(1).any(|f| pixels(f) != still), "{name}");
        }
    }
}
