//! Maps: a grid of tiles read from a text file, one character per tile.
//!
//! The legend is the one in `maps/README.md`.

use std::fmt;

/// The side of a square tile, in world pixels.
pub const TILE_PX: i32 = 32;

/// What one tile of the map is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    /// Low ground.
    Low,
    /// High ground.
    High,
    /// A cliff between low and high ground. Only climbers and fliers cross it.
    Cliff,
    /// A walkable slope between low and high ground.
    Ramp,
    /// Water. Only swimmers and fliers cross it.
    Water,
    /// A matter patch.
    Matter,
    /// Part of an energy node.
    Energy,
    /// Part of a player's starting main building (player 1 or 2).
    Start(u8),
    /// Part of an expansion's base spot.
    Base,
}

impl Tile {
    /// The tile a map file's character stands for.
    pub fn from_char(c: char) -> Option<Tile> {
        Some(match c {
            '.' => Tile::Low,
            '\'' => Tile::High,
            '#' => Tile::Cliff,
            '/' => Tile::Ramp,
            '~' => Tile::Water,
            'M' => Tile::Matter,
            'E' => Tile::Energy,
            '1' => Tile::Start(1),
            '2' => Tile::Start(2),
            'B' => Tile::Base,
            _ => return None,
        })
    }

    /// The character a map file uses for this tile.
    pub fn to_char(self) -> char {
        match self {
            Tile::Low => '.',
            Tile::High => '\'',
            Tile::Cliff => '#',
            Tile::Ramp => '/',
            Tile::Water => '~',
            Tile::Matter => 'M',
            Tile::Energy => 'E',
            Tile::Start(1) => '1',
            Tile::Start(_) => '2',
            Tile::Base => 'B',
        }
    }
}

/// Why a map file couldn't be read.
#[derive(Debug, PartialEq, Eq)]
pub enum MapError {
    Empty,
    /// A row whose length differs from the first row's.
    RaggedRow { row: usize, expected: usize, found: usize },
    /// A character that isn't in the legend.
    UnknownChar { row: usize, col: usize, c: char },
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MapError::Empty => write!(f, "the map has no rows"),
            MapError::RaggedRow { row, expected, found } => {
                write!(f, "row {row} has {found} tiles, but the first row has {expected}")
            }
            MapError::UnknownChar { row, col, c } => {
                write!(f, "unknown character {c:?} at row {row}, column {col}")
            }
        }
    }
}

impl std::error::Error for MapError {}

/// A map: a width × height grid of tiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    width: usize,
    height: usize,
    tiles: Vec<Tile>,
}

impl Map {
    /// Reads a map from its text: one line per row of tiles.
    pub fn parse(text: &str) -> Result<Map, MapError> {
        let rows: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty()).collect();
        let Some(first) = rows.first() else { return Err(MapError::Empty) };
        let width = first.chars().count();
        let mut tiles = Vec::with_capacity(width * rows.len());
        for (row, line) in rows.iter().enumerate() {
            let found = line.chars().count();
            if found != width {
                return Err(MapError::RaggedRow { row, expected: width, found });
            }
            for (col, c) in line.chars().enumerate() {
                tiles.push(Tile::from_char(c).ok_or(MapError::UnknownChar { row, col, c })?);
            }
        }
        Ok(Map { width, height: rows.len(), tiles })
    }

    /// Width in tiles.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Height in tiles.
    pub fn height(&self) -> usize {
        self.height
    }

    /// The tile at column `x`, row `y`.
    pub fn tile(&self, x: usize, y: usize) -> Tile {
        self.tiles[y * self.width + x]
    }

    /// Changes the tile at column `x`, row `y`.
    pub fn set(&mut self, x: usize, y: usize, tile: Tile) {
        self.tiles[y * self.width + x] = tile;
    }

    /// Width in world pixels.
    pub fn width_px(&self) -> i32 {
        self.width as i32 * TILE_PX
    }

    /// Height in world pixels.
    pub fn height_px(&self) -> i32 {
        self.height as i32 * TILE_PX
    }

    /// How many tiles of a kind the map has.
    pub fn count(&self, tile: Tile) -> usize {
        self.tiles.iter().filter(|&&t| t == tile).count()
    }

    /// How the map is its own image, one player's side the other's: whether a
    /// place's twin is across the map west to east, and whether north to
    /// south. Mirrored west to east is `(true, false)`, and turned half way
    /// round is both. It's whichever of the three leaves the fewest tiles
    /// unlike their twins (on a map turned half way round a few always are:
    /// a cliff that faces north has no row of rock, and its twin has).
    pub fn image(&self) -> (bool, bool) {
        let unlike = |west_east: bool, north_south: bool| {
            let mut n = 0usize;
            for y in 0..self.height {
                for x in 0..self.width {
                    let twin = self.tile(if west_east { self.width - 1 - x } else { x }, if north_south { self.height - 1 - y } else { y });
                    let twin = match twin {
                        Tile::Start(1) => Tile::Start(2),
                        Tile::Start(_) => Tile::Start(1),
                        t => t,
                    };
                    n += (self.tile(x, y) != twin) as usize;
                }
            }
            n
        };
        [(true, false), (true, true), (false, true)].into_iter().min_by_key(|&(a, b)| unlike(a, b)).unwrap()
    }
}

