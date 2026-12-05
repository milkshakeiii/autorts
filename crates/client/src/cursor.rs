//! The mouse pointer: a pixel-art arrow, shown as the system's hardware cursor so it
//! tracks the hand smoothly while the game itself draws at 24 frames a second.

use crate::palette::{self, Palette};

/// The arrow, row by row: `X` is outline, `o` is fill, a space is transparent.
const ARROW: [&str; 16] = [
    "X          ",
    "XX         ",
    "XoX        ",
    "XooX       ",
    "XoooX      ",
    "XooooX     ",
    "XoooooX    ",
    "XooooooX   ",
    "XoooooooX  ",
    "XooooooooX ",
    "XoooooXXXXX",
    "XooXooX    ",
    "XoX XooX   ",
    "XX  XooX   ",
    "X    XooX  ",
    "     XXX   ",
];

/// The arrow at scale `n`, as RGBA bytes, with its width and height. The hotspot is
/// the top-left pixel.
pub fn arrow_rgba(n: usize, pal: &Palette) -> (Vec<u8>, usize, usize) {
    let h = ARROW.len();
    let w = ARROW[0].len();
    let (ow, oh) = (w * n, h * n);
    let mut out = vec![0u8; ow * oh * 4];
    for (y, row) in ARROW.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let rgb = match c {
                'X' => pal.rgb(palette::CURSOR_OUTLINE),
                'o' => pal.rgb(palette::WHITE),
                _ => continue,
            };
            for dy in 0..n {
                for dx in 0..n {
                    let i = ((y * n + dy) * ow + x * n + dx) * 4;
                    out[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                }
            }
        }
    }
    (out, ow, oh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_rows_are_even_and_alpha_is_all_or_nothing() {
        assert!(ARROW.iter().all(|r| r.len() == ARROW[0].len()));
        let (px, w, h) = arrow_rgba(3, &Palette::debug());
        assert_eq!((w, h), (33, 48));
        assert!(px.chunks(4).all(|p| p[3] == 0 || p[3] == 255));
    }
}
