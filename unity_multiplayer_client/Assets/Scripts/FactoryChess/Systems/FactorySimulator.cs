using System.Collections.Generic;
using Unity.Netcode;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Server-side tick-based factory processing system.
    /// Handles resource generation, factory production, and item movement.
    /// </summary>
    public class FactorySimulator : NetworkBehaviour
    {
        [Header("Configuration")]
        [SerializeField] private BuildingConfig buildingConfig;

        private float tickTimer;
        private bool isRunning;

        private float TickInterval => buildingConfig != null ? buildingConfig.TickInterval : 0.5f;
        private int ResourceProductionTicks => buildingConfig != null ? buildingConfig.ResourceProductionTicks : 2;
        private int FactoryProcessingTicks => buildingConfig != null ? buildingConfig.FactoryProcessingTicks : 4;
        private int ConveyorMoveTicks => buildingConfig != null ? buildingConfig.ConveyorMoveTicks : 2;

        public void StartSimulation()
        {
            if (!IsServer) return;
            isRunning = true;
            tickTimer = 0f;
            Debug.Log("Factory simulation started");
        }

        public void StopSimulation()
        {
            if (!IsServer) return;
            isRunning = false;
            Debug.Log("Factory simulation stopped");
        }

        private void Update()
        {
            if (!IsServer || !isRunning) return;

            tickTimer += Time.deltaTime;

            if (tickTimer >= TickInterval)
            {
                tickTimer -= TickInterval;
                ProcessTick();
            }
        }

        private void ProcessTick()
        {
            if (FactoryGameManager.Instance == null) return;

            foreach (var kvp in FactoryGameManager.Instance.FactoryPlayers)
            {
                ProcessPlayerFactory(kvp.Key, kvp.Value);
            }
        }

        private void ProcessPlayerFactory(ulong clientId, FactoryPlayer player)
        {
            // Increment tick counter
            player.TickCounter.Value++;

            // Build a snapshot of the grid for processing
            var cells = new Dictionary<int, GridCell>();
            for (int i = 0; i < player.GridCells.Count; i++)
            {
                var cell = player.GridCells[i];
                cells[cell.CellIndex] = cell;
            }

            // Process in order: Resource Cells → Factories → Conveyors → Inserters → Output Chutes
            ProcessResourceCells(player, cells);
            ProcessFactories(player, cells);
            ProcessConveyors(player, cells);
            ProcessInserters(player, cells);
            ProcessOutputChutes(player, cells, clientId);
        }

        private void ProcessResourceCells(FactoryPlayer player, Dictionary<int, GridCell> cells)
        {
            var updatedCells = new List<GridCell>();

            foreach (var cell in cells.Values)
            {
                if (cell.Building != BuildingType.ResourceCell) continue;

                var updated = cell;

                // If no item is being held, generate one
                if (cell.HeldItem == ItemType.None)
                {
                    updated.ProcessingProgress++;

                    if (updated.ProcessingProgress >= ResourceProductionTicks)
                    {
                        updated.HeldItem = ItemType.Resource;
                        updated.ProcessingProgress = 0;
                    }

                    updatedCells.Add(updated);
                }
            }

            foreach (var cell in updatedCells)
            {
                player.UpdateCell(cell);
            }
        }

        private void ProcessFactories(FactoryPlayer player, Dictionary<int, GridCell> cells)
        {
            var updatedCells = new List<GridCell>();

            foreach (var cell in cells.Values)
            {
                if (cell.Building != BuildingType.SwordFactory &&
                    cell.Building != BuildingType.ShieldFactory &&
                    cell.Building != BuildingType.CoinFactory)
                    continue;

                var updated = cell;

                // Factory has a resource and is processing
                if (cell.HeldItem == ItemType.Resource)
                {
                    updated.ProcessingProgress++;

                    if (updated.ProcessingProgress >= FactoryProcessingTicks)
                    {
                        // Convert resource to product
                        updated.HeldItem = cell.Building switch
                        {
                            BuildingType.SwordFactory => ItemType.Sword,
                            BuildingType.ShieldFactory => ItemType.Shield,
                            BuildingType.CoinFactory => ItemType.Coin,
                            _ => ItemType.None
                        };
                        updated.ProcessingProgress = 0;
                    }

                    updatedCells.Add(updated);
                }
            }

            foreach (var cell in updatedCells)
            {
                player.UpdateCell(cell);
            }
        }

        private void ProcessConveyors(FactoryPlayer player, Dictionary<int, GridCell> cells)
        {
            // Conveyors move items in their facing direction
            // Process in reverse direction order to prevent double-moving
            var conveyors = new List<GridCell>();

            foreach (var cell in cells.Values)
            {
                if (cell.Building == BuildingType.Conveyor && cell.HeldItem != ItemType.None)
                {
                    conveyors.Add(cell);
                }
            }

            // Sort by position based on direction (process destination cells first)
            // This prevents items from moving multiple cells in one tick

            foreach (var cell in conveyors)
            {
                var updated = cell;
                updated.ProcessingProgress++;

                if (updated.ProcessingProgress >= ConveyorMoveTicks)
                {
                    // Try to move item to next cell
                    var (dx, dy) = cell.Rotation.ToOffset();
                    byte nextX = (byte)(cell.X + dx);
                    byte nextY = (byte)(cell.Y + dy);
                    int nextIndex = GridCell.GetCellIndex(nextX, nextY);

                    if (cells.TryGetValue(nextIndex, out var nextCell))
                    {
                        // Can only move to empty conveyors or accepting buildings
                        if (CanAcceptItem(nextCell))
                        {
                            // Move item
                            var targetCell = nextCell;
                            targetCell.HeldItem = cell.HeldItem;
                            player.UpdateCell(targetCell);
                            cells[nextIndex] = targetCell;

                            updated.HeldItem = ItemType.None;
                            updated.ProcessingProgress = 0;
                        }
                        // Else item is blocked, keep waiting
                    }
                    else
                    {
                        // No cell there, item falls off (destroyed)
                        updated.HeldItem = ItemType.None;
                        updated.ProcessingProgress = 0;
                    }
                }

                player.UpdateCell(updated);
                cells[cell.CellIndex] = updated;
            }
        }

        private void ProcessInserters(FactoryPlayer player, Dictionary<int, GridCell> cells)
        {
            // Inserters grab from behind and place in front
            foreach (var cell in cells.Values)
            {
                if (cell.Building != BuildingType.Inserter) continue;

                var (dx, dy) = cell.Rotation.ToOffset();

                // Source is behind the inserter
                byte sourceX = (byte)(cell.X - dx);
                byte sourceY = (byte)(cell.Y - dy);
                int sourceIndex = GridCell.GetCellIndex(sourceX, sourceY);

                // Destination is in front of the inserter
                byte destX = (byte)(cell.X + dx);
                byte destY = (byte)(cell.Y + dy);
                int destIndex = GridCell.GetCellIndex(destX, destY);

                if (!cells.TryGetValue(sourceIndex, out var sourceCell)) continue;
                if (!cells.TryGetValue(destIndex, out var destCell)) continue;

                // Check if source has an item and dest can accept
                if (sourceCell.HeldItem != ItemType.None && CanAcceptItem(destCell))
                {
                    // Transfer item
                    var updatedDest = destCell;
                    updatedDest.HeldItem = sourceCell.HeldItem;
                    player.UpdateCell(updatedDest);
                    cells[destIndex] = updatedDest;

                    var updatedSource = sourceCell;
                    updatedSource.HeldItem = ItemType.None;
                    player.UpdateCell(updatedSource);
                    cells[sourceIndex] = updatedSource;
                }
            }
        }

        private void ProcessOutputChutes(FactoryPlayer player, Dictionary<int, GridCell> cells, ulong clientId)
        {
            foreach (var cell in cells.Values)
            {
                if (cell.Building != BuildingType.OutputChute) continue;
                if (cell.HeldItem == ItemType.None) continue;

                var item = cell.HeldItem;

                // Clear the item from the chute
                var updated = cell;
                updated.HeldItem = ItemType.None;
                player.UpdateCell(updated);

                // Process the output
                switch (item)
                {
                    case ItemType.Sword:
                        // Sword goes to OPPONENT's runner zone
                        var opponent = FactoryGameManager.Instance.GetOpponent(clientId);
                        if (opponent != null)
                        {
                            opponent.AddRunnerEntity(ItemType.Sword, movingForward: true);
                        }
                        break;

                    case ItemType.Shield:
                        // Shield goes to OUR runner zone, moving backward (defending)
                        player.AddRunnerEntity(ItemType.Shield, movingForward: false);
                        break;

                    case ItemType.Coin:
                        // Coin adds to our balance
                        player.AddCoins(1);
                        break;
                }
            }
        }

        private bool CanAcceptItem(GridCell cell)
        {
            // Can only accept if no item is currently held
            if (cell.HeldItem != ItemType.None) return false;

            return cell.Building switch
            {
                BuildingType.Conveyor => true,
                BuildingType.OutputChute => true,
                BuildingType.SwordFactory => true,
                BuildingType.ShieldFactory => true,
                BuildingType.CoinFactory => true,
                _ => false
            };
        }
    }
}
