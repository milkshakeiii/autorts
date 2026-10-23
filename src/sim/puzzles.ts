import { PuzzleMap, PreplacedTile } from './types';

export const PUZZLE_MAPS: PuzzleMap[] = [
  {
    id: 'twin-veins',
    name: '1. Twin Veins (Balanced)',
    description: 'Two Ore Nodes in the top-left and bottom-left feed toward a single central-right Output Chute guarded by two rocks.',
    startingCoins: 18,
    tiles: [
      { x: 1, y: 1, building: 'ore_node' },
      { x: 1, y: 5, building: 'ore_node' },
      { x: 6, y: 3, building: 'output_chute' },
      { x: 4, y: 2, building: 'rock' },
      { x: 4, y: 5, building: 'rock' },
    ],
  },
  {
    id: 'canyon-wall',
    name: '2. The Ridge (Catapult / Beam Puzzle)',
    description: 'A rocky ridge divides the 8×8 board between the Ore Nodes and the Output Chute, with narrow passes at the top and bottom.',
    startingCoins: 20,
    tiles: [
      { x: 1, y: 2, building: 'ore_node' },
      { x: 1, y: 6, building: 'ore_node' },
      { x: 6, y: 4, building: 'output_chute' },
      { x: 3, y: 2, building: 'rock' },
      { x: 3, y: 3, building: 'rock' },
      { x: 3, y: 4, building: 'rock' },
      { x: 3, y: 5, building: 'rock' },
    ],
  },
  {
    id: 'center-heart',
    name: '3. Heart of the Factory',
    description: 'The Output Chute sits right in the center (4,3) surrounded by three corner Ore Nodes — four sides of the Chute are open for high-throughput feeding!',
    startingCoins: 18,
    tiles: [
      { x: 1, y: 1, building: 'ore_node' },
      { x: 6, y: 1, building: 'ore_node' },
      { x: 1, y: 6, building: 'ore_node' },
      { x: 4, y: 3, building: 'output_chute' },
      { x: 3, y: 5, building: 'rock' },
      { x: 5, y: 5, building: 'rock' },
    ],
  },
  {
    id: 'dual-chutes',
    name: '4. Dual Chutes (Split Operations)',
    description: 'Two Ore Nodes and two Output Chutes on opposite diagonals. Short rushes are easy, or link both veins together for combo recipes!',
    startingCoins: 18,
    tiles: [
      { x: 1, y: 1, building: 'ore_node' },
      { x: 6, y: 6, building: 'ore_node' },
      { x: 6, y: 2, building: 'output_chute' },
      { x: 2, y: 6, building: 'output_chute' },
      { x: 3, y: 3, building: 'rock' },
      { x: 4, y: 4, building: 'rock' },
    ],
  },
];

export function generateRandomPuzzle(seed: number = Date.now()): PuzzleMap {
  let s = seed % 2147483647;
  if (s <= 0) s += 2147483646;
  const nextRand = () => {
    s = (s * 16807) % 2147483647;
    return (s - 1) / 2147483646;
  };

  const used = new Set<string>();
  const tiles: PreplacedTile[] = [];

  const claim = (x: number, y: number, building: PreplacedTile['building']) => {
    const key = `${x},${y}`;
    if (used.has(key)) return false;
    used.add(key);
    tiles.push({ x, y, building });
    return true;
  };

  // Place 1 Output Chute in right/center area (x=4..6, y=2..5)
  const chuteX = 4 + Math.floor(nextRand() * 3);
  const chuteY = 2 + Math.floor(nextRand() * 4);
  claim(chuteX, chuteY, 'output_chute');

  // Place 2 Ore Nodes in left/outer area (x=1..2, y=1..6) with spacing
  let ores = 0;
  let attempts = 0;
  while (ores < 2 && attempts < 40) {
    attempts++;
    const ox = 1 + Math.floor(nextRand() * 2);
    const oy = 1 + Math.floor(nextRand() * 6);
    if (Math.abs(ox - chuteX) + Math.abs(oy - chuteY) >= 3) {
      if (claim(ox, oy, 'ore_node')) ores++;
    }
  }

  // Place 3 Rocks that don't completely trap any Ore Node or Chute
  let rocks = 0;
  attempts = 0;
  while (rocks < 3 && attempts < 50) {
    attempts++;
    const rx = 2 + Math.floor(nextRand() * 4);
    const ry = 1 + Math.floor(nextRand() * 6);
    // Keep at least distance 2 from chute/ore so we never brick a node
    const tooClose = tiles.some((t) => Math.abs(t.x - rx) + Math.abs(t.y - ry) <= 1);
    if (!tooClose && claim(rx, ry, 'rock')) {
      rocks++;
    }
  }

  return {
    id: `random-${seed}`,
    name: `5. Random Puzzle (#${String(seed).slice(-4)})`,
    description: 'Procedurally generated 8×8 puzzle board — identical for both players.',
    startingCoins: 18,
    tiles,
  };
}
