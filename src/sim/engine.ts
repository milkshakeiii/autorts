import { getBuildingDef, HEROES, isPlayerRemovable } from './heroes';
import {
  BuildingKind,
  Direction,
  dirOffset,
  FactoryItem,
  GameState,
  GridCell,
  HeroId,
  LaneUnit,
  PlayerState,
  PuzzleMap,
  rotateCW,
} from './types';

export const TICK_INTERVAL_SEC = 0.42; // Readable, juicy tick rhythm

export function createGameState(
  puzzle: PuzzleMap,
  p1Hero: HeroId = 'archimedes',
  p2Hero: HeroId = 'alchemist'
): GameState {
  return {
    width: 8,
    height: 8,
    tick: 0,
    elapsedSeconds: 0,
    winner: null,
    puzzle,
    players: [
      createPlayerState(0, p1Hero, puzzle),
      createPlayerState(1, p2Hero, puzzle),
    ],
    nextEntityId: 1,
  };
}

function createPlayerState(id: 0 | 1, hero: HeroId, puzzle: PuzzleMap): PlayerState {
  const grid: GridCell[][] = [];
  for (let y = 0; y < 8; y++) {
    const row: GridCell[] = [];
    for (let x = 0; x < 8; x++) {
      row.push({
        x,
        y,
        building: 'empty',
        rotation: 1, // Right
        heldItem: null,
        secondaryItem: null,
        progress: 0,
        maxProgress: 2,
        counter: 0,
      });
    }
    grid.push(row);
  }

  for (const t of puzzle.tiles) {
    if (t.x >= 0 && t.x < 8 && t.y >= 0 && t.y < 8) {
      grid[t.y][t.x].building = t.building;
      grid[t.y][t.x].rotation = t.rotation ?? 1;
    }
  }

  return {
    id,
    hero,
    coins: puzzle.startingCoins,
    coreHp: 10,
    maxCoreHp: 10,
    grid,
    laneUnits: [],
    airborneVisuals: [],
    popups: [],
    stats: {
      coinsEarned: 0,
      defendersSpawned: 0,
      attackersSent: 0,
    },
  };
}

export function addGridPopup(
  state: GameState,
  player: PlayerState,
  gridX: number,
  gridY: number,
  text: string,
  color: string,
  ttl = 1.15
): void {
  player.popups.push({
    id: state.nextEntityId++,
    gridX,
    gridY,
    text,
    color,
    ttl,
    maxTtl: ttl,
  });
}

export function addLanePopup(
  state: GameState,
  player: PlayerState,
  lanePos: number,
  text: string,
  color: string,
  ttl = 0.95
): void {
  player.popups.push({
    id: state.nextEntityId++,
    lanePos,
    text,
    color,
    ttl,
    maxTtl: ttl,
  });
}

export function canPlaceBuilding(
  state: GameState,
  playerId: 0 | 1,
  x: number,
  y: number,
  kind: BuildingKind
): { ok: boolean; reason?: string } {
  if (state.winner !== null) return { ok: false, reason: 'Match is over' };
  if (x < 0 || x >= state.width || y < 0 || y >= state.height) {
    return { ok: false, reason: 'Out of bounds' };
  }
  const player = state.players[playerId];
  const cell = player.grid[y][x];

  if (!isPlayerRemovable(cell.building) && cell.building !== 'empty') {
    return { ok: false, reason: 'Cannot build on preplaced tile' };
  }

  const def = getBuildingDef(kind);
  if (!def) return { ok: false, reason: 'Invalid building' };

  const refund = isPlayerRemovable(cell.building)
    ? getBuildingDef(cell.building)?.cost ?? 0
    : 0;

  if (player.coins + refund < def.cost) {
    return { ok: false, reason: `Need ${def.cost}🪙` };
  }

  return { ok: true };
}

export function getDefaultMaxProgress(kind: BuildingKind): number {
  switch (kind) {
    case 'hack_bus':
    case 'wiz_prism':
      return 1;
    case 'arch_aqueduct':
    case 'arch_catapult':
    case 'alch_pipe':
    case 'wiz_nexus':
    case 'rob_belt':
    case 'rob_splitter':
    case 'rob_stamp':
    case 'rob_plater':
    case 'rob_welder':
    case 'hack_duplicator':
      return 2;
    case 'arch_mint':
    case 'alch_alembic':
    case 'alch_crucible':
    case 'wiz_sanctum':
    case 'hack_tap':
      return 3;
    default:
      return 4;
  }
}

export function placeBuilding(
  state: GameState,
  playerId: 0 | 1,
  x: number,
  y: number,
  kind: BuildingKind,
  rotation: Direction
): boolean {
  const check = canPlaceBuilding(state, playerId, x, y, kind);
  if (!check.ok) return false;

  const player = state.players[playerId];
  const cell = player.grid[y][x];
  const def = getBuildingDef(kind)!;

  if (cell.building === kind && cell.rotation === rotation) {
    return true;
  }

  if (isPlayerRemovable(cell.building)) {
    const oldDef = getBuildingDef(cell.building);
    if (oldDef) player.coins += oldDef.cost;
  }

  player.coins -= def.cost;
  cell.building = kind;
  cell.rotation = rotation;
  cell.heldItem = null;
  cell.secondaryItem = null;
  cell.progress = 0;
  cell.maxProgress = getDefaultMaxProgress(kind);
  cell.counter = 0;
  addGridPopup(state, player, x, y, `-${def.cost}🪙`, '#94a3b8', 0.65);
  return true;
}

