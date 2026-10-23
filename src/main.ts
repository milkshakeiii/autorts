import { BotController } from './sim/bot';
import {
  createGameState,
  hasAdjacentFurnace,
  isMirroredCoordinate,
  placeBuilding,
  removeBuilding,
  stepSimulationTick,
  TICK_INTERVAL_SEC,
  updateRealtime,
} from './sim/engine';
import { getBuildingDef, HEROES } from './sim/heroes';
import { generateRandomPuzzle, PUZZLE_MAPS } from './sim/puzzles';
import {
  BuildingKind,
  DIR_NAMES,
  Direction,
  GameState,
  HeroId,
  PuzzleMap,
  rotateCW,
} from './sim/types';
import { GameRenderer, HoverState } from './ui/renderer';

const mainArea = document.getElementById('main-area') as HTMLDivElement;
const canvas = document.getElementById('game-canvas') as HTMLCanvasElement;
const tooltipCard = document.getElementById('tooltip-card') as HTMLDivElement;
const p1Select = document.getElementById('p1-hero') as HTMLSelectElement;
const p2Select = document.getElementById('p2-hero') as HTMLSelectElement;
const modeSelect = document.getElementById('game-mode') as HTMLSelectElement;
const puzzleSelect = document.getElementById('puzzle-select') as HTMLSelectElement;
const btnRestart = document.getElementById('btn-restart') as HTMLButtonElement;
const btnPause = document.getElementById('btn-pause') as HTMLButtonElement;
const btnStep = document.getElementById('btn-step') as HTMLButtonElement;
const btnRotate = document.getElementById('btn-rotate') as HTMLButtonElement;
const rotDisplay = document.getElementById('rot-display') as HTMLSpanElement;
const paletteEl = document.getElementById('palette') as HTMLDivElement;

const renderer = new GameRenderer(canvas);
const bot = new BotController();

let state: GameState;
let activeSlot = 1; // 1..5
let currentRotation: Direction = 1; // Right
let hover: HoverState | null = null;
let paused = false;
let isLeftDragging = false;
let isRightDragging = false;
let tickAccumulator = 0;

function initSelectors(): void {
  const heroIds = Object.keys(HEROES) as HeroId[];
  for (const id of heroIds) {
    const h = HEROES[id];
    p1Select.add(new Option(`${h.avatar} ${h.name} — ${h.title}`, id));
    p2Select.add(new Option(`${h.avatar} ${h.name} — ${h.title}`, id));
  }
  p1Select.value = 'archimedes';
  p2Select.value = 'alchemist';

  for (const p of PUZZLE_MAPS) {
    puzzleSelect.add(new Option(p.name, p.id));
  }
  puzzleSelect.add(new Option('5. 🎲 Random Puzzle Board', 'random'));
}

function getSelectedPuzzle(): PuzzleMap {
  const val = puzzleSelect.value;
  if (val === 'random') {
    return generateRandomPuzzle();
  }
  return PUZZLE_MAPS.find((p) => p.id === val) ?? PUZZLE_MAPS[0];
}

function getActivePlayerForBuild(): 0 | 1 {
  if (modeSelect.value === 'hotseat' && hover?.playerId === 1) {
    return 1;
  }
  return 0;
}

function getSelectedBuildingKind(playerId: 0 | 1 = 0): BuildingKind {
  const hero = HEROES[state.players[playerId].hero];
  return hero.buildings[activeSlot - 1].kind;
}

function rebuildPalette(): void {
  const pId = getActivePlayerForBuild();
  const hero = HEROES[state.players[pId].hero];
  paletteEl.innerHTML = '';

  for (const b of hero.buildings) {
    const btn = document.createElement('button');
    btn.className = `build-btn ${b.slot === activeSlot ? 'active' : ''}`;
    btn.innerHTML = `
      <div class="build-icon">${b.icon}</div>
      <div class="build-info">
        <div class="build-btn-top">
          <span style="color:${b.color}">[${b.slot}] ${b.name}</span>
          <span class="build-cost">${b.cost}🪙</span>
        </div>
        <div class="build-recipe">${b.recipeHint}</div>
        <div class="build-desc">${b.description}</div>
      </div>
    `;
    btn.addEventListener('click', () => {
      activeSlot = b.slot;
      rebuildPalette();
      updateTooltipCard();
    });
    paletteEl.appendChild(btn);
  }
}

