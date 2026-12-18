//! The shared 256-color palette.
//!
//! Every pixel on screen is an index into this palette. Indices 8 to 15 are reserved
//! for player color, and 96 to 255 are the unit sprites' colors (see `sprites`); the
//! game's own colors are below 96.
//! A map without art of its own is drawn in flat debug colors that match `maps/demo.png`.
//!
//! A map's art has its own colors beside these 256, which the units fill (`map_art`). A
//! pixel showing the map's art holds `GROUND`, or `GROUND_SHADE` where a unit's shadow
//! falls on it, and the framebuffer's second plane says which of the art's colors it is.

/// A palette index.
pub type Index = u8;

pub const BLACK: Index = 0;
pub const WHITE: Index = 1;
pub const PANEL: Index = 2;
pub const PANEL_LIGHT: Index = 3;
pub const PANEL_DARK: Index = 4;
pub const CURSOR_OUTLINE: Index = 5;
/// The map's art shows here: the framebuffer's `ground` plane has which of its colors.
pub const GROUND: Index = 6;
/// The map's art in a unit's shadow.
pub const GROUND_SHADE: Index = 7;
/// Added to a pixel's value in the framebuffer's second plane: that color of the map's
/// art as a player remembers it, under fog.
pub const GROUND_FOG: u8 = 128;

/// The first of the 8 indices reserved for player color.
pub const PLAYER_BAND: Index = 8;

pub const LOW: Index = 16;
pub const LOW_ALT: Index = 17;
pub const HIGH: Index = 18;
pub const HIGH_ALT: Index = 19;
pub const CLIFF: Index = 20;
pub const RAMP: Index = 21;
pub const WATER: Index = 22;
pub const WATER_ALT: Index = 23;
pub const MATTER: Index = 24;
pub const MATTER_EDGE: Index = 25;
pub const ENERGY: Index = 26;
pub const ENERGY_EDGE: Index = 27;
pub const START_1: Index = 28;
pub const START_2: Index = 29;
pub const BASE: Index = 30;
pub const BASE_EDGE: Index = 31;
pub const UNIT_1: Index = 32;
pub const UNIT_2: Index = 33;
pub const UNIT_OUTLINE: Index = 34;
pub const AIR_RING: Index = 35;
pub const SHADOW: Index = 36;
pub const BUILDING_1: Index = 37;
pub const BUILDING_2: Index = 38;
pub const BUILDING_1_LIGHT: Index = 39;
pub const BUILDING_2_LIGHT: Index = 40;
pub const BAR_BACK: Index = 41;
pub const BAR_BUILD: Index = 42;
pub const BAR_WORK: Index = 43;
pub const DRY: Index = 44;
pub const DRY_EDGE: Index = 45;
pub const TEXT_DIM: Index = 46;
pub const PEBBLE_LOW: Index = 47;
pub const PEBBLE_HIGH: Index = 48;
pub const SELECT: Index = 49;
pub const ROCK: Index = 50;
pub const ROCK_HATCH: Index = 51;
pub const ROCK_LIP: Index = 52;
pub const SHADE: Index = 53;
pub const SHADE_ALT: Index = 54;
pub const SHADE_PEBBLE: Index = 55;
// Combat (stage 4). Kept apart from the art's indices above.
pub const HP_GOOD: Index = 60;
pub const HP_MID: Index = 61;
pub const HP_LOW: Index = 62;
pub const MANA: Index = 63;
// The army-building screen.
pub const ED_CANVAS: Index = 64;
pub const ED_UNIT: Index = 65;
pub const ED_BUILDING: Index = 66;
pub const ED_RESEARCH: Index = 67;
/// The team colors (8), then the skins' main and shade colors (16): see `colors`.
pub const ED_TEAM: Index = 68;
pub const ED_SKIN: Index = 76;

