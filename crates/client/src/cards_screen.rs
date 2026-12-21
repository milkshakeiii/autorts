//! The card table: sheets of cards to look at.
//!
//! Henry, 2026-12-19: "Let's start this with a test mode where it just presents with a series
//! of choices at the same rarity (choose a rare, choose 2 uncommons, 3 commons, repeat twice,
//! battle). Then once we get the cards looking right we'll figure out how to put them in a
//! real game mode." So far this is only the looking: named cards side by side, and every
//! palette on a few creatures, for `--cards` to show. The draft comes once the cards look
//! right.

use autorts_sim::cards::{self, Card, Rarity};
use autorts_sim::data::Unit;

use crate::card::{self, CARD_H, CARD_W};
use crate::colors;
use crate::font::{text_scaled, text_width};
use crate::palette::{self, Palette};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::unit_art;

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;

pub enum Sheet {
    /// Cards side by side.
    Cards(Vec<(Card, Unit)>),
    /// Every palette (or those named): its adjective, its trait, its two colours, and a few
    /// creatures in it.
    Palettes(Option<Vec<String>>),
}

pub struct CardTable {
    pub sheet: Sheet,
    /// The team colour, by its place in `colors::TEAM`.
    pub team: usize,
}

impl CardTable {
    /// A sheet by what `--cards` names: `palettes`, some of them (`palettes:wild,lost`), or
    /// cards as `creature:palette:rarity` with commas between (`toad:wild:common,raptor:fiery:rare`).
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
            let [creature, palette, rarity] = bits[..] else { return Err(format!("{part}: a card is creature:palette:rarity")) };
            let rarity = Rarity::ALL.into_iter().find(|r| r.word() == rarity).ok_or_else(|| format!("{part}: a rarity is common, uncommon or rare"))?;
            let card = Card::new(creature, palette, rarity);
            let unit = cards::cards().unit(&card)?;
            out.push((card, unit));
        }
        Ok(CardTable { sheet: Sheet::Cards(out), team: 1 })
    }

    pub fn palette(&self) -> Palette {
        card::palette(self.team)
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::ED_CANVAS);
        match &self.sheet {
            Sheet::Cards(list) => {
                let n = list.len().max(1) as i32;
                let gap = ((W - n * CARD_W) / (n + 1)).clamp(4, 40);
                let left = (W - n * CARD_W - (n - 1) * gap) / 2;
                for (k, (c, u)) in list.iter().enumerate() {
                    card::draw(fb, left + k as i32 * (CARD_W + gap), (H - CARD_H) / 2, c, u);
                }
            }
            Sheet::Palettes(ids) => self.draw_palettes(fb, ids.as_deref()),
        }
    }

    fn draw_palettes(&self, fb: &mut Framebuffer, ids: Option<&[String]>) {
        let all = cards::cards();
        let shown: Vec<&cards::Palette> = match ids {
            Some(ids) => ids.iter().filter_map(|id| all.palette(id)).collect(),
            None => all.palettes.iter().collect(),
        };
        let n = shown.len().max(1) as i32;
        let col = W / n;
        // A small, a middling, a flying and a big creature.
        const SHOWN: [(&str, bool, i32); 4] = [("toad", false, 2), ("raptor", false, 2), ("treefrog_air", true, 2), ("beetle2", false, 1)];
        for (k, p) in shown.into_iter().enumerate() {
            let x = k as i32 * col;
            let mid = x + col / 2;
            let (main, shade) = colors::skin_entries(p.skin.as_deref());
            let name = p.name.to_uppercase();
            text_scaled(fb, mid - text_width(&name), 16, &name, palette::WHITE, 2);
            // Its two colours: main colour 1 and 2.
            let second = colors::skin_entries(p.skin2.as_deref()).0;
            fb.fill_rect(mid - 26, 40, 24, 12, main);
            fb.fill_rect(mid + 2, 40, 24, 12, if p.skin2.is_some() { second } else { main });
            fb.rect_outline(mid - 26, 40, 24, 12, shade);
            fb.rect_outline(mid + 2, 40, 24, 12, shade);
            // Its trait, or where that's wider than its column, the number alone.
            let fits = |l: &String| 15 + card::marked_text(None, 0, 0, l, palette::WHITE, [palette::TEXT_DIM, card::INK]) <= col - 4;
            if let Some(line) = card::trait_line(p).filter(fits).or_else(|| card::trait_number(p)) {
                let w = 15 + card::marked_text(None, 0, 0, &line, palette::WHITE, [palette::TEXT_DIM, card::INK]);
                card::symbol(fb, mid - w / 2, 62, card::trait_symbol(&p.gives), [card::over_colour(p, (main, shade)), shade, palette::WHITE]);
                card::marked_text(Some(fb), mid - w / 2 + 15, 64, &line, palette::WHITE, [palette::TEXT_DIM, card::INK]);
            }
            let table = unit_art::skin_table(colors::skin_rgb(p.skin.as_deref()), colors::skin_rgb(p.skin2.as_deref()));
            for (row, (sprite, flies, scale)) in SHOWN.iter().enumerate() {
                if let Some(f) = card::portrait(sprite, *flies) {
                    card::blit(fb, f, &table, (mid, 140 + row as i32 * 110), *scale, (x, 80, x + col, H));
                }
            }
        }
    }
}
