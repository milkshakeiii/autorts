using System;
using System.Collections.Generic;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Defines a preplaced building in a puzzle configuration.
    /// </summary>
    [Serializable]
    public struct PreplacedBuilding
    {
        public int X;
        public int Y;
        public BuildingType Building;
        public Direction Rotation;
    }

    /// <summary>
    /// ScriptableObject defining a puzzle layout.
    /// </summary>
    [CreateAssetMenu(fileName = "PuzzleConfig", menuName = "FactoryChess/Puzzle Config")]
    public class PuzzleConfig : ScriptableObject
    {
        [Header("Grid Settings")]
        public int GridWidth = 12;
        public int GridHeight = 12;

        [Header("Economy")]
        public int StartingCoins = 15;

        [Header("Layout")]
        [Tooltip("Buildings placed at start of puzzle")]
        public List<PreplacedBuilding> PreplacedBuildings = new List<PreplacedBuilding>();

        [Header("Metadata")]
        public string PuzzleName = "Default Puzzle";
        [TextArea]
        public string Description = "";
        public int Difficulty = 1;

        /// <summary>
        /// Create a default puzzle with standard resource and chute placement.
        /// </summary>
        public static PuzzleConfig CreateDefaultPuzzle()
        {
            var config = CreateInstance<PuzzleConfig>();
            config.PuzzleName = "Standard";
            config.Description = "Standard starting layout with one resource cell and output chute.";

            // Place resource cell at top-left area
            config.PreplacedBuildings.Add(new PreplacedBuilding
            {
                X = 2,
                Y = 9,
                Building = BuildingType.ResourceCell,
                Rotation = Direction.Down
            });

            // Place output chute at bottom-right area
            config.PreplacedBuildings.Add(new PreplacedBuilding
            {
                X = 9,
                Y = 2,
                Building = BuildingType.OutputChute,
                Rotation = Direction.Down
            });

            return config;
        }
    }
}
