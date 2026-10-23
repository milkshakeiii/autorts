import { HEROES } from './heroes';
import { placeBuilding } from './engine';
import { BuildingKind, Direction, dirOffset, GameState, GridCell } from './types';

interface PathStep {
  x: number;
  y: number;
  dirToNext: Direction;
}

export class BotController {
  private lastActionTick = 0;

  public stepBot(state: GameState, playerId: 0 | 1, aggressive: boolean): void {
    const interval = aggressive ? 3 : 5;
    if (state.tick - this.lastActionTick < interval) return;
    this.lastActionTick = state.tick;

    const player = state.players[playerId];
    const heroDef = HEROES[player.hero];
    const transportKind = heroDef.buildings[0].kind;
    const specialKind = heroDef.buildings[1].kind;
    const econKind = heroDef.buildings[2].kind;
    const defKind = heroDef.buildings[3].kind;
    const atkKind = heroDef.buildings[4].kind;

    const ores: GridCell[] = [];
    const chutes: GridCell[] = [];
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const c = player.grid[y][x];
        if (c.building === 'ore_node') ores.push(c);
        if (c.building === 'output_chute') chutes.push(c);
      }
    }
    if (ores.length === 0 || chutes.length === 0) return;

    // Count our existing factories
    let econCount = 0;
    let defCount = 0;
    let atkCount = 0;
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const b = player.grid[y][x].building;
        if (b === econKind || b === 'alch_alembic') econCount++;
        if (b === defKind) defCount++;
        if (b === atkKind) atkCount++;
      }
    }

    const incomingThreats = player.laneUnits.filter((u) => !u.isDefender).length;
    const standingShields = player.laneUnits.filter((u) => u.isDefender).length;

    // Decide desired factory type for next route
    let desiredFactory: BuildingKind = econKind;
    if (incomingThreats > standingShields && defCount === 0) {
      desiredFactory = defKind;
    } else if (econCount === 0 && !aggressive) {
      desiredFactory = player.hero === 'alchemist' ? 'alch_alembic' : econKind;
    } else if (defCount === 0 && state.tick > 16) {
      desiredFactory = defKind;
    } else {
      desiredFactory = atkKind;
    }

    // Special handling for Wizard: build Emitter adjacent to Ore pointing down/right to a Factory aligned with Chute!
    if (player.hero === 'wizard') {
      this.stepWizardBot(state, playerId, ores, chutes, desiredFactory);
      return;
    }

    // Find an unconnected or partially connected Ore Node
    for (let i = 0; i < ores.length; i++) {
      const ore = ores[i];
      const chute = chutes[i % chutes.length];
      const path = findGridPath(player.grid, ore.x, ore.y, chute.x, chute.y);
      if (!path || path.length < 2) continue;

      // Place buildings along the path from Ore -> Chute
      // Put the factory either right before the Chute or right after the Ore
      const factoryIdx = Math.max(0, path.length - 2);

      for (let idx = 0; idx < path.length - 1; idx++) {
        const step = path[idx];
        const cell = player.grid[step.y][step.x];
        if (cell.building !== 'empty') continue;

        let toPlace: BuildingKind = transportKind;
        if (idx === factoryIdx) {
          toPlace = desiredFactory;
        } else if (player.hero === 'robot' && idx === 0) {
          toPlace = 'rob_stamp';
        } else if (player.hero === 'alchemist' && idx === 0 && desiredFactory === 'alch_crucible') {
          toPlace = 'alch_alembic';
        }

        if (placeBuilding(state, playerId, step.x, step.y, toPlace, step.dirToNext)) {
          return; // Placed 1 building this decision step
        }
      }

      // If path is already built and we have spare coins, upgrade or swap factory on this line
      if (player.coins >= 8) {
        const fStep = path[factoryIdx];
        const fCell = player.grid[fStep.y][fStep.x];
        if (fCell.building === transportKind || (fCell.building === econKind && state.tick > 35)) {
          placeBuilding(state, playerId, fStep.x, fStep.y, desiredFactory, fStep.dirToNext);
          return;
        }

        // Alchemist places a Bunsen Furnace next to the factory
        if (player.hero === 'alchemist') {
          const dirs: Direction[] = [0, 1, 2, 3];
          for (const d of dirs) {
            const { dx, dy } = dirOffset(d);
            const fx = fStep.x + dx;
            const fy = fStep.y + dy;
            if (fx >= 0 && fx < 8 && fy >= 0 && fy < 8 && player.grid[fy][fx].building === 'empty') {
              if (placeBuilding(state, playerId, fx, fy, 'alch_furnace', 1)) return;
            }
          }
        }

        // Hacker places a Network Tap on an opponent's mirrored tile if possible
        if (player.hero === 'hacker') {
          const opp = state.players[playerId === 0 ? 1 : 0];
          for (let y = 0; y < 8; y++) {
            for (let x = 0; x < 8; x++) {
              if (opp.grid[y][x].building !== 'empty' && player.grid[y][x].building === 'empty') {
                if (placeBuilding(state, playerId, x, y, 'hack_tap', 1)) return;
              }
            }
          }
        }
      }
    }
  }

  private stepWizardBot(
    state: GameState,
    playerId: 0 | 1,
    ores: GridCell[],
    chutes: GridCell[],
    desiredFactory: BuildingKind
  ): void {
    const player = state.players[playerId];
    const chute = chutes[0];

    for (const ore of ores) {
      // Find an adjacent tile to Ore `(ex, ey)` that has clear line of sight to `(ex, chute.y)` or `(chute.x, ey)`
      const candidates: Array<{
        ex: number;
        ey: number;
        eDir: Direction;
        fx: number;
        fy: number;
        fDir: Direction;
      }> = [];

      const dirs: Direction[] = [0, 1, 2, 3];
      for (const d of dirs) {
        const { dx, dy } = dirOffset(d);
        const ex = ore.x + dx;
        const ey = ore.y + dy;
        if (ex < 0 || ex >= 8 || ey < 0 || ey >= 8) continue;

        // Corner at (ex, chute.y)
        if (ex !== chute.x && ey !== chute.y) {
          const eDir: Direction = chute.y > ey ? 2 : 0;
          const fDir: Direction = chute.x > ex ? 1 : 3;
          candidates.push({ ex, ey, eDir, fx: ex, fy: chute.y, fDir });
        }
      }

      for (const c of candidates) {
        const eCell = player.grid[c.ey]?.[c.ex];
        const fCell = player.grid[c.fy]?.[c.fx];
        if (!eCell || !fCell) continue;
        if (eCell.building === 'rock' || fCell.building === 'rock') continue;

        if (fCell.building === 'empty') {
          if (placeBuilding(state, playerId, c.fx, c.fy, desiredFactory, c.fDir)) return;
        }
        if (eCell.building === 'empty') {
          if (placeBuilding(state, playerId, c.ex, c.ey, 'wiz_prism', c.eDir)) return;
        }
      }
    }
  }
}

