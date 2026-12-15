//! The transformation's whirl (`autorts_client::transform`) drawn between two pictures that
//! aren't in the client's atlas yet, one unit on each side, for a GIF: a pause, the first
//! picture whirling into the second, a pause, and back.
//!
//! `cargo run -p autorts-client --release --example transform_demo -- FROM_DIR INTO_DIR OUT_DIR [FACING]`
//!
//! FROM_DIR and INTO_DIR hold a picture for each facing, `south-east.png` and so on, on the
//! same canvas (the robots' `stance` and `stance_wh`, as PixelLab turned them). FACING is
//! `south-east` unless given. The frames go to OUT_DIR as frame_000.png and so on, at three
//! times the size, a tick each. `art-tests/nano-banana-sprites/transform_fx.py client` runs
//! this on the robots and makes the GIF.
//!
//! As the game would draw them: player 1's unit in red and player 2's in blue, the team
//! band in its side's colour (here the saturated blue stripe, as `sheets.py` finds the
//! beetles' band, shaded as the game shades a band), and each glowing in its team colour,
//! on the low ground's colour. The ground point is the middle of the first picture's
//! bottom rows, for both pictures (they share a canvas).

use std::path::{Path, PathBuf};

use autorts_client::colors;
use autorts_client::palette::{self, Index, Palette};
use autorts_client::present::{FB_W, Framebuffer};
use autorts_client::screenshot::write_png;
use autorts_client::transform::{self, Pixel, WHIRL};

const SCALE: usize = 3;

/// A picture's opaque pixels: where, and their colour as drawn.
fn read(path: &Path) -> Vec<(i32, i32, [u8; 3])> {
    let decoder = png::Decoder::new(std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    let mut decoder = decoder;
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    let ch = info.line_size / info.width as usize;
    assert_eq!(ch, 4, "{} isn't RGBA", path.display());
    let mut out = Vec::new();
    for y in 0..info.height as usize {
        for x in 0..info.width as usize {
            let p = &buf[y * info.line_size + x * ch..][..4];
            if p[3] > 127 {
                out.push((x as i32, y as i32, [p[0], p[1], p[2]]));
            }
        }
    }
    out
}

/// The team band: the saturated blue stripe.
fn team_band(c: [u8; 3]) -> bool {
    let [r, g, b] = c.map(i32::from);
    b > r + 60 && b > g + 40
}

fn lum(c: [u8; 3]) -> f32 {
    0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: transform_demo FROM_DIR INTO_DIR OUT_DIR [FACING]");
        std::process::exit(2);
    }
    let facing = args.get(3).map_or("south-east", |s| s.as_str());
    let (from, into) = (read(&Path::new(&args[0]).join(format!("{facing}.png"))), read(&Path::new(&args[1]).join(format!("{facing}.png"))));
    let out = PathBuf::from(&args[2]);
    std::fs::create_dir_all(&out).unwrap();

    // The band's shades, as the game shades a band: each colour's brightness against the
    // band's mean, in the side's team colour.
    let band: Vec<[u8; 3]> = from.iter().chain(&into).map(|p| p.2).filter(|&c| team_band(c)).collect();
    let mean = band.iter().map(|&c| lum(c)).sum::<f32>() / band.len().max(1) as f32;
    let top = band.iter().map(|&c| lum(c) / mean).fold(1.0, f32::max);
    let teams = [colors::TEAM[0].1, colors::TEAM[1].1];

    // A palette entry for each colour on each side, from the sprites' first entry up.
    let mut pal = Palette::debug();
    let mut colours: Vec<[u8; 3]> = Vec::new();
    let mut entry = |c: [u8; 3]| -> Index {
        let k = colours.iter().position(|&d| d == c).unwrap_or_else(|| {
            colours.push(c);
            colours.len() - 1
        });
        (autorts_client::sprites::FIRST_INDEX + k) as Index
    };
    let mut pictures: Vec<[Vec<Pixel>; 2]> = Vec::new();
    for team in teams {
        let mut pic = |p: &[(i32, i32, [u8; 3])]| -> Vec<Pixel> {
            p.iter()
                .map(|&(x, y, c)| {
                    let c = if team_band(c) { colors::shade(team, lum(c) / mean, top) } else { c };
                    Pixel { x, y, i: entry(c) }
                })
                .collect()
        };
        pictures.push([pic(&from), pic(&into)]);
    }
    assert!(colours.len() <= 256 - autorts_client::sprites::FIRST_INDEX);
    for (k, &c) in colours.iter().enumerate() {
        pal.set((autorts_client::sprites::FIRST_INDEX + k) as Index, c);
    }
    for (side, &team) in teams.iter().enumerate() {
        transform::set_glow(&mut pal, side, team);
    }

    // The ground point: the middle of the first picture's bottom rows.
    let bottom = from.iter().map(|p| p.1).max().unwrap();
    let feet: Vec<i32> = from.iter().filter(|p| p.1 >= bottom - 3).map(|p| p.0).collect();
    let anchor = (feet.iter().sum::<i32>() as f32 / feet.len() as f32, bottom as f32);
    let (w, h) = (2 * 120, 120);
    let grounds = [(60.0, 100.0), (180.0, 100.0)];

    let pairs: Vec<[Vec<(Pixel, Pixel)>; 2]> = pictures.iter().map(|[a, b]| [transform::pair(a, b), transform::pair(b, a)]).collect();
    // A pause, there, a pause, back, a pause: (which way, ticks done), None for at rest.
    let mut timeline: Vec<(usize, Option<u32>)> = Vec::new();
    timeline.extend(std::iter::repeat_n((0, None), 15));
    timeline.extend((1..WHIRL).map(|d| (0, Some(d))));
    timeline.extend(std::iter::repeat_n((1, None), 20));
    timeline.extend((1..WHIRL).map(|d| (1, Some(d))));
    timeline.extend(std::iter::repeat_n((0, None), 5));
    for (n, &(way, done)) in timeline.iter().enumerate() {
        let mut fb = Framebuffer::new();
        fb.fill_rect(0, 0, w, h, palette::LOW);
        for (side, ground) in grounds.iter().enumerate() {
            let at = ((ground.0 - anchor.0).round() as i32, (ground.1 - anchor.1).round() as i32);
            match done {
                Some(d) => transform::draw(&mut fb, &pairs[side][way], at, at, ground.0, d, WHIRL, &transform::glow(side)),
                None => {
                    for p in &pictures[side][way] {
                        fb.set(at.0 + p.x, at.1 + p.y, p.i);
                    }
                }
            }
        }
        let mut rgb = Vec::with_capacity(w as usize * h as usize * SCALE * SCALE * 3);
        for y in 0..h as usize * SCALE {
            for x in 0..w as usize * SCALE {
                rgb.extend(pal.rgb(fb.px[(y / SCALE) * FB_W + x / SCALE]));
            }
        }
        write_png(&out.join(format!("frame_{n:03}.png")), (w as usize * SCALE) as u32, (h as usize * SCALE) as u32, &rgb).unwrap();
    }
    println!("{} frames in {}", timeline.len(), out.display());
}