export function removeBuilding(
  state: GameState,
  playerId: 0 | 1,
  x: number,
  y: number
): boolean {
  if (state.winner !== null) return false;
  if (x < 0 || x >= state.width || y < 0 || y >= state.height) return false;

  const player = state.players[playerId];
  const cell = player.grid[y][x];
  if (!isPlayerRemovable(cell.building)) return false;

  const def = getBuildingDef(cell.building);
  if (def) {
    player.coins += def.cost;
    addGridPopup(state, player, x, y, `+${def.cost}🪙 Refund`, '#facc15', 0.8);
  }

  cell.building = 'empty';
  cell.heldItem = null;
  cell.secondaryItem = null;
  cell.progress = 0;
  cell.counter = 0;
  return true;
}

export function isMirroredCoordinate(
  state: GameState,
  playerId: 0 | 1,
  x: number,
  y: number
): boolean {
  const opponent = state.players[playerId === 0 ? 1 : 0];
  const oppCell = opponent.grid[y]?.[x];
  return oppCell ? isPlayerRemovable(oppCell.building) : false;
}

export function hasAdjacentFurnace(player: PlayerState, x: number, y: number): number {
  let count = 0;
  const dirs: Direction[] = [0, 1, 2, 3];
  for (const d of dirs) {
    const { dx, dy } = dirOffset(d);
    const nx = x + dx;
    const ny = y + dy;
    if (nx >= 0 && nx < 8 && ny >= 0 && ny < 8) {
      if (player.grid[ny][nx].building === 'alch_furnace') {
        count++;
      }
    }
  }
  return count;
}

export function canAcceptItem(cell: GridCell, item: FactoryItem): boolean {
  switch (cell.building) {
    case 'empty':
    case 'ore_node':
    case 'rock':
    case 'alch_furnace':
      return false;

    case 'output_chute':
      return true;

    case 'alch_crucible':
    case 'wiz_nexus':
      if (item.category !== 'raw_ore') return false;
      return cell.heldItem === null || cell.secondaryItem === null;

    case 'rob_stamp':
      if (cell.heldItem !== null) return false;
      return item.category === 'raw_ore' || item.category === 'chassis';

    case 'rob_plater':
    case 'rob_welder':
      if (cell.heldItem !== null) return false;
      return item.category === 'chassis' || item.category === 'raw_ore';

    case 'arch_mint':
    case 'arch_phalanx':
    case 'arch_ballista':
    case 'alch_alembic':
    case 'alch_elixir':
    case 'wiz_sanctum':
    case 'wiz_ward':
    case 'wiz_circle':
    case 'hack_tap':
    case 'hack_firewall':
    case 'hack_compiler':
      return cell.heldItem === null && item.category === 'raw_ore';

    default:
      return cell.heldItem === null;
  }
}

function putItemInCell(
  state: GameState,
  player: PlayerState,
  fromX: number,
  fromY: number,
  target: GridCell,
  item: FactoryItem,
  moveDirection?: Direction
): void {
  item.fromX = fromX;
  item.fromY = fromY;
  item.moveLerp = 0;

  if (target.building === 'output_chute') {
    consumeAtOutputChute(state, player, target.x, target.y, item);
    return;
  }

  // Archimedes momentum adjustment on Aqueducts
  if (target.building === 'arch_aqueduct') {
    if (moveDirection !== undefined && moveDirection === target.rotation) {
      const oldM = item.momentum;
      item.momentum = Math.min(3, item.momentum + 1);
      if (item.momentum > oldM) {
        addGridPopup(state, player, target.x, target.y, `💨M${item.momentum}`, '#38bdf8', 0.7);
      }
    } else if (moveDirection !== undefined && moveDirection !== target.rotation) {
      item.momentum = 0;
    }
  }

  // Robot: if Stamp receives an existing upgraded Chassis, immediately scrap it for Coins!
  if (target.building === 'rob_stamp' && item.category === 'chassis') {
    const payout = 1 + 2 * (item.blades + item.armor);
    player.coins += payout;
    player.stats.coinsEarned += payout;
    addGridPopup(state, player, target.x, target.y, `♻️ +${payout}🪙!`, '#facc15', 1.2);
    return;
  }

  if (
    (target.building === 'alch_crucible' || target.building === 'wiz_nexus') &&
    target.heldItem !== null &&
    target.secondaryItem === null
  ) {
    target.secondaryItem = item;
    target.progress = 0;
    addGridPopup(state, player, target.x, target.y, `2/2 Ready!`, '#c084fc', 0.8);
    return;
  }

  target.heldItem = item;
  target.progress = 0;
}

