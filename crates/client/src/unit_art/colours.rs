//! The colours a screen draws its units and buildings in.
//!
//! The screen has 256 colours (Henry, 2026-12-10: "would doing closest-match to 256 colors
//! make sense?", and on the comparison, "no complaints from me"). Below `FIRST_INDEX` they're
//! the game's own. The rest are, in order, both sides' team bands, both sides' lights, the
//! cards' skins, and what's left (`FREE`), which is fitted to the art. Every creature keeps its
//! own colours (`SpritePalette`) and every building its picture's, and each is drawn with the
//! entry nearest it.
//!
//! The free entries are fitted to what one match, or one screen, shows (`Shown`), not to all
//! the art there is: a match has some fifteen creatures in it, each in one or two pairs of
//! skins, and the entries go much further among those. So a new creature costs the others
//! nothing in a match without it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};

use super::BY_SIDE;
use super::buildings;
use crate::colors::{self, CARD_SKINS, GLOW_LEN, Rgb, TEAM_SHADES};
use crate::palette::{self, Index, Palette};
use crate::sprites::{FIRST_INDEX, GLOW_FIRST, OWN_FIRST, Part, SpriteSet, TEAM_FIRST, Table};

/// Where each side's team band and light start, and the cards' skins, and the free entries.
const BAND: usize = FIRST_INDEX;
const LIGHT: usize = BAND + 2 * TEAM_SHADES.len();
const CARDS: usize = LIGHT + 2 * GLOW_LEN;
const FREE: usize = CARDS + 2 * CARD_SKINS.len();

/// The entries of a side's team band, dark to light.
pub(super) fn band(side: usize) -> std::ops::Range<usize> {
    let first = BAND + side * TEAM_SHADES.len();
    first..first + TEAM_SHADES.len()
}

/// The entries of a card's skin, by its place in `CARD_SKINS`: main, shade.
pub fn card_skin_index(i: usize) -> (Index, Index) {
    ((CARDS + 2 * i) as Index, (CARDS + 2 * i + 1) as Index)
}

/// Main colour 1's skin and main colour 2's, None for as drawn.
pub type Skins = [Option<Rgb>; 2];

/// A unit's skins.
pub fn skins_of(skin: Option<&str>, skin2: Option<&str>) -> Skins {
    [colors::skin_rgb(skin), colors::skin_rgb(skin2)]
}

/// Everything a match or a screen shows that's drawn in its art's colours.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// Creatures' palettes (`SpriteSet::palettes`), in the skins they're worn in.
    worn: BTreeSet<(usize, Skins)>,
    /// Buildings' art, by its place in the list, in its skins.
    built: BTreeSet<(usize, Skins)>,
    /// Colours drawn flat: the effects'.
    flat: BTreeSet<Rgb>,
}

impl Shown {
    /// A sprite, by its place in the set's units.
    pub fn sprite(&mut self, unit: usize, skins: Skins) {
        self.palette(SpriteSet::shared().units[unit].palette, skins);
    }

    /// A creature's palette.
    pub fn palette(&mut self, palette: usize, skins: Skins) {
        self.worn.insert((palette, skins));
    }

    /// A form's sprite, by the form's name.
    pub fn form(&mut self, name: &str, skins: Skins) {
        if let Some(u) = SpriteSet::shared().unit_of(name) {
            self.sprite(u, skins);
        }
    }

    pub fn building(&mut self, art: usize, skins: Skins) {
        self.built.insert((art, skins));
    }

    pub fn matter_patches(&mut self) {
        self.palette(SpriteSet::shared().terrain(), [None; 2]);
    }

    pub fn flat(&mut self, colours: impl IntoIterator<Item = Rgb>) {
        self.flat.extend(colours);
    }

    /// The colours to fit: each part of each thing shown, as it would be with a palette of its
    /// own, each colour with how much of the part it is. Every part counts the same, a small
    /// creature's as much as a hall's, and the effects' colours together as one.
    fn groups(&self) -> Vec<Group> {
        let set = SpriteSet::shared();
        let mut out = Vec::new();
        for &(p, skins) in &self.worn {
            let own = &set.palettes[p];
            for (part, skin) in [(Part::Fixed, None), (Part::Main, skins[0]), (Part::Second, skins[1])] {
                let top = own.top(part);
                out.push(own.colours.iter().filter(|c| c.part == part)
                    .map(|c| (skin.map_or(c.rgb, |s| colors::shade(s, c.shade, top)), c.weight)).collect());
            }
        }
        out.extend(self.built.iter().flat_map(|&(art, skins)| buildings::colours_of(art, skins)));
        out.push(self.flat.iter().map(|&c| (c, 1.0)).collect());
        out.retain(|g: &Group| !g.is_empty());
        for g in &mut out {
            let all: f32 = g.iter().map(|c| c.1).sum();
            g.iter_mut().for_each(|c| c.1 /= all.max(1e-6));
        }
        out
    }
}

