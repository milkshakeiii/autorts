//! Team colors and unit skins, chosen on the army-building screen (Henry,
//! 2026-12-08: "leave a spot for unit sprite previews and color choices (team
//! color + individual unit skin colors)").
//!
//! A unit's sprite takes three: the team color on its team band, and two skins,
//! main color 1 (the beetles' shells) and main color 2 (their crystals and
//! wings). Henry, 2026-12-09: "let's try the two colors first. and don't forget
//! the team color stripe of course (3rd color)". Each is shaded as the sprite
//! was drawn (`shade`); a skin not chosen leaves its part as drawn. The choices
//! are saved with the faction, and the blueprint screen's preview shows them on
//! the unit's icon (`sprites`).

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

/// A team's light has six fixed shades, independent of the ordinary band and both skins.
/// The same values color the mask previews, the atlas and both sides in a match.
pub(crate) const GLOW_LEN: usize = 6;

/// Look up a chosen team's glow. With no matching team, previews keep the original light.
pub(crate) fn team_glow(team: [u8; 3]) -> Option<[[u8; 3]; GLOW_LEN]> {
    use std::collections::BTreeMap;
    use std::sync::LazyLock;

    static RAMPS: LazyLock<BTreeMap<String, [u32; GLOW_LEN]>> = LazyLock::new(|| {
        toml::from_str(include_str!("../../../art/team-glow.toml")).expect("valid team glow colors")
    });
    let &(name, _) = TEAM.iter().find(|(_, rgb)| *rgb == team)?;
    Some(RAMPS.get(name)?.map(|rgb| {
        let [_, r, g, b] = rgb.to_be_bytes();
        [r, g, b]
    }))
}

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

/// Skins only the cards use, past the eight the unit screen offers (whose swatches have
/// entries of their own, `skin_index`, and there's no room below the sprites' colours for
/// more). The units' colours are fitted to these too, and a swatch of one is drawn with the
/// entry nearest it (`skin_entries`). Lost's, Henry's pick of four darker pairs on
/// 2026-12-20 ("something darker", "Lost 3"); Shelled's amber, Claude's draft
/// (P11), which he passed on 2026-12-21 ("Looks right").
pub const CARD_SKINS: [(&str, [u8; 3], [u8; 3]); 8] = [
    ("peat", [70, 54, 42], [44, 32, 24]),
    ("ash", [84, 84, 80], [54, 54, 50]),
    ("amber", [224, 124, 40], [156, 78, 20]),
    ("azure", [64, 116, 204], [36, 70, 140]),
    ("ink", [52, 54, 76], [30, 30, 46]),
    ("violet", [128, 92, 200], [82, 56, 138]),
    ("rose", [222, 122, 152], [158, 74, 102]),
    ("teal", [44, 148, 156], [22, 96, 104]),
];

/// Every skin a sprite's part can be worn in, but as drawn: the unit screen's eight on either
/// part, and a card's only on the part a palette puts it on, its first colour on the main
/// part or its second on the other.
pub fn worn_on(main: bool) -> impl Iterator<Item = [u8; 3]> {
    let cards = CARD_SKINS.iter().filter(move |(name, ..)| {
        autorts_sim::cards::cards().palettes.iter().any(|p| if main { &p.skin } else { &p.skin2 }.as_deref() == Some(name))
    });
    SKINS.iter().chain(cards).map(|(_, c, _)| *c)
}

/// A chosen color shaded as a sprite's pixel was drawn: `t` is the pixel's luminance against
/// its part's mean, `top` the part's lightest. At the mean, the color itself; darker below
/// it, in proportion; lighter above it, up to 0.7 of the way to white at the lightest
/// (recolour.py's ramp, as in previews/beetles_recolour_options.png).
pub fn shade(c: [u8; 3], t: f32, top: f32) -> [u8; 3] {
    c.map(|v| {
        let v = v as f32;
        let out = if t <= 1.0 { v * t } else { v + (255.0 - v) * ((t - 1.0) / (top - 1.0).max(1e-6)).min(1.0) * 0.7 };
        out.round().clamp(0.0, 255.0) as u8
    })
}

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

/// A skin's main color, by name: None if unset or unknown, for as drawn.
pub fn skin_rgb(name: Option<&str>) -> Option<[u8; 3]> {
    name.and_then(|n| SKINS.iter().chain(&CARD_SKINS).find(|(t, ..)| *t == n)).map(|(_, main, _)| *main)
}

/// The palette entries a skin's swatch is drawn with, by name: main, shade. One of the unit
/// screen's eight has its own; a card's is drawn with the units' entries nearest it; unset or
/// unknown, the first skin's.
pub fn skin_entries(name: Option<&str>) -> (Index, Index) {
    match (SKINS.iter().position(|(t, ..)| Some(*t) == name), CARD_SKINS.iter().find(|(t, ..)| Some(*t) == name)) {
        (Some(i), _) => skin_index(i),
        (None, Some((_, main, shade))) => (crate::unit_art::nearest_entry(*main), crate::unit_art::nearest_entry(*shade)),
        (None, None) => skin_index(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blue_light_reaches_cyan_without_changing_the_team_band() {
        let blue = TEAM[team_of(Some("blue"))].1;
        let glow = team_glow(blue).unwrap();
        assert_eq!(glow[3], [0x22, 0xfc, 0xfc]);
        assert_eq!(glow[5], [0xe0, 0xff, 0xfe]);
        assert_eq!(shade(blue, 1.0, 1.7), blue);
    }

    #[test]
    fn a_color_is_shaded_as_the_sprite_was_drawn() {
        let jade = SKINS[6].1;
        // At the part's mean, the color itself; half as bright, half the color.
        assert_eq!(shade(jade, 1.0, 1.3), jade);
        assert_eq!(shade(jade, 0.5, 1.3), [36, 84, 60]);
        // The lightest goes 0.7 of the way to white; nothing goes past it.
        assert_eq!(shade(jade, 1.3, 1.3), [200, 229, 215]);
        assert_eq!(shade(jade, 1.6, 1.3), shade(jade, 1.3, 1.3));
        assert_eq!(skin_rgb(Some("jade")), Some(jade));
        assert_eq!(skin_rgb(None), None);
        assert_eq!(skin_rgb(Some("plaid")), None);
    }
}
