using System.Collections.Generic;
using Unity.Netcode;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Per-player NetworkBehaviour containing factory grid and runner zone state.
    /// Each player has their own FactoryPlayer instance.
    /// </summary>
    public class FactoryPlayer : NetworkBehaviour
    {
        [Header("Configuration")]
        [SerializeField] private BuildingConfig buildingConfig;
        [SerializeField] private PuzzleConfig puzzleConfig;

        // Network synchronized state
        public NetworkList<GridCell> GridCells { get; private set; }
        public NetworkList<RunnerEntity> RunnerEntities { get; private set; }

        public NetworkVariable<int> Coins { get; private set; } = new NetworkVariable<int>(
            0,
            NetworkVariableReadPermission.Everyone,
            NetworkVariableWritePermission.Server
        );

        public NetworkVariable<uint> TickCounter { get; private set; } = new NetworkVariable<uint>(
            0,
            NetworkVariableReadPermission.Everyone,
            NetworkVariableWritePermission.Server
        );

        // Local lookup cache for grid cells (rebuilt from NetworkList)
        private Dictionary<int, int> cellIndexLookup = new Dictionary<int, int>();

        // Runner entity ID counter (server only)
        private ushort nextRunnerEntityId = 1;

        // Events for UI/rendering updates
        public event System.Action OnGridChanged;
        public event System.Action OnRunnerZoneChanged;
        public event System.Action<int> OnCoinsChanged;

        public int GridWidth => puzzleConfig != null ? puzzleConfig.GridWidth : 12;
        public int GridHeight => puzzleConfig != null ? puzzleConfig.GridHeight : 12;

        private void Awake()
        {
            GridCells = new NetworkList<GridCell>();
            RunnerEntities = new NetworkList<RunnerEntity>();
        }

        public override void OnNetworkSpawn()
        {
            base.OnNetworkSpawn();

            // Subscribe to changes
            GridCells.OnListChanged += HandleGridChanged;
            RunnerEntities.OnListChanged += HandleRunnerZoneChanged;
            Coins.OnValueChanged += HandleCoinsChanged;

            if (IsServer)
            {
                InitializeGrid();
            }

            // Build initial lookup cache
            RebuildCellLookup();

            // Register with FactoryGameManager
            if (FactoryGameManager.Instance != null)
            {
                FactoryGameManager.Instance.RegisterFactoryPlayer(OwnerClientId, this);
            }

            Debug.Log($"FactoryPlayer spawned for client {OwnerClientId}. IsOwner: {IsOwner}, IsServer: {IsServer}");
        }

        public override void OnNetworkDespawn()
        {
            GridCells.OnListChanged -= HandleGridChanged;
            RunnerEntities.OnListChanged -= HandleRunnerZoneChanged;
            Coins.OnValueChanged -= HandleCoinsChanged;

            // Unregister from FactoryGameManager
            if (FactoryGameManager.Instance != null)
            {
                FactoryGameManager.Instance.UnregisterFactoryPlayer(OwnerClientId);
            }

            base.OnNetworkDespawn();
        }

        /// <summary>
        /// Initialize grid with starting coins and preplaced buildings.
        /// </summary>
        private void InitializeGrid()
        {
            if (!IsServer) return;

            // Set starting coins
            int startCoins = puzzleConfig != null ? puzzleConfig.StartingCoins :
                            (buildingConfig != null ? buildingConfig.StartingCoins : 15);
            Coins.Value = startCoins;

            // Clear any existing cells
            GridCells.Clear();

            // Place preplaced buildings from puzzle config
            if (puzzleConfig != null)
            {
                foreach (var preplaced in puzzleConfig.PreplacedBuildings)
                {
                    var cell = new GridCell(
                        (byte)preplaced.X,
                        (byte)preplaced.Y,
                        preplaced.Building,
                        preplaced.Rotation
                    );
                    GridCells.Add(cell);
                }
            }
            else
            {
                // Default layout: resource cell at (2,9), output chute at (9,2)
                GridCells.Add(new GridCell(2, 9, BuildingType.ResourceCell, Direction.Down));
                GridCells.Add(new GridCell(9, 2, BuildingType.OutputChute, Direction.Down));
            }

            Debug.Log($"Grid initialized with {GridCells.Count} preplaced buildings");
        }

        /// <summary>
        /// Client requests to place a building.
        /// </summary>
        [Rpc(SendTo.Server)]
        public void PlaceBuildingRpc(byte x, byte y, BuildingType buildingType, Direction rotation)
        {
            if (!CanPlaceBuilding(x, y, buildingType, out string reason))
            {
                Debug.Log($"Cannot place building: {reason}");
                return;
            }

            int cost = buildingConfig != null ? buildingConfig.GetBuildingCost(buildingType) : GetDefaultCost(buildingType);

            if (Coins.Value < cost)
            {
                Debug.Log($"Not enough coins. Have {Coins.Value}, need {cost}");
                return;
            }

            // Deduct cost
            Coins.Value -= cost;

            // Remove existing cell at this position if any
            RemoveCellAt(x, y);

            // Add new cell
            var cell = new GridCell(x, y, buildingType, rotation);
            GridCells.Add(cell);

            Debug.Log($"Placed {buildingType} at ({x},{y}) rotation {rotation}. Coins remaining: {Coins.Value}");
        }

        /// <summary>
        /// Client requests to remove a building.
        /// </summary>
        [Rpc(SendTo.Server)]
        public void RemoveBuildingRpc(byte x, byte y)
        {
            int cellIndex = GridCell.GetCellIndex(x, y);

            for (int i = 0; i < GridCells.Count; i++)
            {
                var cell = GridCells[i];
                if (cell.CellIndex == cellIndex)
                {
                    // Cannot remove preplaced buildings
                    if (cell.Building == BuildingType.ResourceCell || cell.Building == BuildingType.OutputChute)
                    {
                        Debug.Log("Cannot remove preplaced buildings");
                        return;
                    }

                    // Refund half the cost
                    int cost = buildingConfig != null ? buildingConfig.GetBuildingCost(cell.Building) : GetDefaultCost(cell.Building);
                    Coins.Value += cost / 2;

                    GridCells.RemoveAt(i);
                    Debug.Log($"Removed building at ({x},{y}). Refunded {cost / 2} coins.");
                    return;
                }
            }
        }

        /// <summary>
        /// Check if a building can be placed at the given position.
        /// </summary>
        public bool CanPlaceBuilding(byte x, byte y, BuildingType buildingType, out string reason)
        {
            reason = "";

            // Check bounds
            if (x >= GridWidth || y >= GridHeight)
            {
                reason = "Out of bounds";
                return false;
            }

            // Check if player can place this building type
            if (buildingConfig != null && !buildingConfig.CanPlayerPlace(buildingType))
            {
                reason = "Cannot place this building type";
                return false;
            }

            // Check if cell is already occupied by a non-removable building
            int cellIndex = GridCell.GetCellIndex(x, y);
            for (int i = 0; i < GridCells.Count; i++)
            {
                var cell = GridCells[i];
                if (cell.CellIndex == cellIndex)
                {
                    if (cell.Building == BuildingType.ResourceCell || cell.Building == BuildingType.OutputChute)
                    {
                        reason = "Cannot build on preplaced buildings";
                        return false;
                    }
                    // Can replace other buildings
                    break;
                }
            }

            return true;
        }

        /// <summary>
        /// Get cell at position, or null if empty.
        /// </summary>
        public GridCell? GetCellAt(byte x, byte y)
        {
            int cellIndex = GridCell.GetCellIndex(x, y);

            if (cellIndexLookup.TryGetValue(cellIndex, out int listIndex))
            {
                if (listIndex < GridCells.Count)
                {
                    var cell = GridCells[listIndex];
                    if (cell.CellIndex == cellIndex)
                    {
                        return cell;
                    }
                }
            }

            // Fallback to linear search if lookup is stale
            for (int i = 0; i < GridCells.Count; i++)
            {
                if (GridCells[i].CellIndex == cellIndex)
                {
                    return GridCells[i];
                }
            }

            return null;
        }

        /// <summary>
        /// Update a cell in the grid (server only).
        /// </summary>
        public void UpdateCell(GridCell updatedCell)
        {
            if (!IsServer) return;

            int cellIndex = updatedCell.CellIndex;

            for (int i = 0; i < GridCells.Count; i++)
            {
                if (GridCells[i].CellIndex == cellIndex)
                {
                    GridCells[i] = updatedCell;
                    return;
                }
            }

            // Cell doesn't exist, add it
            GridCells.Add(updatedCell);
        }

        /// <summary>
        /// Add a runner entity to this player's zone (server only).
        /// </summary>
        public void AddRunnerEntity(ItemType type, bool movingForward)
        {
            if (!IsServer) return;

            var entity = new RunnerEntity(nextRunnerEntityId++, type, movingForward);
            RunnerEntities.Add(entity);

            Debug.Log($"Added runner entity {entity.Id}: {type}, forward={movingForward}");
        }

        /// <summary>
        /// Update a runner entity's position (server only).
        /// </summary>
        public void UpdateRunnerEntity(int index, RunnerEntity entity)
        {
            if (!IsServer) return;
            if (index >= 0 && index < RunnerEntities.Count)
            {
                RunnerEntities[index] = entity;
            }
        }

        /// <summary>
        /// Remove a runner entity by index (server only).
        /// </summary>
        public void RemoveRunnerEntity(int index)
        {
            if (!IsServer) return;
            if (index >= 0 && index < RunnerEntities.Count)
            {
                RunnerEntities.RemoveAt(index);
            }
        }

        /// <summary>
        /// Add coins to this player (server only).
        /// </summary>
        public void AddCoins(int amount)
        {
            if (!IsServer) return;
            Coins.Value += amount;
        }

        private void RemoveCellAt(byte x, byte y)
        {
            int cellIndex = GridCell.GetCellIndex(x, y);

            for (int i = 0; i < GridCells.Count; i++)
            {
                if (GridCells[i].CellIndex == cellIndex)
                {
                    GridCells.RemoveAt(i);
                    return;
                }
            }
        }

        private void RebuildCellLookup()
        {
            cellIndexLookup.Clear();
            for (int i = 0; i < GridCells.Count; i++)
            {
                cellIndexLookup[GridCells[i].CellIndex] = i;
            }
        }

        private void HandleGridChanged(NetworkListEvent<GridCell> changeEvent)
        {
            RebuildCellLookup();
            OnGridChanged?.Invoke();
        }

        private void HandleRunnerZoneChanged(NetworkListEvent<RunnerEntity> changeEvent)
        {
            OnRunnerZoneChanged?.Invoke();
        }

        private void HandleCoinsChanged(int previousValue, int newValue)
        {
            OnCoinsChanged?.Invoke(newValue);
        }

        private int GetDefaultCost(BuildingType type)
        {
            return type switch
            {
                BuildingType.SwordFactory => 5,
                BuildingType.ShieldFactory => 5,
                BuildingType.CoinFactory => 8,
                BuildingType.Conveyor => 1,
                BuildingType.Inserter => 2,
                _ => 0
            };
        }

        /// <summary>
        /// Notify clients about a collision effect.
        /// </summary>
        [Rpc(SendTo.Everyone)]
        public void OnRunnerCollisionClientRpc(float position)
        {
            // Trigger visual effect at collision position
            Debug.Log($"Collision at position {position}");
        }
    }
}
