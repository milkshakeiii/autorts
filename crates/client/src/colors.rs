//! Team colors and unit skins, chosen on the army-building screen (Henry,
//! 2026-12-08: "leave a spot for unit sprite previews and color choices (team
//! color + individual unit skin colors)").
//!
//! For now the choices are saved with the faction and shown in the preview,
//! which is a stand-in until the sprites are drawn with them: the sprites'
//! team band (see `sprites`) is where a team color goes, and a skin will
//! recolor the rest of a unit's sprite.

use crate::palette::{self, Index};

/// The team colors: Brood War's eight player colors.
pub const TEAM: [(&str, [u8; 3]); 8] = [
    ("red", [196, 40, 36]),
    ("blue", [40, 80, 220]),
    ("teal", [32, 156, 156]),
    ("purple", [128, 52, 176]),
    ("orange", [236, 132, 24]),
    ("brown", [112, 72, 36]),
    ("white", [220, 224, 228]),
    ("yellow", [228, 212, 44]),
];

/// Unit skins: a main color and its shade.
pub const SKINS: [(&str, [u8; 3], [u8; 3]); 8] = [
    ("natural", [204, 160, 120], [150, 108, 76]),
    ("pale", [236, 220, 200], [184, 164, 144]),
    ("dark", [116, 80, 56], [76, 50, 34]),
    ("chitin", [112, 64, 112], [72, 36, 72]),
    ("steel", [150, 160, 172], [96, 104, 116]),
    ("gold", [216, 176, 72], [156, 120, 40]),
    ("jade", [72, 168, 120], [40, 112, 76]),
    ("crimson", [176, 52, 64], [116, 28, 40]),
];

/// The palette index of a team color.
pub fn team_index(i: usize) -> Index {
    palette::ED_TEAM + i as Index
}

/// The palette indices of a skin: main, shade.
pub fn skin_index(i: usize) -> (Index, Index) {
    (palette::ED_SKIN + 2 * i as Index, palette::ED_SKIN + 2 * i as Index + 1)
}

/// A team color's place in the list, by name (the first if unknown or unset).
pub fn team_of(name: Option<&str>) -> usize {
    name.and_then(|n| TEAM.iter().position(|(t, _)| *t == n)).unwrap_or(0)
}

/// A skin's place in the list, by name (the first if unknown or unset).
pub fn skin_of(name: Option<&str>) -> usize {
    name.and_then(|n| SKINS.iter().position(|(t, ..)| *t == n)).unwrap_or(0)
}
