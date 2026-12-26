//! The card table: sheets of cards to look at, for working on them. It's part of no mode; the
//! card draft's own screens are in `draft.rs`.
//!
//! Henry, 2026-12-19: "Let's start this with a test mode where it just presents with a series
//! of choices at the same rarity (choose a rare, choose 2 uncommons, 3 commons, repeat twice,
//! battle). Then once we get the cards looking right we'll figure out how to put them in a
//! real game mode." This is the looking: named cards side by side, and every palette on a few
//! creatures, for `--cards` to show.

use std::sync::Arc;

use autorts_sim::cards::{self, Card, Deck, Pick, Rarity, Study};

use crate::card::{self, CARD_H, CARD_W, Held};
use crate::colors;
use crate::font::{text_scaled, text_width};
use crate::palette::{self, Palette};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::unit_art::{Colours, Shown, skins_of};

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;

pub enum Sheet {
    /// Cards side by side.
    Cards(Vec<Held>),
    /// Every palette (or those named): its adjective, its trait, its two colours, and a few
    /// creatures in it.
    Palettes(Option<Vec<String>>),
}

pub struct CardTable {
    pub sheet: Sheet,
    /// The team colour, by its place in `colors::TEAM`.
    pub team: usize,
}

/// A creature on the sheet of palettes: its sprite, whether it's flying, and its scale.
type Model = (&'static str, bool, i32);

/// The sheet of palettes: those named or all, the creatures shown in each, and how many rows
/// they take.
fn laid_out(ids: Option<&[String]>) -> (Vec<&'static cards::Palette>, &'static [Model], usize) {
    let all = cards::cards();
    let shown: Vec<&cards::Palette> = match ids {
        Some(ids) => ids.iter().filter_map(|id| all.palette(id)).collect(),
        None => all.palettes.iter().collect(),
    };
    // A small, a middling, a flying and a big creature; two of them where the palettes take
    // two rows, eight a row.
    const MODELS: [Model; 4] = [("toad", false, 2), ("raptor", false, 2), ("treefrog_air", true, 2), ("beetle2", false, 1)];
    let rows = if shown.len() > 10 { shown.len().div_ceil(8) } else { 1 };
    (shown, &MODELS[if rows > 1 { 1..3 } else { 0..4 }], rows)
}

impl CardTable {
    /// A sheet by what `--cards` names: `palettes`, some of them (`palettes:wild,lost`), or
    /// cards as `creature:palette:rarity` with commas between (`toad:wild:common,raptor:fiery:rare`),
    /// and research cards as `who:research` (`fiery:fury,dinosaurs:family_haste,everyone:war_drums`).
    pub fn named(what: &str) -> Result<CardTable, String> {
        if what == "palettes" {
            return Ok(CardTable { sheet: Sheet::Palettes(None), team: 1 });
        }
        if let Some(ids) = what.strip_prefix("palettes:") {
            let ids: Vec<String> = ids.split(',').map(String::from).collect();
            if let Some(id) = ids.iter().find(|id| cards::cards().palette(id).is_none()) {
                return Err(format!("{id}: no such palette"));
            }
            return Ok(CardTable { sheet: Sheet::Palettes(Some(ids)), team: 1 });
        }
        let mut out = Vec::new();
        for part in what.split(',') {
            let bits: Vec<&str> = part.split(':').collect();
            if let [who, kind] = bits[..] {
                let s = Study::new(kind, who).ok_or_else(|| format!("{part}: no such research card"))?;
                out.push(Held::Research(s));
                continue;
            }
            let [creature, palette, rarity] = bits[..] else { return Err(format!("{part}: a card is creature:palette:rarity")) };
            let rarity = Rarity::ALL.into_iter().find(|r| r.word() == rarity).ok_or_else(|| format!("{part}: a rarity is common, uncommon or rare"))?;
            let card = Card::new(creature, palette, rarity);
            let unit = cards::cards().unit(&card)?;
            out.push(Held::Unit(card, unit));
        }
        Ok(CardTable { sheet: Sheet::Cards(out), team: 1 })
    }

    pub fn palette(&self) -> Palette {
        card::palette(self.team, &self.colours())
    }

    /// The colours for the creatures the sheet shows.
    fn colours(&self) -> Arc<Colours> {
        let mut shown = Shown::default();
        match &self.sheet {
            Sheet::Cards(list) => {
                for f in list.iter().filter_map(|c| c.face(&Deck::default())) {
                    f.show(&mut shown);
                }
            }
            Sheet::Palettes(ids) => {
                let (palettes, creatures, _) = laid_out(ids.as_deref());
                for p in palettes {
                    for (sprite, ..) in creatures {
                        shown.form(sprite, skins_of(p.skin.as_deref(), p.skin2.as_deref()));
                    }
                }
            }
        }
        Colours::of(&shown)
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::ED_CANVAS);
        let colours = self.colours();
        match &self.sheet {
            Sheet::Cards(list) => {
                let n = list.len().max(1) as i32;
                let gap = ((W - n * CARD_W) / (n + 1)).clamp(4, 40);
                let left = (W - n * CARD_W - (n - 1) * gap) / 2;
                // (The research cards among them count the unit cards shown as their deck.)
                let shown: Vec<Pick> = list.iter().map(Held::card).collect();
                let deck = Deck { cards: shown, ..Deck::default() };
                for (k, c) in list.iter().enumerate() {
                    if let Some(f) = c.face(&deck) {
                        card::draw_face(fb, &colours, left + k as i32 * (CARD_W + gap), (H - CARD_H) / 2, &f);
                    }
                }
            }
            Sheet::Palettes(ids) => self.draw_palettes(fb, &colours, ids.as_deref()),
        }
    }

    fn draw_palettes(&self, fb: &mut Framebuffer, colours: &Colours, ids: Option<&[String]>) {
        let (shown, creatures, rows) = laid_out(ids);
        let (n, high) = (shown.len().div_ceil(rows).max(1), H / rows as i32);
        let col = W / n as i32;
        for (k, p) in shown.into_iter().enumerate() {
            let (x, top) = ((k % n) as i32 * col, (k / n) as i32 * high);
            let mid = x + col / 2;
            let (main, shade) = colors::skin_entries(p.skin.as_deref());
            let name = p.name.to_uppercase();
            text_scaled(fb, mid - text_width(&name), top + 16, &name, palette::WHITE, 2);
            // Its two colours: main colour 1 and 2.
            let second = colors::skin_entries(p.skin2.as_deref()).0;
            fb.fill_rect(mid - 26, top + 40, 24, 12, main);
            fb.fill_rect(mid + 2, top + 40, 24, 12, if p.skin2.is_some() { second } else { main });
            fb.rect_outline(mid - 26, top + 40, 24, 12, shade);
            fb.rect_outline(mid + 2, top + 40, 24, 12, shade);
            // Its trait, or where that's wider than its column, the number alone.
            let width = |l: &str| 15 + card::marked_text(None, 0, 0, l, palette::WHITE, [palette::TEXT_DIM, card::INK]);
            if let Some(line) = card::trait_line(p, None).filter(|l| width(l) <= col - 4).or_else(|| card::trait_number(p, None)) {
                let w = width(&line);
                card::symbol(fb, mid - w / 2, top + 62, card::trait_symbol(&p.gives), [card::over_colour(p, (main, shade)), shade, palette::WHITE]);
                card::marked_text(Some(fb), mid - w / 2 + 15, top + 64, &line, palette::WHITE, [palette::TEXT_DIM, card::INK]);
            }
            let skins = skins_of(p.skin.as_deref(), p.skin2.as_deref());
            for (row, (sprite, flies, scale)) in creatures.iter().enumerate() {
                if let Some(f) = card::portrait(sprite, *flies) {
                    let at = if rows > 1 { 122 + row as i32 * 92 } else { 140 + row as i32 * 110 };
                    card::blit(fb, f, &colours.form(sprite, skins), (mid, top + at), *scale, (x, top + 80, x + col, top + high));
                }
            }
        }
    }
}
