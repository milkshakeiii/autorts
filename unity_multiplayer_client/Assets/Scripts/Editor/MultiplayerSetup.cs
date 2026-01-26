using UnityEngine;
using UnityEditor;
using Unity.Netcode;
using System.IO;

/// <summary>
/// Editor script to set up the multiplayer scene correctly.
/// Run via Tools > Multiplayer Setup > Setup Scene
/// </summary>
public class MultiplayerSetup : EditorWindow
{
    [MenuItem("Tools/Multiplayer Setup/Setup Scene")]
    public static void SetupScene()
    {
        Debug.Log("=== Starting Multiplayer Scene Setup ===");

        // Step 1: Create Player prefab
        CreatePlayerPrefab();

        // Step 2: Fix scene structure
        FixSceneStructure();

        // Step 3: Configure NetworkManager
        ConfigureNetworkManager();

        // Save scene
        UnityEditor.SceneManagement.EditorSceneManager.SaveOpenScenes();

        Debug.Log("=== Multiplayer Scene Setup Complete ===");
        EditorUtility.DisplayDialog("Setup Complete",
            "Multiplayer scene has been configured!\n\n" +
            "- Player prefab created in Assets/Prefabs/\n" +
            "- GameManager moved to separate GameObject\n" +
            "- NetworkManager configured with Player prefab\n\n" +
            "Press Play to test!", "OK");
    }

    private static void CreatePlayerPrefab()
    {
        // Ensure Prefabs folder exists
        string prefabFolder = "Assets/Prefabs";
        if (!AssetDatabase.IsValidFolder(prefabFolder))
        {
            AssetDatabase.CreateFolder("Assets", "Prefabs");
        }

        string prefabPath = $"{prefabFolder}/Player.prefab";

        // Check if prefab already exists
        if (AssetDatabase.LoadAssetAtPath<GameObject>(prefabPath) != null)
        {
            Debug.Log("Player prefab already exists, skipping creation");
            return;
        }

        // Create a new GameObject for the prefab
        GameObject playerObj = new GameObject("Player");

        // Add required components
        playerObj.AddComponent<NetworkObject>();
        playerObj.AddComponent<NetworkPlayer>();

        // Save as prefab
        GameObject prefab = PrefabUtility.SaveAsPrefabAsset(playerObj, prefabPath);

        // Clean up scene object
        DestroyImmediate(playerObj);

        Debug.Log($"Created Player prefab at {prefabPath}");
    }

    private static void FixSceneStructure()
    {
        // Find NetworkManager object
        var networkManagerObj = GameObject.Find("NetworkManager");
        if (networkManagerObj == null)
        {
            Debug.LogError("NetworkManager not found in scene!");
            return;
        }

        // Check if it has both NetworkManager and NetworkObject (invalid)
        var netManager = networkManagerObj.GetComponent<NetworkManager>();
        var netObject = networkManagerObj.GetComponent<NetworkObject>();
        var gameManager = networkManagerObj.GetComponent<GameManager>();

        if (netManager != null && netObject != null)
        {
            Debug.Log("Found invalid setup - NetworkManager has NetworkObject. Fixing...");

            // Remove NetworkObject from NetworkManager GameObject
            DestroyImmediate(netObject);

            // If GameManager is on NetworkManager, move it to a new object
            if (gameManager != null)
            {
                DestroyImmediate(gameManager);
                Debug.Log("Removed GameManager from NetworkManager object");
            }
        }

        // Create or find GameState object for GameManager
        var gameStateObj = GameObject.Find("GameState");
        if (gameStateObj == null)
        {
            gameStateObj = new GameObject("GameState");
            Debug.Log("Created GameState GameObject");
        }

        // Ensure GameState has required components
        if (gameStateObj.GetComponent<NetworkObject>() == null)
        {
            gameStateObj.AddComponent<NetworkObject>();
        }
        if (gameStateObj.GetComponent<GameManager>() == null)
        {
            gameStateObj.AddComponent<GameManager>();
        }

        Debug.Log("Scene structure fixed - GameManager is on separate GameState object");
    }

    private static void ConfigureNetworkManager()
    {
        // Find NetworkManager
        var networkManager = Object.FindFirstObjectByType<NetworkManager>();
        if (networkManager == null)
        {
            Debug.LogError("NetworkManager component not found!");
            return;
        }

        // Load Player prefab
        string prefabPath = "Assets/Prefabs/Player.prefab";
        GameObject playerPrefab = AssetDatabase.LoadAssetAtPath<GameObject>(prefabPath);

        if (playerPrefab == null)
        {
            Debug.LogError($"Player prefab not found at {prefabPath}");
            return;
        }

        // Set player prefab on NetworkManager
        networkManager.NetworkConfig.PlayerPrefab = playerPrefab;

        // Mark as dirty so changes are saved
        EditorUtility.SetDirty(networkManager);

        Debug.Log("NetworkManager configured with Player prefab");
    }

    [MenuItem("Tools/Multiplayer Setup/Validate Setup")]
    public static void ValidateSetup()
    {
        bool valid = true;
        string issues = "";

        // Check Player prefab
        var playerPrefab = AssetDatabase.LoadAssetAtPath<GameObject>("Assets/Prefabs/Player.prefab");
        if (playerPrefab == null)
        {
            issues += "- Player prefab missing\n";
            valid = false;
        }
        else if (playerPrefab.GetComponent<NetworkObject>() == null)
        {
            issues += "- Player prefab missing NetworkObject\n";
            valid = false;
        }

        // Check NetworkManager
        var networkManager = Object.FindFirstObjectByType<NetworkManager>();
        if (networkManager == null)
        {
            issues += "- NetworkManager not found in scene\n";
            valid = false;
        }
        else
        {
            if (networkManager.GetComponent<NetworkObject>() != null)
            {
                issues += "- NetworkManager should NOT have NetworkObject component\n";
                valid = false;
            }
            if (networkManager.NetworkConfig.PlayerPrefab == null)
            {
                issues += "- NetworkManager.PlayerPrefab not set\n";
                valid = false;
            }
        }

        // Check GameManager
        var gameManager = Object.FindFirstObjectByType<GameManager>();
        if (gameManager == null)
        {
            issues += "- GameManager not found in scene\n";
            valid = false;
        }
        else if (gameManager.GetComponent<NetworkObject>() == null)
        {
            issues += "- GameManager missing NetworkObject component\n";
            valid = false;
        }

        // Check RelayManager
        var relayManager = Object.FindFirstObjectByType<RelayManager>();
        if (relayManager == null)
        {
            issues += "- RelayManager not found in scene\n";
            valid = false;
        }

        // Check GameUI
        var gameUI = Object.FindFirstObjectByType<GameUI>();
        if (gameUI == null)
        {
            issues += "- GameUI not found in scene\n";
            valid = false;
        }

        if (valid)
        {
            EditorUtility.DisplayDialog("Validation Passed",
                "All multiplayer components are set up correctly!\n\nReady to test.", "OK");
        }
        else
        {
            EditorUtility.DisplayDialog("Validation Failed",
                "Issues found:\n\n" + issues + "\nRun 'Tools > Multiplayer Setup > Setup Scene' to fix.", "OK");
        }
    }
}