function consumeAtOutputChute(
  state: GameState,
  player: PlayerState,
  chuteX: number,
  chuteY: number,
  item: FactoryItem
): void {
  // 1. Coin items
  if (item.category === 'coin_item') {
    player.coins += item.coinValue;
    player.stats.coinsEarned += item.coinValue;
    addGridPopup(state, player, chuteX, chuteY, `+${item.coinValue}🪙!`, '#facc15', 1.25);
    return;
  }

  // Raw ore or Alchemist transmuted ore
  if (item.category === 'raw_ore') {
    if (player.hero === 'alchemist' && item.tier >= 3) {
      player.coins += 4;
      player.stats.coinsEarned += 4;
      addGridPopup(state, player, chuteX, chuteY, `✨ Gold +4🪙!`, '#facc15', 1.3);
    } else if (player.hero === 'alchemist' && item.tier === 2) {
      player.coins += 2;
      player.stats.coinsEarned += 2;
      addGridPopup(state, player, chuteX, chuteY, `🧪 Merc +2🪙`, '#e879f9', 1.15);
    } else {
      player.coins += 1;
      player.stats.coinsEarned += 1;
      addGridPopup(state, player, chuteX, chuteY, `+1🪙`, '#fde047', 1.0);
    }
    return;
  }

  // 2. Robot Modular Chassis entering Output Chute
  if (item.category === 'chassis') {
    const blades = item.blades;
    const armor = item.armor;
    if (blades === 0 && armor === 0) {
      player.coins += 1;
      player.stats.coinsEarned += 1;
      addGridPopup(state, player, chuteX, chuteY, `+1🪙 Chassis`, '#fde047', 1.0);
      return;
    }
    if (armor > blades) {
      const hp = 1.5 + 2.5 * armor + 1.5 * blades;
      addGridPopup(state, player, chuteX, chuteY, `🛡️ Shield-Bot (${hp}HP)`, '#38bdf8', 1.25);
      spawnDefender(state, player, {
        name: `Shield-Bot`,
        icon: '🤖',
        hp,
        speed: 0.24,
        trait: 'standard',
      });
    } else {
      const hp = 1.5 + 2.5 * (blades + armor);
      const speed = 0.22 + 0.04 * blades;
      addGridPopup(state, player, chuteX, chuteY, `🪚 Saw-Bot (${hp}⚔️)`, '#f87171', 1.25);
      spawnAttacker(state, player, {
        name: `Saw-Bot`,
        icon: '🪚',
        hp,
        speed,
        trait: 'standard',
      });
    }
    return;
  }

  // 3. Dedicated Defender item
  if (item.category === 'defender_item') {
    if (item.coinValue > 0) {
      player.coins += item.coinValue;
      player.stats.coinsEarned += item.coinValue;
    }
    addGridPopup(
      state,
      player,
      chuteX,
      chuteY,
      `${item.icon} +${item.unitHp}🛡️`,
      '#38bdf8',
      1.25
    );
    spawnDefender(state, player, {
      name: item.name,
      icon: item.icon,
      hp: item.unitHp,
      speed: item.unitSpeed,
      trait: item.trait,
    });
    return;
  }

  // 4. Dedicated Attacker item
  if (item.category === 'attacker_item') {
    if (item.coinValue > 0) {
      player.coins += item.coinValue;
      player.stats.coinsEarned += item.coinValue;
      addGridPopup(state, player, chuteX, chuteY, `+${item.coinValue}🪙 Bonus!`, '#facc15', 1.1);
    }
    const count = item.spawnCount ?? 1;
    addGridPopup(
      state,
      player,
      chuteX,
      chuteY,
      `${item.icon} ${count > 1 ? count + '× ' : ''}${item.unitHp}⚔️!`,
      '#f87171',
      1.25
    );
    for (let i = 0; i < count; i++) {
      spawnAttacker(state, player, {
        name: item.name,
        icon: item.icon,
        hp: item.unitHp,
        speed: item.unitSpeed,
        trait: item.trait,
      });
    }
  }
}

function spawnDefender(
  state: GameState,
  player: PlayerState,
  spec: { name: string; icon: string; hp: number; speed: number; trait: LaneUnit['trait'] }
): void {
  player.stats.defendersSpawned++;
  player.laneUnits.push({
    id: state.nextEntityId++,
    ownerId: player.id,
    isDefender: true,
    name: spec.name,
    icon: spec.icon,
    hp: spec.hp,
    maxHp: spec.hp,
    speed: spec.speed,
    position: 0.94,
    trait: spec.trait,
    stealthed: false,
    zapCooldown: 0,
    hitFlash: 0,
  });
}

function spawnAttacker(
  state: GameState,
  player: PlayerState,
  spec: { name: string; icon: string; hp: number; speed: number; trait: LaneUnit['trait'] }
): void {
  player.stats.attackersSent++;
  const opponent = state.players[player.id === 0 ? 1 : 0];
  opponent.laneUnits.push({
    id: state.nextEntityId++,
    ownerId: player.id,
    isDefender: false,
    name: spec.name,
    icon: spec.icon,
    hp: spec.hp,
    maxHp: spec.hp,
    speed: spec.speed,
    position: 0.05,
    trait: spec.trait,
    stealthed: spec.trait === 'stealth_trojan',
    zapCooldown: 0,
    hitFlash: 0,
  });
}