/// The demo map, `maps/demo.txt`, built into the program.
pub const DEMO_MAP: &str = include_str!("../../../maps/demo.txt");

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Map {
        Map::parse(DEMO_MAP).expect("the demo map parses")
    }

    #[test]
    fn demo_map_has_the_expected_size_and_contents() {
        let m = demo();
        assert_eq!((m.width(), m.height()), (96, 96));
        assert_eq!(m.count(Tile::Matter), 62);
        assert_eq!(m.count(Tile::Energy), 24 * 4, "24 energy nodes of 2x2 tiles");
        assert_eq!(m.count(Tile::Start(1)), 12, "a 4x3 main building");
        assert_eq!(m.count(Tile::Start(2)), 12);
        assert_eq!((m.width_px(), m.height_px()), (3072, 3072));
    }

    /// The demo map has half-turn symmetry, except that a cliff facing north has no
    /// row of its own (Henry, 2026-12-05): its twin, facing south, keeps its cliff
    /// row, and the north-facing one has low ground there, with a wall behind.
    #[test]
    fn demo_map_has_half_turn_symmetry() {
        let m = demo();
        let mut north_faces = 0;
        for y in 0..m.height() {
            for x in 0..m.width() {
                let a = m.tile(x, y);
                let b = m.tile(m.width() - 1 - x, m.height() - 1 - y);
                let b = match b {
                    Tile::Start(1) => Tile::Start(2),
                    Tile::Start(_) => Tile::Start(1),
                    t => t,
                };
                let north_face = |t: Tile, x: usize, y: usize| t == Tile::Low && y + 1 < m.height() && m.tile(x, y + 1) == Tile::High;
                if a != b && ((north_face(a, x, y) && b == Tile::Cliff) || (a == Tile::Cliff && north_face(b, m.width() - 1 - x, m.height() - 1 - y))) {
                    north_faces += 1;
                    continue;
                }
                assert_eq!(a, b, "tile ({x}, {y}) doesn't match its twin");
            }
        }
        // 44 north-facing tiles, and their 44 twins.
        assert_eq!(north_faces, 88);
    }

    #[test]
    fn text_round_trips() {
        let m = demo();
        let text: String = (0..m.height())
            .map(|y| (0..m.width()).map(|x| m.tile(x, y).to_char()).collect::<String>() + "\n")
            .collect();
        assert_eq!(Map::parse(&text).unwrap(), m);
    }

    #[test]
    fn bad_maps_are_refused() {
        assert_eq!(Map::parse(""), Err(MapError::Empty));
        assert_eq!(Map::parse("..\n.\n"), Err(MapError::RaggedRow { row: 1, expected: 2, found: 1 }));
        assert_eq!(Map::parse("..\n.x\n"), Err(MapError::UnknownChar { row: 1, col: 1, c: 'x' }));
    }
}