/// A part's colours, each with its share of it.
pub(super) type Group = Vec<(Rgb, f32)>;

/// The colours one match, or one screen, is drawn in.
pub struct Colours {
    /// The free entries' colours.
    free: Vec<Rgb>,
    /// Every palette entry a colour can be drawn with, in Lab: the game's own (but those a
    /// match colours by side), the cards' skins and the free entries.
    choices: Vec<(Index, Lab)>,
}

/// How many screens' colours are kept, the last used, so that going back to one, or having
/// several at once, doesn't fit them again.
const KEPT: usize = 24;

type Fit = Arc<OnceLock<Arc<Colours>>>;

impl Colours {
    /// The colours for what's shown.
    pub fn of(shown: &Shown) -> Arc<Colours> {
        static FITS: Mutex<Vec<(Shown, Fit)>> = Mutex::new(Vec::new());
        let fit = {
            let mut fits = FITS.lock().unwrap_or_else(|e| e.into_inner());
            let at = fits.iter().position(|(s, _)| s == shown);
            let entry = at.map_or_else(|| (shown.clone(), Fit::default()), |i| fits.remove(i));
            let fit = entry.1.clone();
            fits.push(entry);
            if fits.len() > KEPT {
                fits.remove(0);
            }
            fit
        };
        // (Fitted with the list let go, so only those wanting the same one wait.)
        fit.get_or_init(|| Arc::new(Colours::fit(shown))).clone()
    }

    fn fit(shown: &Shown) -> Colours {
        let debug = Palette::debug();
        let varies = |i: Index| {
            (palette::PLAYER_BAND..palette::PLAYER_BAND + 8).contains(&i) || BY_SIDE.contains(&i)
                || [palette::GROUND, palette::GROUND_SHADE].contains(&i)
        };
        let own = (0..FIRST_INDEX as Index).filter(|&i| !varies(i)).map(|i| (i, lab(debug.rgb(i))));
        let mut choices: Vec<(Index, Lab)> = own.chain(card_skins().map(|(i, c)| (i, lab(c)))).collect();
        let free = fitted(&shown.groups(), &choices.iter().map(|c| c.1).collect::<Vec<_>>(), 256 - FREE);
        choices.extend(free.iter().enumerate().map(|(k, &c)| ((FREE + k) as Index, lab(c))));
        Colours { free, choices }
    }

    /// The debug palette with them in it, and one team's colour, by its place in
    /// `colors::TEAM`: a screen's that shows one side.
    pub fn screen(&self, team: usize) -> Palette {
        let mut pal = Palette::debug();
        self.set(&mut pal, [colors::TEAM[team.min(colors::TEAM.len() - 1)].1; 2]);
        pal
    }

    /// Puts them into the palette, with each side's team colour (one of `colors::TEAM`).
    pub fn set(&self, pal: &mut Palette, teams: [Rgb; 2]) {
        for (side, team) in teams.into_iter().enumerate() {
            for (i, c) in band(side).zip(colors::team_band(team)) {
                pal.set(i as Index, c);
            }
            let light = colors::team_glow(team).expect("every team colour has a light");
            for (k, c) in light.into_iter().enumerate() {
                pal.set((LIGHT + side * GLOW_LEN + k) as Index, c);
            }
        }
        for (i, c) in card_skins().chain(self.free.iter().enumerate().map(|(k, &c)| ((FREE + k) as Index, c))) {
            pal.set(i, c);
        }
    }

    /// The entry nearest a colour.
    pub fn nearest(&self, c: Rgb) -> Index {
        let l = lab(c);
        self.choices.iter().min_by(|a, b| d2(a.1, l).total_cmp(&d2(b.1, l))).map_or(0, |(i, _)| *i)
    }

    /// What a creature's atlas indices are drawn with, for a side, by its palette and its
    /// skins. The team band and its light go to the side's, exactly.
    pub fn table(&self, palette: usize, skins: Skins, side: usize) -> Table {
        let mut t: Table = std::array::from_fn(|i| i as Index);
        for (k, i) in band(side).enumerate() {
            t[TEAM_FIRST + k] = i as Index;
        }
        for k in 0..GLOW_LEN {
            t[GLOW_FIRST + k] = (LIGHT + side * GLOW_LEN + k) as Index;
        }
        let own = &SpriteSet::shared().palettes[palette];
        let tops = [own.top(Part::Main), own.top(Part::Second)];
        for (k, c) in own.colours.iter().enumerate() {
            let skin = match c.part {
                Part::Fixed => None,
                Part::Main => skins[0].map(|s| (s, tops[0])),
                Part::Second => skins[1].map(|s| (s, tops[1])),
            };
            t[OWN_FIRST + k] = self.nearest(skin.map_or(c.rgb, |(s, top)| colors::shade(s, c.shade, top)));
        }
        t
    }

