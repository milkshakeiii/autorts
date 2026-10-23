import {
  canPlaceBuilding,
  hasAdjacentFurnace,
  isMirroredCoordinate,
} from '../sim/engine';
import { getBuildingDef, HEROES } from '../sim/heroes';
import {
  BuildingKind,
  Direction,
  dirOffset,
  FactoryItem,
  GameState,
  GridCell,
  PlayerState,
  rotateCW,
} from '../sim/types';

export interface HoverState {
  playerId: 0 | 1;
  x: number;
  y: number;
}

export interface BoardLayout {
  cellSize: number;
  p1GridX: number;
  p1GridY: number;
  p2GridX: number;
  p2GridY: number;
  laneY: number;
  laneHeight: number;
}

export class GameRenderer {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private cssWidth = 1280;
  private cssHeight = 720;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d')!;
  }

  public setSize(cssWidth: number, cssHeight: number): void {
    const dpr = window.devicePixelRatio || 1;
    this.cssWidth = cssWidth;
    this.cssHeight = cssHeight;
    this.canvas.width = Math.round(cssWidth * dpr);
    this.canvas.height = Math.round(cssHeight * dpr);
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  public computeLayout(): BoardLayout {
    const w = this.cssWidth;
    const h = this.cssHeight;
    // Leave top 102px for floating tooltip card + player banners, bottom 110px for big battle lanes
    const availH = h - 224;
    const availW = w - 120;
    const cellSize = Math.max(40, Math.min(62, Math.floor(availH / 8), Math.floor(availW / 17.5)));
    const gridPx = cellSize * 8;
    const gap = Math.max(56, Math.min(96, Math.floor(w - gridPx * 2) / 3));
    const totalW = gridPx * 2 + gap;
    const startX = Math.max(24, Math.floor((w - totalW) / 2));
    const gridY = 112;

    return {
      cellSize,
      p1GridX: startX,
      p1GridY: gridY,
      p2GridX: startX + gridPx + gap,
      p2GridY: gridY,
      laneY: gridY + gridPx + 18,
      laneHeight: 78,
    };
  }

  public screenToGrid(
    mx: number,
    my: number
  ): { playerId: 0 | 1; x: number; y: number } | null {
    const layout = this.computeLayout();
    const { cellSize, p1GridX, p1GridY, p2GridX, p2GridY } = layout;
    const gridPx = cellSize * 8;

    if (mx >= p1GridX && mx < p1GridX + gridPx && my >= p1GridY && my < p1GridY + gridPx) {
      return {
        playerId: 0,
        x: Math.floor((mx - p1GridX) / cellSize),
        y: Math.floor((my - p1GridY) / cellSize),
      };
    }

    if (mx >= p2GridX && mx < p2GridX + gridPx && my >= p2GridY && my < p2GridY + gridPx) {
      return {
        playerId: 1,
        x: Math.floor((mx - p2GridX) / cellSize),
        y: Math.floor((my - p2GridY) / cellSize),
      };
    }

    return null;
  }

  public render(
    state: GameState,
    selectedBuilding: BuildingKind,
    selectedRotation: Direction,
    hover: HoverState | null
  ): void {
    const ctx = this.ctx;
    const w = this.cssWidth;
    const h = this.cssHeight;

    ctx.clearRect(0, 0, w, h);
    const layout = this.computeLayout();

    // Render both player 8x8 boards
    this.renderPlayerBoard(
      state,
      state.players[0],
      layout.p1GridX,
      layout.p1GridY,
      layout.cellSize,
      selectedBuilding,
      selectedRotation,
      hover?.playerId === 0 ? hover : null
    );

    this.renderPlayerBoard(
      state,
      state.players[1],
      layout.p2GridX,
      layout.p2GridY,
      layout.cellSize,
      selectedBuilding,
      selectedRotation,
      hover?.playerId === 1 ? hover : null
    );

    // Render both Tug-of-War Castle Battle Lanes
    const gridPx = layout.cellSize * 8;
    this.renderPlayerLane(
      state,
      state.players[0],
      layout.p1GridX,
      layout.laneY,
      gridPx,
      layout.laneHeight
    );
    this.renderPlayerLane(
      state,
      state.players[1],
      layout.p2GridX,
      layout.laneY,
      gridPx,
      layout.laneHeight
    );

    // Victory overlay
    if (state.winner !== null) {
      ctx.fillStyle = 'rgba(15, 20, 32, 0.86)';
      ctx.fillRect(0, h / 2 - 64, w, 128);
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 3;
      ctx.strokeRect(0, h / 2 - 64, w, 128);

      const winPlayer = state.players[state.winner];
      const winHero = HEROES[winPlayer.hero];
      ctx.fillStyle = '#fbbf24';
      ctx.font = '800 30px Inter, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(
        `🏆 ${winHero.avatar} PLAYER ${state.winner + 1} (${winHero.name.toUpperCase()}) WINS!`,
        w / 2,
        h / 2 - 8
      );
      ctx.fillStyle = '#e2e8f0';
      ctx.font = '600 15px Inter, sans-serif';
      ctx.fillText(
        'Click "🔄 New Match" in the top bar to play another round!',
        w / 2,
        h / 2 + 28
      );
    }
  }

  private renderPlayerBoard(
    state: GameState,
    player: PlayerState,
    gx: number,
    gy: number,
    cs: number,
    selectedBuilding: BuildingKind,
    selectedRotation: Direction,
    hover: HoverState | null
  ): void {
    const ctx = this.ctx;
    const heroDef = HEROES[player.hero];
    const gridPx = cs * 8;

    // Cartoon Header Banner Card above each board
    ctx.fillStyle = '#182236';
    ctx.beginPath();
    ctx.roundRect(gx, gy - 44, gridPx, 38, 10);
    ctx.fill();
    ctx.strokeStyle = heroDef.accentColor;
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.textAlign = 'left';
    ctx.font = '800 14px Inter, sans-serif';
    ctx.fillStyle = '#ffffff';
    const roleTag = player.id === 0 ? 'YOU' : 'OPPONENT';
    ctx.fillText(
      `${heroDef.avatar} ${heroDef.name.toUpperCase()} (${roleTag})`,
      gx + 12,
      gy - 20
    );

    // Coin Pill & Core HP Pill
    ctx.textAlign = 'right';
    ctx.font = '800 14px Inter, sans-serif';
    ctx.fillStyle = '#fbbf24';
    ctx.fillText(`🪙 ${player.coins}`, gx + gridPx - 118, gy - 20);

    ctx.fillStyle = player.coreHp <= 3 ? '#f87171' : '#38bdf8';
    ctx.fillText(`🏰 ${player.coreHp}/${player.maxCoreHp} ❤️`, gx + gridPx - 12, gy - 20);

    // Board outer frame
    ctx.fillStyle = '#111827';
    ctx.beginPath();
    ctx.roundRect(gx - 4, gy - 4, gridPx + 8, gridPx + 8, 10);
    ctx.fill();
    ctx.strokeStyle = '#334155';
    ctx.lineWidth = 2;
    ctx.stroke();

    // Pass 1: Draw board tiles & buildings
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const cell = player.grid[y][x];
        const cx = gx + x * cs;
        const cy = gy + y * cs;

        // Checkerboard tile base
        ctx.fillStyle = (x + y) % 2 === 0 ? '#1a2438' : '#151e30';
        ctx.fillRect(cx, cy, cs, cs);

        // Alchemist Furnace Heat Glow on orthogonally adjacent tiles!
        if (hasAdjacentFurnace(player, x, y) > 0) {
          ctx.fillStyle = 'rgba(249, 115, 22, 0.16)';
          ctx.fillRect(cx, cy, cs, cs);
          ctx.strokeStyle = 'rgba(249, 115, 22, 0.55)';
          ctx.lineWidth = 1.5;
          ctx.strokeRect(cx + 2, cy + 2, cs - 4, cs - 4);
        }

        // Hacker Mirrored Coordinate Target Reticle!
        if (player.hero === 'hacker' && isMirroredCoordinate(state, player.id, x, y)) {
          ctx.fillStyle = 'rgba(16, 185, 129, 0.14)';
          ctx.fillRect(cx, cy, cs, cs);
          ctx.strokeStyle = '#10b981';
          ctx.lineWidth = 2;
          ctx.strokeRect(cx + 2, cy + 2, cs - 4, cs - 4);
          ctx.fillStyle = '#10b981';
          ctx.font = '800 8px Inter, sans-serif';
          ctx.textAlign = 'right';
          ctx.fillText('🎯MIRROR', cx + cs - 3, cy + 10);
        }

        this.renderCellBuilding(state, player, cell, cx, cy, cs);

        // Subtle tile border
        ctx.strokeStyle = 'rgba(51, 65, 85, 0.55)';
        ctx.lineWidth = 1;
        ctx.strokeRect(cx, cy, cs, cs);
      }
    }

    // Pass 2: Wizard persistent Leyline laser paths
    if (player.hero === 'wizard') {
      this.renderWizardLeylines(player, gx, gy, cs);
    }

    // Pass 3: Smoothly interpolated items on top of buildings!
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const cell = player.grid[y][x];
        if (cell.heldItem) {
          const item = cell.heldItem;
          const lerp = item.moveLerp ?? 1;
          const drawGridX =
            item.fromX !== undefined ? item.fromX + (x - item.fromX) * lerp : x;
          const drawGridY =
            item.fromY !== undefined ? item.fromY + (y - item.fromY) * lerp : y;

          const ix = gx + (drawGridX + 0.5) * cs;
          const iy = gy + (drawGridY + 0.55) * cs;
          this.renderSmoothItem(item, ix, iy);
        }
        if (cell.secondaryItem) {
          const ix = gx + (x + 0.72) * cs;
          const iy = gy + (y + 0.72) * cs;
          this.renderSmoothItem(cell.secondaryItem, ix, iy);
        }
      }
    }

    // Pass 4: Airborne Catapult arcs & Wizard beam flashes
    for (const v of player.airborneVisuals) {
      const sx = gx + (v.fromX + 0.5) * cs;
      const sy = gy + (v.fromY + 0.5) * cs;
      const tx = gx + (v.toX + 0.5) * cs;
      const ty = gy + (v.toY + 0.5) * cs;
      const prog = 1 - v.ttl / v.maxTtl;

      ctx.save();
      ctx.strokeStyle = v.color;
      ctx.lineWidth = v.kind === 'leyline_beam' ? 5 : 3.5;
      ctx.beginPath();
      if (v.kind === 'catapult_arc') {
        const mx = (sx + tx) / 2;
        const my = (sy + ty) / 2 - 32;
        ctx.moveTo(sx, sy);
        ctx.quadraticCurveTo(mx, my, tx, ty);
        ctx.stroke();

        // Draw flying projectile icon along parabola!
        const t = prog;
        const px = (1 - t) * (1 - t) * sx + 2 * (1 - t) * t * mx + t * t * tx;
        const py = (1 - t) * (1 - t) * sy + 2 * (1 - t) * t * my + t * t * ty;
        ctx.font = '18px sans-serif';
        ctx.textAlign = 'center';
        ctx.fillText(v.icon ?? '☄️', px, py);
      } else {
        ctx.shadowColor = v.color;
        ctx.shadowBlur = 10;
        ctx.moveTo(sx, sy);
        ctx.lineTo(tx, ty);
        ctx.stroke();
      }
      ctx.restore();
    }

    // Pass 5: Hover ghost & range indicators
    if (hover) {
      this.renderHoverPreview(
        state,
        player,
        gx,
        gy,
        cs,
        hover.x,
        hover.y,
        selectedBuilding,
        selectedRotation
      );
    }

    // Pass 6: Floating Info-Feedback Popups on the grid!
    for (const p of player.popups) {
      if (p.gridX === undefined || p.gridY === undefined) continue;
      const progress = 1 - p.ttl / p.maxTtl;
      const alpha = Math.min(1, p.ttl * 2.2);
      const px = gx + (p.gridX + 0.5) * cs;
      const py = gy + (p.gridY + 0.25) * cs - progress * 24;

      this.drawFloatingBubble(px, py, p.text, p.color, alpha);
    }
  }

  private renderCellBuilding(
    state: GameState,
    player: PlayerState,
    cell: GridCell,
    cx: number,
    cy: number,
    cs: number
  ): void {
    const ctx = this.ctx;
    const b = cell.building;
    if (b === 'empty') return;

    const pad = 3;

    // 1. Preplaced ROCK Obstacle
    if (b === 'rock') {
      ctx.fillStyle = '#334155';
      ctx.beginPath();
      ctx.roundRect(cx + pad, cy + pad, cs - pad * 2, cs - pad * 2, 8);
      ctx.fill();
      ctx.strokeStyle = '#64748b';
      ctx.lineWidth = 2;
      ctx.stroke();

      ctx.font = `${Math.floor(cs * 0.48)}px sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillText('🪨', cx + cs / 2, cy + cs * 0.58);
      ctx.fillStyle = '#94a3b8';
      ctx.font = '700 8px Inter, sans-serif';
      ctx.fillText('ROCK', cx + cs / 2, cy + cs - 5);
      return;
    }

    // 2. Preplaced ORE NODE
    if (b === 'ore_node') {
      const pulse = 0.85 + 0.15 * Math.sin(state.elapsedSeconds * 5);
      ctx.fillStyle = '#4c1d95';
      ctx.beginPath();
      ctx.roundRect(cx + pad, cy + pad, cs - pad * 2, cs - pad * 2, 10);
      ctx.fill();
      ctx.strokeStyle = `rgba(192, 132, 252, ${pulse})`;
      ctx.lineWidth = 2.5;
      ctx.stroke();

      // Outward arrows on all 4 sides showing Ore auto-pushes out
      ctx.fillStyle = '#c084fc';
      ctx.font = '8px sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText('▲', cx + cs / 2, cy + 10);
      ctx.fillText('▼', cx + cs / 2, cy + cs - 3);
      ctx.fillText('◀', cx + 7, cy + cs / 2 + 3);
      ctx.fillText('▶', cx + cs - 7, cy + cs / 2 + 3);

      ctx.font = `${Math.floor(cs * 0.42)}px sans-serif`;
      ctx.fillText('💎', cx + cs / 2, cy + cs * 0.56);
      ctx.fillStyle = '#f3e8ff';
      ctx.font = '800 8px Inter, sans-serif';
      ctx.fillText('ORE VEIN', cx + cs / 2, cy + cs - 9);
      return;
    }

    // 3. Preplaced OUTPUT CHUTE (Portal Goal)
    if (b === 'output_chute') {
      ctx.fillStyle = '#1e1b4b';
      ctx.beginPath();
      ctx.roundRect(cx + pad, cy + pad, cs - pad * 2, cs - pad * 2, 10);
      ctx.fill();
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 2.5;
      ctx.stroke();

      // Swirling vortex ring
      ctx.save();
      ctx.translate(cx + cs / 2, cy + cs * 0.44);
      ctx.rotate(state.elapsedSeconds * 2.2);
      ctx.font = `${Math.floor(cs * 0.44)}px sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText('🌀', 0, 0);
      ctx.restore();
      ctx.textBaseline = 'alphabetic';

      ctx.fillStyle = '#fbbf24';
      ctx.font = '800 8px Inter, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText('GOAL CHUTE', cx + cs / 2, cy + cs - 5);
      return;
    }

    const def = getBuildingDef(b);
    if (!def) return;

    // 4. Transport Belts / Pipes / Buses (Slot 1)
    if (
      b === 'arch_aqueduct' ||
      b === 'alch_pipe' ||
      b === 'rob_belt' ||
      b === 'hack_bus'
    ) {
      this.renderConveyorTile(state, cell, def.color, cx, cy, cs);
      return;
    }

    // 5. Cartoon Factories, Splitters, Catapults & Prisms
    ctx.fillStyle = '#1e293b';
    ctx.beginPath();
    ctx.roundRect(cx + pad, cy + pad, cs - pad * 2, cs - pad * 2, 9);
    ctx.fill();

    // Colored header band
    ctx.fillStyle = def.color;
    ctx.globalAlpha = 0.25;
    ctx.beginPath();
    ctx.roundRect(cx + pad, cy + pad, cs - pad * 2, cs - pad * 2, 9);
    ctx.fill();
    ctx.globalAlpha = 1.0;

    ctx.strokeStyle = def.color;
    ctx.lineWidth = 2;
    ctx.stroke();

    // Draw big Output Direction Pointer Cone on the exit edge (except Furnace which heats all 4 sides)
    if (b !== 'alch_furnace') {
      this.drawDirectionNozzle(cx, cy, cs, cell.rotation, def.color);
      if (b === 'rob_splitter' || b === 'hack_duplicator') {
        // Secondary Right (+90°) output nozzle
        this.drawDirectionNozzle(cx, cy, cs, rotateCW(cell.rotation), '#fbbf24');
      }
    }

    // Working Progress Ring around the cartoon icon!
    if (cell.progress > 0 && cell.maxProgress > 1) {
      const ratio = Math.min(1, cell.progress / cell.maxProgress);
      ctx.save();
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.arc(
        cx + cs / 2,
        cy + cs * 0.42,
        cs * 0.26,
        -Math.PI / 2,
        -Math.PI / 2 + ratio * Math.PI * 2
      );
      ctx.stroke();
      ctx.restore();
    }

    // Center Cartoon Icon
    ctx.font = `${Math.floor(cs * 0.4)}px sans-serif`;
    ctx.textAlign = 'center';
    ctx.fillText(def.icon, cx + cs / 2, cy + cs * 0.52);

    // Bottom Recipe / Role Micro-Label
    ctx.fillStyle = '#e2e8f0';
    ctx.font = '800 8px Inter, sans-serif';
    ctx.fillText(def.shortCode, cx + cs / 2, cy + cs - 5);
  }

  private renderConveyorTile(
    state: GameState,
    cell: GridCell,
    color: string,
    cx: number,
    cy: number,
    cs: number
  ): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.translate(cx + cs / 2, cy + cs / 2);
    ctx.rotate((cell.rotation - 1) * (Math.PI / 2)); // 0 rad = Right

    // Track body
    const trackH = cs * 0.54;
    ctx.fillStyle = '#0f172a';
    ctx.beginPath();
    ctx.roundRect(-cs * 0.44, -trackH / 2, cs * 0.88, trackH, 6);
    ctx.fill();
    ctx.strokeStyle = color;
    ctx.lineWidth = 2;
    ctx.stroke();

    // Animated scrolling chevrons pointing right
    const speed = cell.building === 'hack_bus' ? 28 : 16;
    const offset = (state.elapsedSeconds * speed) % 12;
    ctx.strokeStyle = color;
    ctx.lineWidth = 2.2;
    for (let x = -cs * 0.32 + offset; x < cs * 0.34; x += 12) {
      ctx.beginPath();
      ctx.moveTo(x - 4, -6);
      ctx.lineTo(x + 3, 0);
      ctx.lineTo(x - 4, 6);
      ctx.stroke();
    }

    ctx.restore();
  }

  private drawDirectionNozzle(
    cx: number,
    cy: number,
    cs: number,
    dir: Direction,
    color: string
  ): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.translate(cx + cs / 2, cy + cs / 2);
    ctx.rotate((dir - 1) * (Math.PI / 2)); // Pointing Right in local coords

    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(cs * 0.48, 0);
    ctx.lineTo(cs * 0.32, -7);
    ctx.lineTo(cs * 0.32, 7);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.restore();
  }

  private renderSmoothItem(item: FactoryItem, x: number, y: number): void {
    const ctx = this.ctx;

    // Glowing item token circle
    let ringColor = '#c084fc';
    let statTag = '';

    if (item.category === 'coin_item') {
      ringColor = '#fbbf24';
      statTag = `${item.coinValue}🪙`;
    } else if (item.category === 'defender_item') {
      ringColor = '#38bdf8';
      statTag = `${item.unitHp}🛡️`;
    } else if (item.category === 'attacker_item') {
      ringColor = '#f87171';
      statTag = `${item.unitHp}⚔️`;
    } else if (item.category === 'chassis') {
      ringColor = '#94a3b8';
      statTag = `${item.blades}⚔${item.armor}🛡`;
    } else {
      if (item.momentum > 0) {
        ringColor = '#38bdf8';
        statTag = `💨M${item.momentum}`;
      } else if (item.tier > 1) {
        ringColor = item.tier === 3 ? '#fbbf24' : '#e879f9';
        statTag = `T${item.tier}`;
      } else if (item.charge > 0) {
        ringColor = '#38bdf8';
        statTag = `⚡${item.charge}`;
      }
    }

    ctx.fillStyle = '#0f172a';
    ctx.beginPath();
    ctx.arc(x, y - 4, 11, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = ringColor;
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.font = '13px sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText(item.icon, x, y);

    if (statTag) {
      ctx.fillStyle = '#0f172a';
      ctx.beginPath();
      ctx.roundRect(x - 16, y + 4, 32, 11, 4);
      ctx.fill();
      ctx.strokeStyle = ringColor;
      ctx.lineWidth = 1;
      ctx.stroke();

      ctx.fillStyle = '#ffffff';
      ctx.font = '800 8px Inter, sans-serif';
      ctx.fillText(statTag, x, y + 12);
    }
  }

  private renderWizardLeylines(
    player: PlayerState,
    gx: number,
    gy: number,
    cs: number
  ): void {
    const ctx = this.ctx;
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < 8; x++) {
        const cell = player.grid[y][x];
        if (!cell.building.startsWith('wiz_')) continue;
        const { dx, dy } = dirOffset(cell.rotation);

        for (let dist = 1; dist < 8; dist++) {
          const tx = x + dx * dist;
          const ty = y + dy * dist;
          if (tx < 0 || tx >= 8 || ty < 0 || ty >= 8) break;
          const target = player.grid[ty][tx];
          if (target.building === 'empty') continue;

          if (target.building !== 'rock') {
            ctx.save();
            ctx.strokeStyle = 'rgba(56, 189, 248, 0.35)';
            ctx.setLineDash([5, 5]);
            ctx.lineWidth = 2.5;
            ctx.beginPath();
            ctx.moveTo(gx + (x + 0.5) * cs, gy + (y + 0.5) * cs);
            ctx.lineTo(gx + (tx + 0.5) * cs, gy + (ty + 0.5) * cs);
            ctx.stroke();
            ctx.restore();
          }
          break;
        }
      }
    }
  }

  private renderHoverPreview(
    state: GameState,
    player: PlayerState,
    gx: number,
    gy: number,
    cs: number,
    hx: number,
    hy: number,
    kind: BuildingKind,
    rot: Direction
  ): void {
    const ctx = this.ctx;
    const check = canPlaceBuilding(state, player.id, hx, hy, kind);
    const cx = gx + hx * cs;
    const cy = gy + hy * cs;

    ctx.fillStyle = check.ok ? 'rgba(34, 197, 94, 0.28)' : 'rgba(239, 68, 68, 0.28)';
    ctx.fillRect(cx, cy, cs, cs);
    ctx.strokeStyle = check.ok ? '#4ade80' : '#f87171';
    ctx.lineWidth = 2.5;
    ctx.strokeRect(cx + 1, cy + 1, cs - 2, cs - 2);

    const def = getBuildingDef(kind);
    if (def) {
      ctx.font = `${Math.floor(cs * 0.38)}px sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillText(def.icon, cx + cs / 2, cy + cs * 0.54);
      if (kind !== 'alch_furnace') {
        this.drawDirectionNozzle(cx, cy, cs, rot, '#ffffff');
      }
    }

    // Special range previews!
    const { dx, dy } = dirOffset(rot);
    if (kind === 'arch_catapult') {
      const tx = hx + dx * 3;
      const ty = hy + dy * 3;
      if (tx >= 0 && tx < 8 && ty >= 0 && ty >= 0 && ty < 8) {
        ctx.strokeStyle = '#fbbf24';
        ctx.lineWidth = 2.5;
        ctx.strokeRect(gx + tx * cs + 3, gy + ty * cs + 3, cs - 6, cs - 6);
        ctx.fillStyle = '#fbbf24';
        ctx.font = '800 9px Inter, sans-serif';
        ctx.fillText('🎯 LAND', gx + (tx + 0.5) * cs, gy + (ty + 0.5) * cs);
      }
    } else if (kind === 'alch_furnace') {
      const dirs: Direction[] = [0, 1, 2, 3];
      for (const d of dirs) {
        const off = dirOffset(d);
        const nx = hx + off.dx;
        const ny = hy + off.dy;
        if (nx >= 0 && nx < 8 && ny >= 0 && ny < 8) {
          ctx.strokeStyle = '#f97316';
          ctx.lineWidth = 2;
          ctx.strokeRect(gx + nx * cs + 3, gy + ny * cs + 3, cs - 6, cs - 6);
        }
      }
    } else if (kind.startsWith('wiz_')) {
      for (let dist = 1; dist < 8; dist++) {
        const tx = hx + dx * dist;
        const ty = hy + dy * dist;
        if (tx < 0 || tx >= 8 || ty < 0 || ty >= 8) break;
        ctx.strokeStyle = 'rgba(56, 189, 248, 0.65)';
        ctx.lineWidth = 2;
        ctx.strokeRect(gx + tx * cs + 6, gy + ty * cs + 6, cs - 12, cs - 12);
        if (player.grid[ty][tx].building !== 'empty') break;
      }
    }
  }

  private renderPlayerLane(
    state: GameState,
    player: PlayerState,
    lx: number,
    ly: number,
    lw: number,
    lh: number
  ): void {
    const ctx = this.ctx;

    // Cartoon Battle Track Frame
    ctx.fillStyle = '#131c2e';
    ctx.beginPath();
    ctx.roundRect(lx, ly, lw, lh, 12);
    ctx.fill();
    ctx.strokeStyle = '#334155';
    ctx.lineWidth = 2;
    ctx.stroke();

    // Left Zone: Enemy Spawn Portal (0.0)
    ctx.fillStyle = 'rgba(239, 68, 68, 0.16)';
    ctx.beginPath();
    ctx.roundRect(lx + 2, ly + 2, 54, lh - 4, 10);
    ctx.fill();

    ctx.font = '22px sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText('👿', lx + 28, ly + 34);
    ctx.fillStyle = '#fca5a5';
    ctx.font = '800 8px Inter, sans-serif';
    ctx.fillText('ATTACK IN', lx + 28, ly + lh - 8);

    // Right Zone: Player's Castle Keep (1.0)
    ctx.fillStyle = 'rgba(56, 189, 248, 0.16)';
    ctx.beginPath();
    ctx.roundRect(lx + lw - 64, ly + 2, 62, lh - 4, 10);
    ctx.fill();

    ctx.font = '24px sans-serif';
    ctx.fillText('🏰', lx + lw - 33, ly + 34);

    // Core HP Bar under Castle
    const barW = 48;
    const barX = lx + lw - 57;
    const barY = ly + 44;
    ctx.fillStyle = '#0f172a';
    ctx.fillRect(barX, barY, barW, 8);
    ctx.fillStyle = player.coreHp <= 3 ? '#ef4444' : '#22c55e';
    ctx.fillRect(barX, barY, barW * (player.coreHp / player.maxCoreHp), 8);
    ctx.fillStyle = '#ffffff';
    ctx.font = '800 9px Inter, sans-serif';
    ctx.fillText(`${player.coreHp} HP`, lx + lw - 33, ly + lh - 6);

    // Roadway path
    const roadY = ly + lh * 0.58;
    ctx.strokeStyle = '#293548';
    ctx.lineWidth = 4;
    ctx.beginPath();
    ctx.moveTo(lx + 58, roadY);
    ctx.lineTo(lx + lw - 66, roadY);
    ctx.stroke();

    // Render cartoon units marching in the lane
    const trackStart = lx + 62;
    const trackSpan = lw - 130;

    for (const u of player.laneUnits) {
      const ux = trackStart + u.position * trackSpan;
      const bob = Math.abs(Math.sin(state.elapsedSeconds * 7 + u.id)) * 3;
      const uy = (u.isDefender ? roadY - 6 : roadY + 4) - bob;

      // Unit base badge
      ctx.fillStyle =
        u.hitFlash > 0
          ? '#ffffff'
          : u.isDefender
            ? '#0284c7'
            : u.stealthed
              ? '#db2777'
              : '#dc2626';
      ctx.beginPath();
      ctx.arc(ux, uy, 14, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = u.isDefender ? '#bae6fd' : '#fecaca';
      ctx.lineWidth = 2;
      ctx.stroke();

      // Cartoon character icon
      ctx.font = '16px sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(u.icon, ux, uy + 5);

      // Mini HP bar + number above unit
      const hpRatio = Math.max(0, Math.min(1, u.hp / u.maxHp));
      ctx.fillStyle = '#0f172a';
      ctx.fillRect(ux - 14, uy - 23, 28, 6);
      ctx.fillStyle = u.isDefender ? '#38bdf8' : '#f87171';
      ctx.fillRect(ux - 14, uy - 23, 28 * hpRatio, 6);

      ctx.fillStyle = '#ffffff';
      ctx.font = '800 9px Inter, sans-serif';
      ctx.fillText(`${Math.ceil(u.hp)}`, ux, uy - 25);
    }

    // Floating Lane Popups (damage numbers, zaps, bounties)
    for (const p of player.popups) {
      if (p.lanePos === undefined) continue;
      const progress = 1 - p.ttl / p.maxTtl;
      const alpha = Math.min(1, p.ttl * 2.2);
      const px = trackStart + p.lanePos * trackSpan;
      const py = ly + 18 - progress * 20;
      this.drawFloatingBubble(px, py, p.text, p.color, alpha);
    }
  }

  private drawFloatingBubble(
    x: number,
    y: number,
    text: string,
    color: string,
    alpha: number
  ): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.font = '800 11px Inter, sans-serif';
    const textW = ctx.measureText(text).width;
    const boxW = textW + 12;

    ctx.fillStyle = 'rgba(15, 23, 42, 0.92)';
    ctx.beginPath();
    ctx.roundRect(x - boxW / 2, y - 11, boxW, 17, 6);
    ctx.fill();
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.fillStyle = color;
    ctx.textAlign = 'center';
    ctx.fillText(text, x, y + 1);
    ctx.restore();
  }
}
