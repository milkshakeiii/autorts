#if UNITY_EDITOR
using UnityEditor;
using UnityEngine;
using Unity.Netcode;

namespace FactoryChess.Editor
{
    /// <summary>
    /// Editor utilities for setting up Factory Chess.
    /// </summary>
    public static class FactoryChessEditorSetup
    {
        [MenuItem("FactoryChess/Setup Scene")]
        public static void SetupScene()
        {
            // Create main camera if needed
            var camera = Camera.main;
            if (camera == null)
            {
                var camGO = new GameObject("Main Camera");
                camera = camGO.AddComponent<Camera>();
                camGO.AddComponent<AudioListener>();
                camGO.tag = "MainCamera";
            }

            // Configure camera for 2D top-down view
            camera.orthographic = true;
            camera.orthographicSize = 8;
            camera.transform.position = new Vector3(4, 2, -10);
            camera.backgroundColor = new Color(0.1f, 0.1f, 0.15f);

            // Create NetworkManager if needed
            var networkManager = Object.FindObjectOfType<NetworkManager>();
            if (networkManager == null)
            {
                var nmGO = new GameObject("NetworkManager");
                networkManager = nmGO.AddComponent<NetworkManager>();
                Debug.Log("Created NetworkManager. Don't forget to configure it!");
            }

            // Create FactoryChessSetup
            var setup = Object.FindObjectOfType<FactoryChessSetup>();
            if (setup == null)
            {
                var setupGO = new GameObject("FactoryChessSetup");
                setup = setupGO.AddComponent<FactoryChessSetup>();
            }

            // Create config assets if they don't exist
            CreateConfigAssets();

            Debug.Log("Factory Chess scene setup complete!");
            EditorUtility.SetDirty(camera.gameObject);
        }

        [MenuItem("FactoryChess/Create Config Assets")]
        public static void CreateConfigAssets()
        {
            // Ensure directory exists
            if (!AssetDatabase.IsValidFolder("Assets/ScriptableObjects"))
            {
                AssetDatabase.CreateFolder("Assets", "ScriptableObjects");
            }
            if (!AssetDatabase.IsValidFolder("Assets/ScriptableObjects/FactoryChess"))
            {
                AssetDatabase.CreateFolder("Assets/ScriptableObjects", "FactoryChess");
            }

            // Create BuildingConfig
            if (!AssetDatabase.LoadAssetAtPath<BuildingConfig>("Assets/ScriptableObjects/FactoryChess/BuildingConfig.asset"))
            {
                var buildingConfig = ScriptableObject.CreateInstance<BuildingConfig>();
                AssetDatabase.CreateAsset(buildingConfig, "Assets/ScriptableObjects/FactoryChess/BuildingConfig.asset");
                Debug.Log("Created BuildingConfig asset");
            }

            // Create default PuzzleConfig
            if (!AssetDatabase.LoadAssetAtPath<PuzzleConfig>("Assets/ScriptableObjects/FactoryChess/DefaultPuzzle.asset"))
            {
                var puzzleConfig = ScriptableObject.CreateInstance<PuzzleConfig>();
                puzzleConfig.PuzzleName = "Standard";
                puzzleConfig.Description = "Standard starting layout";
                puzzleConfig.StartingCoins = 15;

                // Add default preplaced buildings
                puzzleConfig.PreplacedBuildings.Add(new PreplacedBuilding
                {
                    X = 2,
                    Y = 9,
                    Building = BuildingType.ResourceCell,
                    Rotation = Direction.Down
                });
                puzzleConfig.PreplacedBuildings.Add(new PreplacedBuilding
                {
                    X = 9,
                    Y = 2,
                    Building = BuildingType.OutputChute,
                    Rotation = Direction.Down
                });

                AssetDatabase.CreateAsset(puzzleConfig, "Assets/ScriptableObjects/FactoryChess/DefaultPuzzle.asset");
                Debug.Log("Created DefaultPuzzle asset");
            }

            AssetDatabase.SaveAssets();
            AssetDatabase.Refresh();
        }

