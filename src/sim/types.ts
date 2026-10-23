export type HeroId = 'archimedes' | 'alchemist' | 'wizard' | 'robot' | 'hacker';

export type Direction = 0 | 1 | 2 | 3; // 0: Up (y-1), 1: Right (x+1), 2: Down (y+1), 3: Left (x-1)

export const DIR_NAMES: Record<Direction, string> = {
  0: 'Up ▲',
  1: 'Right ▶',
  2: 'Down ▼',
  3: 'Left ◀',
};

export const DIR_ARROWS: Record<Direction, string> = {
  0: '▲',
  1: '▶',
  2: '▼',
  3: '◀',
};

export function dirOffset(dir: Direction): { dx: number; dy: number } {
  switch (dir) {
    case 0:
      return { dx: 0, dy: -1 };
    case 1:
      return { dx: 1, dy: 0 };
    case 2:
      return { dx: 0, dy: 1 };
    case 3:
      return { dx: -1, dy: 0 };
  }
}

export function rotateCW(dir: Direction): Direction {
  return ((dir + 1) % 4) as Direction;
}

export type BaseBuildingKind = 'empty' | 'ore_node' | 'output_chute' | 'rock';

export type HeroBuildingSlot = 1 | 2 | 3 | 4 | 5;

export type BuildingKind =
  | BaseBuildingKind
  // Archimedes
  | 'arch_aqueduct'
  | 'arch_catapult'
  | 'arch_mint'
  | 'arch_phalanx'
  | 'arch_ballista'
  // Alchemist
  | 'alch_pipe'
  | 'alch_alembic'
  | 'alch_furnace'
  | 'alch_elixir'
  | 'alch_crucible'
  // Wizard
  | 'wiz_prism'
  | 'wiz_nexus'
  | 'wiz_sanctum'
  | 'wiz_ward'
  | 'wiz_circle'
  // Robot
  | 'rob_belt'
  | 'rob_splitter'
  | 'rob_stamp'
  | 'rob_plater'
  | 'rob_welder'
  // Hacker
  | 'hack_bus'
  | 'hack_duplicator'
  | 'hack_tap'
  | 'hack_firewall'
  | 'hack_compiler';

export type ItemCategory = 'raw_ore' | 'chassis' | 'coin_item' | 'defender_item' | 'attacker_item';

export type CombatTrait =
  | 'standard'
  | 'momentum_boulder'
  | 'regen_slime'
  | 'acid_anti_shield'
  | 'aoe_bomb'
  | 'ranged_zap'
  | 'stealth_trojan'
  | 'bounty_firewall';

export interface FactoryItem {
  id: number;
  category: ItemCategory;
  name: string;
  icon: string;
  // Archimedes: 0..3 straight-line momentum
  momentum: number;
  // Alchemist: 1=Lead, 2=Mercury, 3=Gold
  tier: number;
  // Wizard: 0..8 empty-tile arcane beam charge
  charge: number;
  // Robot: modular chassis counters
  blades: number;
  armor: number;
  // Final combat or economy stats when entering OutputChute
  coinValue: number;
  unitHp: number;
  unitSpeed: number;
  trait: CombatTrait;
  spawnCount?: number;
  // For smooth visual interpolation between grid tiles
  fromX?: number;
  fromY?: number;
  moveLerp?: number; // 0..1
}

export interface GridCell {
  x: number;
  y: number;
  building: BuildingKind;
  rotation: Direction;
  heldItem: FactoryItem | null;
  secondaryItem: FactoryItem | null; // For 2-input combiners (Crucible, Arcane Nexus)
  progress: number;
  maxProgress: number;
  counter: number;
}

export interface AirborneVisual {
  fromX: number;
  fromY: number;
  toX: number;
  toY: number;
  kind: 'catapult_arc' | 'leyline_beam' | 'zap_bolt';
  color: string;
  icon?: string;
  ttl: number;
  maxTtl: number;
}

export interface PopupEffect {
  id: number;
  gridX?: number;
  gridY?: number;
  lanePos?: number; // If defined, renders over the battle lane instead of the grid
  text: string;
  color: string;
  ttl: number;
  maxTtl: number;
}

export interface LaneUnit {
  id: number;
  ownerId: 0 | 1;
  isDefender: boolean; // true: moves 1.0 -> 0.0 and holds at front; false: moves 0.0 -> 1.0 attacking
  name: string;
  icon: string;
  hp: number;
  maxHp: number;
  speed: number; // lane fraction per second
  position: number; // 0.0 (front line) to 1.0 (player base core)
  trait: CombatTrait;
  stealthed: boolean; // Hacker zero-day trojan: phases through first defender
  zapCooldown: number; // Wizard ranged zap timer
  hitFlash: number; // Visual flash when taking damage
}

export interface BuildingDef {
  kind: BuildingKind;
  slot: HeroBuildingSlot;
  name: string;
  shortCode: string;
  icon: string;
  recipeHint: string;
  cost: number;
  color: string;
  description: string;
}

export interface HeroDef {
  id: HeroId;
  name: string;
  avatar: string;
  title: string;
  accentColor: string;
  passiveSummary: string;
  howToPlay: string;
  buildings: [BuildingDef, BuildingDef, BuildingDef, BuildingDef, BuildingDef];
}

export interface PreplacedTile {
  x: number;
  y: number;
  building: BaseBuildingKind;
  rotation?: Direction;
}

export interface PuzzleMap {
  id: string;
  name: string;
  description: string;
  startingCoins: number;
  tiles: PreplacedTile[];
}

export interface PlayerState {
  id: 0 | 1;
  hero: HeroId;
  coins: number;
  coreHp: number;
  maxCoreHp: number;
  grid: GridCell[][]; // [y][x], 8x8
  laneUnits: LaneUnit[]; // Units currently in THIS player's defensive lane (0.0 front -> 1.0 core)
  airborneVisuals: AirborneVisual[];
  popups: PopupEffect[];
  stats: {
    coinsEarned: number;
    defendersSpawned: number;
    attackersSent: number;
  };
}

export interface GameState {
  width: number;
  height: number;
  tick: number;
  elapsedSeconds: number;
  winner: 0 | 1 | null;
  puzzle: PuzzleMap;
  players: [PlayerState, PlayerState];
  nextEntityId: number;
}