    /// A form's sprite's table, by the form's name, on the first side.
    pub fn form(&self, name: &str, skins: Skins) -> Table {
        let set = SpriteSet::shared();
        self.table(set.unit_of(name).map_or(0, |u| set.units[u].palette), skins, 0)
    }

    /// How far off each part of what's shown is drawn, on average, in Lab.
    #[cfg(test)]
    pub fn off(&self, shown: &Shown) -> Vec<f32> {
        let far = |c: Rgb| self.choices.iter().map(|a| d2(a.1, lab(c))).fold(f32::MAX, f32::min).sqrt();
        shown.groups().iter().map(|g| g.iter().map(|(c, w)| far(*c) * w).sum()).collect()
    }
}

/// The cards' skins' entries, and their colours.
fn card_skins() -> impl Iterator<Item = (Index, Rgb)> {
    CARD_SKINS.iter().enumerate().flat_map(|(i, (_, main, shade))| {
        let (a, b) = card_skin_index(i);
        [(a, *main), (b, *shade)]
    })
}

// ---- Fitting ----

pub(super) type Lab = [f32; 3];

/// sRGB to CIE Lab (D65).
pub(super) fn lab(c: Rgb) -> Lab {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

pub(super) fn d2(a: Lab, b: Lab) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// The most steps the fit takes. It settles sooner, mostly.
const STEPS: usize = 100;
/// Shades closer than this in Lab are fitted as one.
const GRAIN: f32 = 2.0;

/// `k` colours for the groups' shades, by k-means in Lab: each to the middle of the shades
/// nearest it, over and over. `kept` are colours there already are, which serve the shades
/// nearest them.
fn fitted(groups: &[Group], kept: &[Lab], k: usize) -> Vec<Rgb> {
    // The shades, near ones together: each one's weight, and its Lab and RGB.
    let mut bins: BTreeMap<[i32; 3], (f32, [f32; 6])> = BTreeMap::new();
    for &(c, w) in groups.iter().flatten() {
        let l = lab(c);
        let bin = bins.entry(l.map(|v| (v / GRAIN).round() as i32)).or_default();
        bin.0 += w;
        for (sum, v) in bin.1.iter_mut().zip(l.into_iter().chain(c.map(f32::from))) {
            *sum += v * w;
        }
    }
    let shades: Vec<(f32, [f32; 6])> = bins.into_values().map(|(w, sum)| (w, sum.map(|v| v / w))).collect();
    if shades.is_empty() {
        return vec![[0; 3]; k];
    }
    let place = |m: &[f32; 6]| -> Lab { [m[0], m[1], m[2]] };
    let served: Vec<f32> = shades.iter().map(|(_, m)| kept.iter().map(|&c| d2(c, place(m))).fold(f32::MAX, f32::min)).collect();
    // The shade worst served, for its weight.
    let worst = |off: &[f32]| (0..shades.len()).max_by(|&a, &b| (shades[a].0 * off[a]).total_cmp(&(shades[b].0 * off[b]))).unwrap();

    let mut away = served.clone();
    let mut centres: Vec<[f32; 6]> = Vec::with_capacity(k);
    while centres.len() < k {
        let c = shades[worst(&away)].1;
        centres.push(c);
        for (a, (_, m)) in away.iter_mut().zip(&shades) {
            *a = a.min(d2(place(&c), place(m)));
        }
    }
    for _ in 0..STEPS {
        let mut sums = vec![(0.0f32, [0.0f32; 6]); k];
        for (i, (w, m)) in shades.iter().enumerate() {
            away[i] = served[i];
            let mut nearest = None;
            for (c, centre) in centres.iter().enumerate() {
                let d = d2(place(centre), place(m));
                if d < away[i] {
                    (away[i], nearest) = (d, Some(c));
                }
            }
            if let Some(c) = nearest {
                sums[c].0 += w;
                for (sum, v) in sums[c].1.iter_mut().zip(m) {
                    *sum += v * w;
                }
            }
        }
        let before = centres.clone();
        for (centre, (w, sum)) in centres.iter_mut().zip(sums) {
            *centre = if w > 0.0 {
                sum.map(|v| v / w)
            } else {
                // One that serves no shade goes to the worst served.
                let i = worst(&away);
                away[i] = 0.0;
                shades[i].1
            };
        }
        if centres == before {
            break;
        }
    }
    centres.iter().map(|m| [m[3], m[4], m[5]].map(|v| v.round().clamp(0.0, 255.0) as u8)).collect()
}