function createRawOre(state: GameState, hero: HeroId, x: number, y: number): FactoryItem {
  return {
    id: state.nextEntityId++,
    category: 'raw_ore',
    name:
      hero === 'alchemist'
        ? 'Lead (T1)'
        : hero === 'wizard'
          ? 'Mana Orb'
          : hero === 'hacker'
            ? 'Data Packet'
            : 'Raw Ore',
    icon:
      hero === 'alchemist'
        ? '🧪'
        : hero === 'wizard'
          ? '🔮'
          : hero === 'hacker'
            ? '💾'
            : '💎',
    momentum: 0,
    tier: 1,
    charge: 0,
    blades: 0,
    armor: 0,
    coinValue: 1,
    unitHp: 1,
    unitSpeed: 0.22,
    trait: 'standard',
    fromX: x,
    fromY: y,
    moveLerp: 0,
  };
}

function tryFireWizardBeam(
  state: GameState,
  player: PlayerState,
  fromCell: GridCell,
  item: FactoryItem,
  dir: Direction
): boolean {
  const { dx, dy } = dirOffset(dir);
  let emptyCrossed = 0;

  for (let dist = 1; dist < 8; dist++) {
    const tx = fromCell.x + dx * dist;
    const ty = fromCell.y + dy * dist;
    if (tx < 0 || tx >= 8 || ty < 0 || ty >= 8) {
      return false;
    }
    const target = player.grid[ty][tx];
    if (target.building === 'empty') {
      emptyCrossed++;
      continue;
    }
    if (target.building === 'rock') {
      return false;
    }
    if (canAcceptItem(target, item)) {
      if (emptyCrossed > 0) {
        item.charge = Math.min(8, item.charge + emptyCrossed);
        addGridPopup(state, player, tx, ty, `⚡+${emptyCrossed} Charge`, '#38bdf8', 0.8);
      }
      player.airborneVisuals.push({
        fromX: fromCell.x,
        fromY: fromCell.y,
        toX: tx,
        toY: ty,
        kind: 'leyline_beam',
        color: item.charge >= 4 ? '#f43f5e' : '#38bdf8',
        icon: item.icon,
        ttl: 0.38,
        maxTtl: 0.38,
      });
      putItemInCell(state, player, fromCell.x, fromCell.y, target, item, dir);
      return true;
    }
    return false;
  }
  return false;
}

function tryPushForward(
  state: GameState,
  player: PlayerState,
  cell: GridCell,
  item: FactoryItem,
  dir: Direction = cell.rotation
): boolean {
  if (
    cell.building === 'wiz_prism' ||
    cell.building === 'wiz_nexus' ||
    cell.building === 'wiz_sanctum' ||
    cell.building === 'wiz_ward' ||
    cell.building === 'wiz_circle'
  ) {
    return tryFireWizardBeam(state, player, cell, item, dir);
  }

  const { dx, dy } = dirOffset(dir);
  const nx = cell.x + dx;
  const ny = cell.y + dy;
  if (nx < 0 || nx >= 8 || ny < 0 || ny >= 8) return false;

  const target = player.grid[ny][nx];
  if (!canAcceptItem(target, item)) return false;

  putItemInCell(state, player, cell.x, cell.y, target, item, dir);
  return true;
}

export function stepSimulationTick(state: GameState): void {
  if (state.winner !== null) return;
  state.tick++;

  for (const player of state.players) {
    stepPlayerFactory(state, player);
  }
}