        [MenuItem("FactoryChess/Create Player Prefab")]
        public static void CreatePlayerPrefab()
        {
            // Ensure Prefabs folder exists
            if (!AssetDatabase.IsValidFolder("Assets/Prefabs"))
            {
                AssetDatabase.CreateFolder("Assets", "Prefabs");
            }
            if (!AssetDatabase.IsValidFolder("Assets/Prefabs/FactoryChess"))
            {
                AssetDatabase.CreateFolder("Assets/Prefabs", "FactoryChess");
            }

            // Create player prefab
            var playerGO = new GameObject("FactoryPlayer");
            playerGO.AddComponent<NetworkObject>();
            playerGO.AddComponent<FactoryPlayer>();

            string prefabPath = "Assets/Prefabs/FactoryChess/FactoryPlayer.prefab";
            var prefab = PrefabUtility.SaveAsPrefabAsset(playerGO, prefabPath);
            Object.DestroyImmediate(playerGO);

            Debug.Log($"Created FactoryPlayer prefab at {prefabPath}");
            Debug.Log("Don't forget to assign this prefab to the NetworkManager's Player Prefab!");

            Selection.activeObject = prefab;
        }

        [MenuItem("FactoryChess/Create Sprite Folders")]
        public static void CreateSpriteFolders()
        {
            string[] folders = {
                "Assets/Resources",
                "Assets/Resources/FactoryChess",
                "Assets/Resources/FactoryChess/Buildings",
                "Assets/Resources/FactoryChess/Items",
                "Assets/Resources/FactoryChess/RunnerZone"
            };

            foreach (var folder in folders)
            {
                string parent = System.IO.Path.GetDirectoryName(folder).Replace("\\", "/");
                string name = System.IO.Path.GetFileName(folder);

                if (!AssetDatabase.IsValidFolder(folder))
                {
                    AssetDatabase.CreateFolder(parent, name);
                }
            }

            AssetDatabase.Refresh();
            Debug.Log("Created sprite folders in Resources");
        }

        [MenuItem("FactoryChess/Generate Placeholder Sprites")]
        public static void GeneratePlaceholderSprites()
        {
            CreateSpriteFolders();

            // Building sprites (PascalCase to match Resources.Load paths)
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Buildings/ResourceCell.png", new Color(0.5f, 0, 0.5f), 64, "RC");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Buildings/SwordFactory.png", new Color(0.9f, 0.22f, 0.27f), 64, "SF");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Buildings/ShieldFactory.png", new Color(0.27f, 0.48f, 0.62f), 64, "DF");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Buildings/CoinFactory.png", new Color(0.96f, 0.64f, 0.38f), 64, "CF");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Buildings/Conveyor.png", Color.gray, 64, ">");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Buildings/Inserter.png", Color.cyan, 64, "I");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Buildings/OutputChute.png", new Color(0.2f, 0.2f, 0.2f), 64, "OUT");

            // Item sprites
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Items/Resource.png", new Color(0.5f, 0, 0.5f), 32, "R");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Items/Sword.png", Color.red, 32, "S");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Items/Shield.png", Color.blue, 32, "D");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/Items/Coin.png", Color.yellow, 32, "C");

            // Runner zone sprites
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/RunnerZone/SwordRunner.png", new Color(0.9f, 0.22f, 0.27f), 48, "SW");
            CreatePlaceholderSprite("Assets/Resources/FactoryChess/RunnerZone/ShieldRunner.png", new Color(0.27f, 0.48f, 0.62f), 48, "SH");

            AssetDatabase.Refresh();
            Debug.Log("Generated placeholder sprites in Resources folder");
        }

        private static void CreatePlaceholderSprite(string path, Color fillColor, int size, string label)
        {
            var tex = new Texture2D(size, size);
            tex.filterMode = FilterMode.Point;

            Color[] pixels = new Color[size * size];

            // Fill with color
            for (int i = 0; i < pixels.Length; i++)
            {
                pixels[i] = fillColor;
            }

            // Draw border
            for (int x = 0; x < size; x++)
            {
                pixels[x] = Color.white; // Bottom
                pixels[(size - 1) * size + x] = Color.white; // Top
            }
            for (int y = 0; y < size; y++)
            {
                pixels[y * size] = Color.white; // Left
                pixels[y * size + size - 1] = Color.white; // Right
            }

            tex.SetPixels(pixels);
            tex.Apply();

            // Save as PNG
            byte[] pngData = tex.EncodeToPNG();
            System.IO.File.WriteAllBytes(path, pngData);

            Object.DestroyImmediate(tex);
        }
    }
}
#endif