/// The palette's colors, as 0x00RRGGBB.
#[derive(Clone)]
pub struct Palette {
    colors: [u32; 256],
    /// The map art's own colors, and each as it is in a unit's shadow.
    ground: [u32; 256],
    ground_shade: [u32; 256],
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

impl Palette {
    /// The palette used until the art's own palette is built.
    pub fn debug() -> Palette {
        let mut colors = [0u32; 256];
        let mut set = |i: Index, c: u32| colors[i as usize] = c;
        set(BLACK, rgb(0, 0, 0));
        set(WHITE, rgb(255, 255, 255));
        set(PANEL, rgb(44, 48, 56));
        set(PANEL_LIGHT, rgb(92, 98, 110));
        set(PANEL_DARK, rgb(20, 22, 26));
        set(CURSOR_OUTLINE, rgb(16, 16, 16));
        // A placeholder blue ramp in the player band.
        for k in 0..8u8 {
            let v = 40 + k as u32 * 28;
            set(PLAYER_BAND + k, rgb((v / 4) as u8, (v / 2) as u8, v.min(255) as u8));
        }
        // These match the colors in maps/make_demo_map.py, so the client's map can be
        // checked against maps/demo.png.
        set(LOW, rgb(150, 128, 92));
        set(LOW_ALT, rgb(144, 122, 88));
        set(HIGH, rgb(196, 176, 130));
        set(HIGH_ALT, rgb(189, 169, 124));
        set(CLIFF, rgb(82, 66, 50));
        set(RAMP, rgb(176, 150, 104));
        set(WATER, rgb(52, 92, 150));
        set(WATER_ALT, rgb(56, 98, 158));
        set(MATTER, rgb(90, 200, 230));
        set(MATTER_EDGE, rgb(40, 120, 150));
        set(ENERGY, rgb(120, 230, 90));
        set(ENERGY_EDGE, rgb(60, 140, 40));
        set(START_1, rgb(220, 60, 60));
        set(START_2, rgb(60, 90, 220));
        set(BASE, rgb(230, 230, 230));
        set(BASE_EDGE, rgb(170, 170, 170));
        // Debug units until the sprites exist.
        set(UNIT_1, rgb(220, 40, 40));
        set(UNIT_2, rgb(40, 70, 220));
        set(UNIT_OUTLINE, rgb(24, 20, 16));
        set(AIR_RING, rgb(250, 250, 250));
        set(SHADOW, rgb(70, 60, 44));
        // Debug buildings: darker than their owner's units, lighter while going up.
        set(BUILDING_1, rgb(140, 36, 36));
        set(BUILDING_2, rgb(36, 56, 150));
        set(BUILDING_1_LIGHT, rgb(200, 120, 110));
        set(BUILDING_2_LIGHT, rgb(110, 130, 210));
        set(BAR_BACK, rgb(16, 16, 16));
        set(BAR_BUILD, rgb(240, 200, 60));
        set(BAR_WORK, rgb(90, 220, 110));
        // Resources that have run dry.
        set(DRY, rgb(120, 110, 96));
        set(DRY_EDGE, rgb(96, 88, 76));
        set(TEXT_DIM, rgb(160, 166, 176));
        // Pebbles on the ground, so feet that slide show.
        set(PEBBLE_LOW, rgb(118, 98, 70));
        set(PEBBLE_HIGH, rgb(160, 142, 102));
        set(SELECT, rgb(60, 230, 80));
        // Cliffs as the sprite test drew them: a hatched rock face with a dark lip, and
        // the plateau's shadow on the low ground at the foot of a north-facing edge.
        set(ROCK, rgb(124, 100, 74));
        set(ROCK_HATCH, rgb(104, 84, 62));
        set(ROCK_LIP, rgb(72, 58, 44));
        set(SHADE, rgb(117, 100, 72));
        set(SHADE_ALT, rgb(112, 95, 69));
        set(SHADE_PEBBLE, rgb(94, 79, 56));
        set(HP_GOOD, rgb(70, 210, 80));
        set(HP_MID, rgb(230, 200, 50));
        set(HP_LOW, rgb(220, 50, 40));
        set(MANA, rgb(150, 110, 240));
        set(ED_CANVAS, rgb(30, 33, 40));
        set(ED_UNIT, rgb(40, 92, 116));
        set(ED_BUILDING, rgb(116, 78, 42));
        set(ED_RESEARCH, rgb(56, 60, 70));
        for (i, (_, c)) in crate::colors::TEAM.iter().enumerate() {
            set(ED_TEAM + i as Index, rgb(c[0], c[1], c[2]));
        }
        for (i, (_, main, shade)) in crate::colors::SKINS.iter().enumerate() {
            set(ED_SKIN + 2 * i as Index, rgb(main[0], main[1], main[2]));
            set(ED_SKIN + 2 * i as Index + 1, rgb(shade[0], shade[1], shade[2]));
        }
        Palette { colors, ground: [0; 256], ground_shade: [0; 256] }
    }

    /// Sets the map art's colors (`GROUND_FOG` of them at most), and what a shadow
    /// multiplies each by. Each has its remembered color too, `GROUND_FOG` further on:
    /// half as bright and a third of the way to grey.
    pub fn set_ground(&mut self, colors: &[[u8; 3]], shade: [f32; 3]) {
        let fogged = |c: [u8; 3]| {
            let grey = 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
            let f: [u8; 3] = std::array::from_fn(|k| (0.5 * (0.65 * c[k] as f32 + 0.35 * grey)).round() as u8);
            rgb(f[0], f[1], f[2])
        };
        for (i, c) in colors.iter().enumerate().take(GROUND_FOG as usize) {
            let dim: [u8; 3] = std::array::from_fn(|k| (c[k] as f32 * shade[k]).round() as u8);
            self.ground[i] = rgb(c[0], c[1], c[2]);
            self.ground_shade[i] = rgb(dim[0], dim[1], dim[2]);
            self.ground[i + GROUND_FOG as usize] = fogged(*c);
            self.ground_shade[i + GROUND_FOG as usize] = fogged(dim);
        }
    }

    /// The color a pixel shows, as 0x00RRGGBB: its index's, or for the map's art, the
    /// color the ground plane names.
    #[inline]
    pub fn shown(&self, i: Index, ground: u8) -> u32 {
        match i {
            GROUND => self.ground[ground as usize],
            GROUND_SHADE => self.ground_shade[ground as usize],
            _ => self.colors[i as usize],
        }
    }

    /// Sets an index's color.
    pub fn set(&mut self, i: Index, c: [u8; 3]) {
        self.colors[i as usize] = rgb(c[0], c[1], c[2]);
    }

    /// The color of an index, as 0x00RRGGBB.
    pub fn color(&self, i: Index) -> u32 {
        self.colors[i as usize]
    }

    /// The color of an index, as red, green and blue.
    pub fn rgb(&self, i: Index) -> [u8; 3] {
        let c = self.colors[i as usize];
        [(c >> 16) as u8, (c >> 8) as u8, c as u8]
    }
}