function updateTooltipCard(): void {
  rotDisplay.textContent = DIR_NAMES[currentRotation];

  const pId = getActivePlayerForBuild();
  const player = state.players[pId];
  const hero = HEROES[player.hero];
  const selectedDef = hero.buildings[activeSlot - 1];

  if (hover) {
    const hPlayer = state.players[hover.playerId];
    const cell = hPlayer.grid[hover.y][hover.x];
    const ownerLabel = hover.playerId === 0 ? 'Your Grid' : 'Opponent Grid';

    if (cell.building === 'ore_node') {
      tooltipCard.style.borderColor = '#a855f7';
      tooltipCard.innerHTML = `
        <div class="tt-header">
          <div class="tt-title">💎 Crystal Ore Vein <span style="color:#94a3b8;font-size:11px;">(${hover.x},${hover.y})</span></div>
          <span class="tt-badge">Free Spawner</span>
        </div>
        <div class="tt-desc">Automatically pushes 1 raw resource every 2 ticks into any adjacent belt, pipe, prism, or factory you place next to it!</div>
        <div class="tt-status">
          <span>⛏️ Mining Progress: ${cell.progress}/2 ticks</span>
          <span>Place [${selectedDef.name}] next to it!</span>
        </div>
      `;
      return;
    }

    if (cell.building === 'output_chute') {
      tooltipCard.style.borderColor = '#fbbf24';
      tooltipCard.innerHTML = `
        <div class="tt-header">
          <div class="tt-title">🌀 Goal Output Chute <span style="color:#94a3b8;font-size:11px;">(${hover.x},${hover.y})</span></div>
          <span class="tt-badge">All 4 Sides Open</span>
        </div>
        <div class="tt-desc">Feed items into ANY of its 4 sides! 💰 Coins add to your bank, 🛡️ Defenders march to guard your lane, and ⚔️ Attackers invade your opponent's lane!</div>
        <div class="tt-status">
          <span>🪙 Earned: ${hPlayer.stats.coinsEarned}</span>
          <span>⚔️ Sent: ${hPlayer.stats.attackersSent} | 🛡️ Spawned: ${hPlayer.stats.defendersSpawned}</span>
        </div>
      `;
      return;
    }

    if (cell.building === 'rock') {
      tooltipCard.style.borderColor = '#64748b';
      tooltipCard.innerHTML = `
        <div class="tt-header">
          <div class="tt-title">🪨 Impassable Boulder <span style="color:#94a3b8;font-size:11px;">(${hover.x},${hover.y})</span></div>
          <span class="tt-badge">Obstacle</span>
        </div>
        <div class="tt-desc">Blocks standard belts and Wizard laser beams. (Tip: Archimedes' 🏹 Siege Catapult can fling items right over Rocks!)</div>
      `;
      return;
    }

    if (cell.building !== 'empty') {
      const def = getBuildingDef(cell.building)!;
      const heat = hasAdjacentFurnace(hPlayer, hover.x, hover.y);
      const mirrored = isMirroredCoordinate(state, hover.playerId, hover.x, hover.y);
      const itemText = cell.heldItem
        ? `${cell.heldItem.icon} ${cell.heldItem.name} (💨M${cell.heldItem.momentum} • T${cell.heldItem.tier} • ⚡${cell.heldItem.charge})`
        : 'Empty (Waiting for input)';

      let bonusTag = `Aimed: ${DIR_NAMES[cell.rotation]}`;
      if (heat > 0) bonusTag += ` • 🔥 Heated 2× Speed!`;
      if (mirrored && hPlayer.hero === 'hacker') bonusTag += ` • 🎯 MIRROR ACTIVE!`;

      tooltipCard.style.borderColor = def.color;
      tooltipCard.innerHTML = `
        <div class="tt-header">
          <div class="tt-title">${def.icon} ${def.name} <span style="color:#94a3b8;font-size:11px;">(${ownerLabel} ${hover.x},${hover.y})</span></div>
          <span class="tt-badge">${def.recipeHint} • Refund: +${def.cost}🪙</span>
        </div>
        <div class="tt-desc">${def.description}</div>
        <div class="tt-status">
          <span>📦 Holding: ${itemText}</span>
          <span>${bonusTag}</span>
        </div>
      `;
      return;
    }
  }

  // Default: Show Hero guide & currently selected building
  tooltipCard.style.borderColor = hero.accentColor;
  tooltipCard.innerHTML = `
    <div class="tt-header">
      <div class="tt-title">${hero.avatar} ${hero.name} Guide — <span style="color:${selectedDef.color}">${selectedDef.icon} [${selectedDef.slot}] ${selectedDef.name}</span></div>
      <span class="tt-badge">${selectedDef.recipeHint} (${selectedDef.cost}🪙)</span>
    </div>
    <div class="tt-desc">${hero.howToPlay}</div>
    <div class="tt-status">
      <span>🔨 Selected: ${selectedDef.icon} ${selectedDef.name} — ${selectedDef.description}</span>
    </div>
  `;
}