function findGridPath(
  grid: GridCell[][],
  startX: number,
  startY: number,
  goalX: number,
  goalY: number
): PathStep[] | null {
  interface Node {
    x: number;
    y: number;
    parent: Node | null;
    dirFromParent: Direction;
  }

  const visited = new Set<string>([`${startX},${startY}`]);
  const queue: Node[] = [{ x: startX, y: startY, parent: null, dirFromParent: 1 }];

  while (queue.length > 0) {
    const curr = queue.shift()!;
    const dirs: Direction[] = [1, 2, 0, 3];
    for (const d of dirs) {
      const { dx, dy } = dirOffset(d);
      const nx = curr.x + dx;
      const ny = curr.y + dy;
      if (nx < 0 || nx >= 8 || ny < 0 || ny >= 8) continue;

      const key = `${nx},${ny}`;
      if (visited.has(key)) continue;

      if (nx === goalX && ny === goalY) {
        const steps: PathStep[] = [];
        let trace: Node = { x: nx, y: ny, parent: curr, dirFromParent: d };
        while (trace.parent && !(trace.parent.x === startX && trace.parent.y === startY)) {
          steps.unshift({
            x: trace.parent.x,
            y: trace.parent.y,
            dirToNext: trace.dirFromParent,
          });
          trace = trace.parent;
        }
        return steps;
      }

      const cell = grid[ny][nx];
      if (cell.building === 'rock' || cell.building === 'ore_node' || cell.building === 'output_chute') {
        continue;
      }

      visited.add(key);
      queue.push({ x: nx, y: ny, parent: curr, dirFromParent: d });
    }
  }
  return null;
}
