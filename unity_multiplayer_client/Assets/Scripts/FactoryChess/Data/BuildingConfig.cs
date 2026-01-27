using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// ScriptableObject containing balance settings for buildings and gameplay.
    /// </summary>
    [CreateAssetMenu(fileName = "BuildingConfig", menuName = "FactoryChess/Building Config")]
    public class BuildingConfig : ScriptableObject
    {
        [Header("Grid Settings")]
        public int GridWidth = 12;
        public int GridHeight = 12;

        [Header("Economy")]
        public int StartingCoins = 15;

        [Header("Building Costs")]
        public int SwordFactoryCost = 5;
        public int ShieldFactoryCost = 5;
        public int CoinFactoryCost = 8;
        public int ConveyorCost = 1;
        public int InserterCost = 2;

        [Header("Production Settings")]
        [Tooltip("Ticks for resource cell to produce a resource")]
        public int ResourceProductionTicks = 2;

        [Tooltip("Ticks for factory to convert resource to product")]
        public int FactoryProcessingTicks = 4;

        [Tooltip("Ticks for conveyor to move item one cell")]
        public int ConveyorMoveTicks = 2;

        [Tooltip("Ticks for inserter to transfer item")]
        public int InserterTransferTicks = 2;

        [Header("Runner Zone")]
        [Tooltip("Units per second that swords/shields move")]
        public float RunnerSpeed = 0.2f;

        [Tooltip("Distance threshold for collision detection")]
        public float CollisionThreshold = 0.05f;

        [Header("Tick System")]
        [Tooltip("Seconds between simulation ticks")]
        public float TickInterval = 0.5f;

        /// <summary>
        /// Get the cost of a building type.
        /// </summary>
        public int GetBuildingCost(BuildingType type)
        {
            return type switch
            {
                BuildingType.SwordFactory => SwordFactoryCost,
                BuildingType.ShieldFactory => ShieldFactoryCost,
                BuildingType.CoinFactory => CoinFactoryCost,
                BuildingType.Conveyor => ConveyorCost,
                BuildingType.Inserter => InserterCost,
                _ => 0 // Empty, ResourceCell, OutputChute are free/preplaced
            };
        }

        /// <summary>
        /// Check if a building type can be placed by players.
        /// </summary>
        public bool CanPlayerPlace(BuildingType type)
        {
            return type switch
            {
                BuildingType.SwordFactory => true,
                BuildingType.ShieldFactory => true,
                BuildingType.CoinFactory => true,
                BuildingType.Conveyor => true,
                BuildingType.Inserter => true,
                _ => false // ResourceCell and OutputChute are preplaced
            };
        }
    }
}