function startNewMatch(): void {
  const p1Hero = p1Select.value as HeroId;
  const p2Hero = p2Select.value as HeroId;
  const puzzle = getSelectedPuzzle();
  state = createGameState(puzzle, p1Hero, p2Hero);
  tickAccumulator = 0;
  rebuildPalette();
  updateTooltipCard();
}

function syncCanvasSize(): void {
  const rect = mainArea.getBoundingClientRect();
  renderer.setSize(rect.width, rect.height);
}

function applyMouseAction(isRemove: boolean): void {
  if (!hover) return;
  const allowedPlayer = modeSelect.value === 'hotseat' ? hover.playerId : 0;
  if (hover.playerId !== allowedPlayer) return;

  if (isRemove) {
    removeBuilding(state, allowedPlayer, hover.x, hover.y);
  } else {
    const kind = getSelectedBuildingKind(allowedPlayer);
    placeBuilding(state, allowedPlayer, hover.x, hover.y, kind, currentRotation);
  }
  updateTooltipCard();
}

canvas.addEventListener('mousemove', (e) => {
  const rect = canvas.getBoundingClientRect();
  const hit = renderer.screenToGrid(e.clientX - rect.left, e.clientY - rect.top);
  const prevPlayer = hover?.playerId;
  hover = hit;
  if (modeSelect.value === 'hotseat' && prevPlayer !== hover?.playerId) {
    rebuildPalette();
  }
  if (isLeftDragging) applyMouseAction(false);
  if (isRightDragging) applyMouseAction(true);
  updateTooltipCard();
});

canvas.addEventListener('mouseleave', () => {
  hover = null;
  updateTooltipCard();
});

canvas.addEventListener('mousedown', (e) => {
  if (e.button === 0) {
    isLeftDragging = true;
    applyMouseAction(false);
  } else if (e.button === 2) {
    isRightDragging = true;
    applyMouseAction(true);
  }
});

window.addEventListener('mouseup', () => {
  isLeftDragging = false;
  isRightDragging = false;
});

canvas.addEventListener('contextmenu', (e) => e.preventDefault());

function rotateSelection(): void {
  currentRotation = rotateCW(currentRotation);
  updateTooltipCard();
}

window.addEventListener('keydown', (e) => {
  if (e.key >= '1' && e.key <= '5') {
    activeSlot = Number(e.key);
    rebuildPalette();
    updateTooltipCard();
  } else if (e.key === 'r' || e.key === 'R') {
    rotateSelection();
  } else if (e.key === ' ') {
    e.preventDefault();
    togglePause();
  }
});

function togglePause(): void {
  paused = !paused;
  btnPause.textContent = paused ? '▶ Resume' : '⏸ Pause';
}

p1Select.addEventListener('change', startNewMatch);
p2Select.addEventListener('change', startNewMatch);
puzzleSelect.addEventListener('change', startNewMatch);
btnRestart.addEventListener('click', startNewMatch);
btnPause.addEventListener('click', togglePause);
btnRotate.addEventListener('click', rotateSelection);
btnStep.addEventListener('click', () => {
  stepSimulationTick(state);
  updateRealtime(state, TICK_INTERVAL_SEC);
  updateTooltipCard();
});

window.addEventListener('resize', syncCanvasSize);

initSelectors();
syncCanvasSize();
startNewMatch();

let lastTime = performance.now();
function loop(now: number): void {
  const dt = Math.min(0.1, (now - lastTime) / 1000);
  lastTime = now;

  if (!paused && state.winner === null) {
    tickAccumulator += dt;
    while (tickAccumulator >= TICK_INTERVAL_SEC) {
      tickAccumulator -= TICK_INTERVAL_SEC;
      stepSimulationTick(state);

      const mode = modeSelect.value;
      if (mode === 'bot-normal') {
        bot.stepBot(state, 1, false);
      } else if (mode === 'bot-hard') {
        bot.stepBot(state, 1, true);
      }
      updateTooltipCard();
    }
    updateRealtime(state, dt);
  }

  const buildOwner = getActivePlayerForBuild();
  renderer.render(state, getSelectedBuildingKind(buildOwner), currentRotation, hover);
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);