function stepPlayerFactory(state: GameState, player: PlayerState): void {
  const movedItemIds = new Set<number>();

  const allCells: GridCell[] = [];
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 8; x++) {
      allCells.push(player.grid[y][x]);
    }
  }

  // Handle Hacker passive mirror siphon on Network Taps & Catapult pulling
  for (const cell of allCells) {
    if (cell.building === 'hack_tap') {
      if (isMirroredCoordinate(state, player.id, cell.x, cell.y)) {
        cell.counter++;
        if (cell.counter >= 8) {
          cell.counter = 0;
          player.coins += 1;
          player.stats.coinsEarned += 1;
          addGridPopup(state, player, cell.x, cell.y, `📡 +1🪙 Siphon!`, '#10b981', 1.1);
        }
      }
    }

    if (cell.building === 'arch_catapult' && cell.heldItem === null) {
      const { dx, dy } = dirOffset(cell.rotation);
      const bx = cell.x - dx;
      const by = cell.y - dy;
      if (bx >= 0 && bx < 8 && by >= 0 && by < 8) {
        const backCell = player.grid[by][bx];
        if (backCell.heldItem !== null && !movedItemIds.has(backCell.heldItem.id)) {
          cell.heldItem = backCell.heldItem;
          cell.heldItem.fromX = bx;
          cell.heldItem.fromY = by;
          cell.heldItem.moveLerp = 0;
          backCell.heldItem = null;
          backCell.progress = 0;
          cell.progress = 0;
        }
      }
    }
  }

  for (const cell of allCells) {
    if (cell.building === 'empty' || cell.building === 'ore_node' || cell.building === 'rock') {
      continue;
    }

    if (cell.building === 'alch_crucible') {
      if (cell.heldItem && cell.secondaryItem) {
        const speedMult = hasAdjacentFurnace(player, cell.x, cell.y) > 0 ? 2 : 1;
        cell.progress += speedMult;
        if (cell.progress >= 3) {
          const sumTier = cell.heldItem.tier + cell.secondaryItem.tier;
          const product = createCrucibleProduct(state, sumTier, cell.x, cell.y);
          if (tryPushForward(state, player, cell, product)) {
            addGridPopup(state, player, cell.x, cell.y, `🔮 Brewed T${sumTier}!`, '#ec4899', 1.0);
            movedItemIds.add(product.id);
            cell.heldItem = null;
            cell.secondaryItem = null;
            cell.progress = 0;
          }
        }
      }
      continue;
    }

    if (cell.building === 'wiz_nexus') {
      if (cell.heldItem && cell.secondaryItem) {
        cell.progress++;
        if (cell.progress >= 2) {
          const fusedCharge = Math.min(8, cell.heldItem.charge + cell.secondaryItem.charge + 2);
          const fused: FactoryItem = {
            ...cell.heldItem,
            id: state.nextEntityId++,
            name: 'Super Orb',
            icon: '🌟',
            charge: fusedCharge,
          };
          if (tryPushForward(state, player, cell, fused)) {
            addGridPopup(state, player, cell.x, cell.y, `✨ Fused ⚡${fusedCharge}!`, '#818cf8', 1.0);
            movedItemIds.add(fused.id);
            cell.heldItem = null;
            cell.secondaryItem = null;
            cell.progress = 0;
          }
        }
      }
      continue;
    }

    if (!cell.heldItem || movedItemIds.has(cell.heldItem.id)) continue;

    const item = cell.heldItem;
    const furnaceCount = hasAdjacentFurnace(player, cell.x, cell.y);
    const mirrored = isMirroredCoordinate(state, player.id, cell.x, cell.y);
    const speedStep = furnaceCount > 0 || (cell.building === 'hack_tap' && mirrored) ? 2 : 1;
    cell.progress += speedStep;

    switch (cell.building) {
      case 'arch_aqueduct': {
        if (cell.progress >= 2) {
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
          }
        }
        break;
      }
      case 'arch_catapult': {
        if (cell.progress >= 2) {
          const { dx, dy } = dirOffset(cell.rotation);
          for (const dist of [3, 2]) {
            const tx = cell.x + dx * dist;
            const ty = cell.y + dy * dist;
            if (tx >= 0 && tx < 8 && ty >= 0 && ty < 8) {
              const target = player.grid[ty][tx];
              if (canAcceptItem(target, item)) {
                item.momentum = Math.min(3, item.momentum + 1);
                player.airborneVisuals.push({
                  fromX: cell.x,
                  fromY: cell.y,
                  toX: tx,
                  toY: ty,
                  kind: 'catapult_arc',
                  color: '#f59e0b',
                  icon: item.icon,
                  ttl: 0.42,
                  maxTtl: 0.42,
                });
                addGridPopup(state, player, cell.x, cell.y, `🏹 Fling!`, '#f59e0b', 0.8);
                putItemInCell(state, player, cell.x, cell.y, target, item, cell.rotation);
                movedItemIds.add(item.id);
                cell.heldItem = null;
                cell.progress = 0;
                break;
              }
            }
          }
        }
        break;
      }
      case 'arch_mint': {
        if (item.category === 'raw_ore' && cell.progress >= 3) {
          const coins = 1 + item.momentum;
          item.category = 'coin_item';
          item.name = `Coin Bag (${coins}🪙)`;
          item.icon = '💰';
          item.coinValue = coins;
        }
        if (item.category === 'coin_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
      case 'arch_phalanx': {
        if (item.category === 'raw_ore' && cell.progress >= 4) {
          const hp = 2 + item.momentum;
          item.category = 'defender_item';
          item.name = `Hoplite`;
          item.icon = '🛡️';
          item.unitHp = hp;
          item.unitSpeed = 0.22;
          item.coinValue = 0;
        }
        if (item.category === 'defender_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
      case 'arch_ballista': {
        if (item.category === 'raw_ore' && cell.progress >= 4) {
          const hp = 2 + item.momentum;
          item.category = 'attacker_item';
          item.name = `Siege Boulder`;
          item.icon = '☄️';
          item.unitHp = hp;
          item.unitSpeed = 0.2 + 0.03 * item.momentum;
          item.trait = 'momentum_boulder';
          item.coinValue = 0;
        }
        if (item.category === 'attacker_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }

      // --- ALCHEMIST ---
      case 'alch_pipe': {
        if (cell.progress >= 2) {
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
          }
        }
        break;
      }
      case 'alch_alembic': {
        if (cell.progress >= 3) {
          if (item.tier < 3) {
            item.tier++;
            item.name = item.tier === 2 ? 'Mercury (T2)' : 'Gold (T3)';
            item.icon = item.tier === 2 ? '⚗️' : '🪙';
            addGridPopup(
              state,
              player,
              cell.x,
              cell.y,
              item.tier === 3 ? '✨ Gold T3!' : '⚗️ Merc T2',
              item.tier === 3 ? '#facc15' : '#c084fc',
              0.85
            );
            if (furnaceCount > 0) {
              player.coins += furnaceCount;
              player.stats.coinsEarned += furnaceCount;
              addGridPopup(state, player, cell.x, cell.y - 0.3, `🔥+${furnaceCount}🪙`, '#f97316', 0.9);
            }
          }
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
          }
        }
        break;
      }
      case 'alch_elixir': {
        if (item.category === 'raw_ore' && cell.progress >= 4) {
          item.category = 'defender_item';
          if (item.tier === 1) {
            item.name = 'Tar Slime';
            item.icon = '🫧';
            item.unitHp = 2;
            item.unitSpeed = 0.2;
            item.trait = 'standard';
            item.coinValue = 0;
          } else if (item.tier === 2) {
            item.name = 'Regen Slime';
            item.icon = '💚';
            item.unitHp = 4;
            item.unitSpeed = 0.22;
            item.trait = 'regen_slime';
            item.coinValue = 0;
          } else {
            item.name = 'Aegis Slime';
            item.icon = '👑';
            item.unitHp = 7;
            item.unitSpeed = 0.24;
            item.trait = 'regen_slime';
            item.coinValue = 1;
          }
        }
        if (item.category === 'defender_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }

      // --- WIZARD ---
      case 'wiz_prism': {
        if (cell.progress >= 1) {
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
          }
        }
        break;
      }
      case 'wiz_sanctum': {
        if (item.category === 'raw_ore' && cell.progress >= 3) {
          const coins = 1 + item.charge;
          item.category = 'coin_item';
          item.name = `Mana Crystal`;
          item.icon = '💰';
          item.coinValue = coins;
        }
        if (item.category === 'coin_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
      case 'wiz_ward': {
        if (item.category === 'raw_ore' && cell.progress >= 4) {
          const hp = 2 + item.charge;
          item.category = 'defender_item';
          item.name = `Runic Ward`;
          item.icon = '⚡';
          item.unitHp = hp;
          item.unitSpeed = 0.22;
          item.trait = 'ranged_zap';
          item.coinValue = 0;
        }
        if (item.category === 'defender_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
      case 'wiz_circle': {
        if (item.category === 'raw_ore' && cell.progress >= 4) {
          item.category = 'attacker_item';
          item.coinValue = 0;
          if (item.charge <= 2) {
            item.name = `Arcane Imp`;
            item.icon = '😈';
            item.unitHp = 2 + item.charge * 0.5;
            item.unitSpeed = 0.28;
            item.trait = 'standard';
          } else if (item.charge <= 5) {
            item.name = `Storm Elem`;
            item.icon = '🌩️';
            item.unitHp = 5 + (item.charge - 3);
            item.unitSpeed = 0.25;
            item.trait = 'ranged_zap';
          } else {
            item.name = 'Archon Boss';
            item.icon = '🔥';
            item.unitHp = 11;
            item.unitSpeed = 0.22;
            item.trait = 'ranged_zap';
          }
        }
        if (item.category === 'attacker_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }

      // --- ROBOT ---
      case 'rob_belt': {
        if (cell.progress >= 2) {
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
          }
        }
        break;
      }
      case 'rob_splitter': {
        if (cell.progress >= 2) {
          const frontDir = cell.rotation;
          const rightDir = rotateCW(cell.rotation);
          const tryDirs = cell.counter % 2 === 0 ? [frontDir, rightDir] : [rightDir, frontDir];
          for (const d of tryDirs) {
            if (tryPushForward(state, player, cell, item, d)) {
              cell.counter++;
              movedItemIds.add(item.id);
              cell.heldItem = null;
              cell.progress = 0;
              break;
            }
          }
        }
        break;
      }
      case 'rob_stamp': {
        if (item.category === 'raw_ore' && cell.progress >= 2) {
          item.category = 'chassis';
          item.name = 'Bot Chassis';
          item.icon = '🤖';
          item.blades = 0;
          item.armor = 0;
        }
        if (item.category === 'chassis' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
      case 'rob_plater': {
        if (cell.progress >= 2) {
          if (item.category === 'raw_ore') {
            item.category = 'chassis';
            item.icon = '🤖';
          }
          if (item.armor < 3 && cell.counter === 0) {
            item.armor++;
            item.name = `Bot [${item.blades}⚔${item.armor}🛡]`;
            cell.counter = 1;
            addGridPopup(state, player, cell.x, cell.y, `🔧 +1🛡️`, '#38bdf8', 0.75);
          }
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
            cell.counter = 0;
          }
        }
        break;
      }
      case 'rob_welder': {
        if (cell.progress >= 2) {
          if (item.category === 'raw_ore') {
            item.category = 'chassis';
            item.icon = '🤖';
          }
          if (item.blades < 3 && cell.counter === 0) {
            item.blades++;
            item.name = `Bot [${item.blades}⚔${item.armor}🛡]`;
            cell.counter = 1;
            addGridPopup(state, player, cell.x, cell.y, `🪚 +1⚔️`, '#f87171', 0.75);
          }
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
            cell.counter = 0;
          }
        }
        break;
      }

      // --- HACKER ---
      case 'hack_bus': {
        if (cell.progress >= 1) {
          if (tryPushForward(state, player, cell, item)) {
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
          }
        }
        break;
      }
      case 'hack_duplicator': {
        if (cell.progress >= 2) {
          if (tryPushForward(state, player, cell, item, cell.rotation)) {
            cell.counter++;
            if (cell.counter % 3 === 0) {
              const clone: FactoryItem = {
                ...item,
                id: state.nextEntityId++,
              };
              if (tryPushForward(state, player, cell, clone, rotateCW(cell.rotation))) {
                addGridPopup(state, player, cell.x, cell.y, `📑 Cloned!`, '#14b8a6', 0.85);
              }
            }
            movedItemIds.add(item.id);
            cell.heldItem = null;
            cell.progress = 0;
          }
        }
        break;
      }
      case 'hack_tap': {
        if (item.category === 'raw_ore' && cell.progress >= 3) {
          const coins = mirrored ? 3 : 2;
          item.category = 'coin_item';
          item.name = `Crypto Coin`;
          item.icon = '💰';
          item.coinValue = coins;
        }
        if (item.category === 'coin_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
      case 'hack_firewall': {
        if (item.category === 'raw_ore' && cell.progress >= 4) {
          item.category = 'defender_item';
          item.name = 'Firewall';
          item.icon = '🧱';
          item.unitHp = 3;
          item.unitSpeed = 0.24;
          item.trait = 'bounty_firewall';
          item.coinValue = 0;
        }
        if (item.category === 'defender_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
      case 'hack_compiler': {
        if (item.category === 'raw_ore' && cell.progress >= 4) {
          item.category = 'attacker_item';
          item.name = mirrored ? '0-Day Trojan' : 'Trojan Bug';
          item.icon = mirrored ? '👻' : '👾';
          item.unitHp = mirrored ? 3 : 2.5;
          item.unitSpeed = 0.28;
          item.trait = mirrored ? 'stealth_trojan' : 'standard';
          item.coinValue = 0;
        }
        if (item.category === 'attacker_item' && tryPushForward(state, player, cell, item)) {
          movedItemIds.add(item.id);
          cell.heldItem = null;
          cell.progress = 0;
        }
        break;
      }
    }
  }

  // Phase 2: Ore Nodes spawn raw Ore into adjacent outgoing tiles every 2 ticks
  for (const cell of allCells) {
    if (cell.building !== 'ore_node') continue;
    cell.progress++;
    if (cell.progress < 2) continue;

    const dirs: Direction[] = [0, 1, 2, 3];
    for (let i = 0; i < 4; i++) {
      const dir = dirs[(cell.counter + i) % 4];
      const { dx, dy } = dirOffset(dir);
      const nx = cell.x + dx;
      const ny = cell.y + dy;
      if (nx < 0 || nx >= 8 || ny < 0 || ny >= 8) continue;

      const neighbor = player.grid[ny][nx];
      const ore = createRawOre(state, player.hero, cell.x, cell.y);
      if (canAcceptItem(neighbor, ore)) {
        putItemInCell(state, player, cell.x, cell.y, neighbor, ore, dir);
        cell.progress = 0;
        cell.counter = (cell.counter + i + 1) % 4;
        break;
      }
    }
  }
}

function createCrucibleProduct(
  state: GameState,
  sumTier: number,
  x: number,
  y: number
): FactoryItem {
  const base: FactoryItem = {
    id: state.nextEntityId++,
    category: 'attacker_item',
    name: 'Homunculus',
    icon: '🦠',
    momentum: 0,
    tier: sumTier,
    charge: 0,
    blades: 0,
    armor: 0,
    coinValue: 0,
    unitHp: 1.5,
    unitSpeed: 0.28,
    trait: 'standard',
    fromX: x,
    fromY: y,
    moveLerp: 0,
  };

  if (sumTier <= 2) {
    base.name = 'Homunculus Swarm';
    base.icon = '🦠';
    base.unitHp = 1.5;
    base.unitSpeed = 0.3;
    base.spawnCount = 2;
  } else if (sumTier === 3) {
    base.name = 'Acid Slime';
    base.icon = '🧪';
    base.unitHp = 3;
    base.unitSpeed = 0.24;
    base.trait = 'acid_anti_shield';
  } else if (sumTier === 4) {
    base.name = 'Alchemical Bomb';
    base.icon = '💣';
    base.unitHp = 3;
    base.unitSpeed = 0.24;
    base.trait = 'aoe_bomb';
  } else {
    base.name = 'Golden Golem';
    base.icon = '🗿';
    base.unitHp = 9;
    base.unitSpeed = 0.18;
    base.coinValue = 2;
  }
  return base;
}

export function updateRealtime(state: GameState, dt: number): void {
  if (state.winner !== null) return;
  state.elapsedSeconds += dt;

  for (const player of state.players) {
    // Smoothly interpolate held items across grid tiles
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const item = player.grid[y][x].heldItem;
        if (item && item.moveLerp !== undefined && item.moveLerp < 1) {
          item.moveLerp = Math.min(1, item.moveLerp + dt / (TICK_INTERVAL_SEC * 0.85));
        }
      }
    }

    player.airborneVisuals = player.airborneVisuals.filter((v) => {
      v.ttl -= dt;
      return v.ttl > 0;
    });

    player.popups = player.popups.filter((p) => {
      p.ttl -= dt;
      return p.ttl > 0;
    });

    updatePlayerLane(state, player, dt);
    if (state.winner !== null) return;
  }
}

function updatePlayerLane(state: GameState, player: PlayerState, dt: number): void {
  const units = player.laneUnits;

  // Compute stacked stop positions for defenders so they form a neat visible phalanx line!
  let defRank = 0;
  for (const u of units) {
    if (u.hitFlash > 0) u.hitFlash = Math.max(0, u.hitFlash - dt * 3);

    if (u.trait === 'regen_slime' && u.isDefender && u.hp < u.maxHp) {
      u.hp = Math.min(u.maxHp, u.hp + 0.4 * dt);
    }

    if (u.trait === 'ranged_zap') {
      u.zapCooldown -= dt;
      if (u.zapCooldown <= 0) {
        const target = units.find(
          (other) =>
            other.isDefender !== u.isDefender &&
            other.hp > 0 &&
            Math.abs(other.position - u.position) <= 0.24
        );
        if (target) {
          target.hp -= 1.25;
          target.hitFlash = 1;
          u.zapCooldown = 1.2;
          addLanePopup(state, player, target.position, `⚡-1.3`, '#38bdf8', 0.65);
        }
      }
    }

    if (u.isDefender) {
      const stopPos = Math.min(0.45, 0.1 + defRank * 0.065);
      defRank++;
      if (u.position > stopPos) {
        u.position = Math.max(stopPos, u.position - u.speed * dt);
      }
    } else {
      u.position += u.speed * dt;
      if (u.position >= 0.96) {
        const dmg = Math.max(1, Math.ceil(u.hp));
        player.coreHp = Math.max(0, player.coreHp - dmg);
        u.hp = 0;
        addLanePopup(state, player, 0.94, `💥 -${dmg} Core HP!`, '#ef4444', 1.3);
        if (player.coreHp <= 0) {
          state.winner = player.id === 0 ? 1 : 0;
          return;
        }
      }
    }
  }

  for (const atk of units) {
    if (atk.isDefender || atk.hp <= 0) continue;

    for (const def of units) {
      if (!def.isDefender || def.hp <= 0) continue;

      if (Math.abs(atk.position - def.position) <= 0.05) {
        if (atk.stealthed) {
          atk.stealthed = false;
          atk.position = Math.min(0.92, def.position + 0.07);
          addLanePopup(state, player, def.position, `👻 Phased!`, '#ec4899', 0.9);
          continue;
        }

        if (atk.trait === 'aoe_bomb') {
          for (const splashDef of units) {
            if (splashDef.isDefender && Math.abs(splashDef.position - atk.position) <= 0.16) {
              splashDef.hp -= 4;
              splashDef.hitFlash = 1;
            }
          }
          addLanePopup(state, player, atk.position, `💣 BOOM -4 AoE!`, '#f97316', 1.1);
          atk.hp = 0;
          break;
        }

        const atkMultiplier = atk.trait === 'acid_anti_shield' ? 2.0 : 1.0;
        const effectiveAtkDmg = atk.hp * atkMultiplier;

        atk.hitFlash = 1;
        def.hitFlash = 1;

        if (effectiveAtkDmg >= def.hp) {
          const dealt = Math.ceil(def.hp);
          const consumedAtkHp = def.hp / atkMultiplier;
          def.hp = 0;
          atk.hp -= consumedAtkHp;
          addLanePopup(
            state,
            player,
            def.position,
            atk.trait === 'acid_anti_shield' ? `🧪 Acid -${dealt}!` : `💥 -${dealt}`,
            '#f87171',
            0.75
          );
        } else {
          const dealt = Math.ceil(effectiveAtkDmg);
          def.hp -= effectiveAtkDmg;
          atk.hp = 0;
          addLanePopup(state, player, def.position, `🛡️ Blocked -${dealt}`, '#38bdf8', 0.75);
        }

        if (atk.hp <= 0 && def.trait === 'bounty_firewall') {
          player.coins += 1;
          player.stats.coinsEarned += 1;
          addLanePopup(state, player, def.position, `🧱 +1🪙 Bounty!`, '#facc15', 1.0);
        }

        if (atk.hp <= 0) break;
      }
    }
  }

  player.laneUnits = units.filter((u) => u.hp > 0.05);
}
