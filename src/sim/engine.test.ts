import { describe, expect, it } from 'vitest';
import {
  createGameState,
  placeBuilding,
  removeBuilding,
  stepSimulationTick,
  updateRealtime,
} from './engine';
import { PuzzleMap } from './types';

const TEST_PUZZLE: PuzzleMap = {
  id: 'test',
  name: 'Test Board',
  description: 'Test',
  startingCoins: 100,
  tiles: [
    { x: 1, y: 2, building: 'ore_node' },
    { x: 6, y: 2, building: 'output_chute' },
    { x: 4, y: 2, building: 'rock' },
  ],
};

describe('FactoryChess 8x8 Hero Mechanics', () => {
  it('Archimedes builds straight-line Momentum and flings over Rocks with Catapult', () => {
    const state = createGameState(TEST_PUZZLE, 'archimedes', 'archimedes');
    // (1,2) is Ore Node, (4,2) is Rock, (6,2) is Output Chute
    // Place Aqueduct at (2,2) -> Right, Catapult at (3,2) -> Right (flings 3 tiles to (6,2) Chute!), OR Mint at (5,2)
    expect(placeBuilding(state, 0, 2, 2, 'arch_aqueduct', 1)).toBe(true);
    expect(placeBuilding(state, 0, 3, 2, 'arch_catapult', 1)).toBe(true);
    expect(placeBuilding(state, 0, 5, 2, 'arch_mint', 1)).toBe(true);

    // Wait: Catapult at (3,2) flings 3 tiles ahead directly to (6,2) Output Chute!
    for (let i = 0; i < 12; i++) {
      stepSimulationTick(state);
    }
    expect(state.players[0].stats.coinsEarned).toBeGreaterThan(0);

    // Refund test: 100% refund
    const beforeRefund = state.players[0].coins;
    expect(removeBuilding(state, 0, 5, 2)).toBe(true);
    expect(state.players[0].coins).toBe(beforeRefund + 7);
  });

  it('Alchemist refines Lead -> Mercury -> Gold via Alembics and heats with Bunsen Furnace', () => {
    const puzzle: PuzzleMap = {
      id: 'alch',
      name: 'Alch',
      description: '',
      startingCoins: 100,
      tiles: [
        { x: 1, y: 3, building: 'ore_node' },
        { x: 4, y: 3, building: 'output_chute' },
      ],
    };
    const state = createGameState(puzzle, 'alchemist', 'alchemist');
    // (2,3) Alembic -> (3,3) Alembic -> (4,3) Chute, with Furnace at (2,2)
    placeBuilding(state, 0, 2, 3, 'alch_alembic', 1);
    placeBuilding(state, 0, 3, 3, 'alch_alembic', 1);
    placeBuilding(state, 0, 2, 2, 'alch_furnace', 1);

    const startCoins = state.players[0].coins;
    for (let i = 0; i < 15; i++) {
      stepSimulationTick(state);
    }
    // T1 -> T2 -> T3 Gold entering chute gives +4 coins plus furnace refine bonuses!
    expect(state.players[0].coins).toBeGreaterThan(startCoins + 4);
  });

  it('Wizard fires Leyline Beams across empty tiles and accumulates Arcane Charge', () => {
    const puzzle: PuzzleMap = {
      id: 'wiz',
      name: 'Wiz',
      description: '',
      startingCoins: 100,
      tiles: [
        { x: 1, y: 1, building: 'ore_node' },
        { x: 6, y: 1, building: 'output_chute' },
      ],
    };
    const state = createGameState(puzzle, 'wizard', 'wizard');
    // Place Prism at (2,1) pointing Right (1) across empty tiles (3,1) and (4,1) into Summon Circle at (5,1) -> Chute (6,1)
    placeBuilding(state, 0, 2, 1, 'wiz_prism', 1);
    placeBuilding(state, 0, 5, 1, 'wiz_circle', 1);

    for (let i = 0; i < 15; i++) {
      stepSimulationTick(state);
    }
    expect(state.players[0].stats.attackersSent).toBeGreaterThan(0);
    // Opponent lane should have a summoned elemental/imp
    expect(state.players[1].laneUnits.length).toBeGreaterThan(0);
  });

  it('Robot stamps Chassis, welds modules inline, and scraps upgraded bots for bonus Coins', () => {
    const puzzle: PuzzleMap = {
      id: 'rob',
      name: 'Rob',
      description: '',
      startingCoins: 100,
      tiles: [
        { x: 1, y: 4, building: 'ore_node' },
        { x: 6, y: 4, building: 'output_chute' },
      ],
    };
    const state = createGameState(puzzle, 'robot', 'robot');
    // (2,4) Stamp -> (3,4) Plater -> (4,4) Welder -> (5,4) Stamp (Scrapper!)
    placeBuilding(state, 0, 2, 4, 'rob_stamp', 1);
    placeBuilding(state, 0, 3, 4, 'rob_plater', 1);
    placeBuilding(state, 0, 4, 4, 'rob_welder', 1);
    placeBuilding(state, 0, 5, 4, 'rob_stamp', 1);

    const coinsBefore = state.players[0].coins;
    for (let i = 0; i < 16; i++) {
      stepSimulationTick(state);
    }
    // Scrapping a [1⚔, 1🛡] bot yields 1 + 2*(1+1) = 5 Coins!
    expect(state.players[0].coins - coinsBefore).toBeGreaterThanOrEqual(5);
  });

  it('Hacker detects Mirrored (x,y) opponent buildings and compiles Stealth Trojans', () => {
    const puzzle: PuzzleMap = {
      id: 'hack',
      name: 'Hack',
      description: '',
      startingCoins: 100,
      tiles: [
        { x: 1, y: 2, building: 'ore_node' },
        { x: 3, y: 2, building: 'output_chute' },
      ],
    };
    const state = createGameState(puzzle, 'hacker', 'archimedes');
    // Opponent builds on (2,2)
    placeBuilding(state, 1, 2, 2, 'arch_phalanx', 1);
    // Hacker builds Exploit Compiler on the mirrored (2,2) tile!
    placeBuilding(state, 0, 2, 2, 'hack_compiler', 1);

    for (let i = 0; i < 12; i++) {
      stepSimulationTick(state);
    }

    // Both players spawned units; Hacker's Trojan should have stealth_trojan trait
    const trojan = state.players[1].laneUnits.find((u) => !u.isDefender);
    expect(trojan).toBeDefined();
    expect(trojan?.trait).toBe('stealth_trojan');

    // Advance realtime so the Stealth Trojan phases past the opponent's Hoplite defender
    for (let i = 0; i < 30; i++) {
      updateRealtime(state, 0.1);
    }
    expect(trojan!.position).toBeGreaterThan(0.2);
  });
});
