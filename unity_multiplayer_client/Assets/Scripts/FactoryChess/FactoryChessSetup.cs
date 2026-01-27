using Unity.Netcode;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Sets up the Factory Chess game scene and manages player visualization.
    /// Attach this to a GameObject in the scene.
    /// </summary>
    public class FactoryChessSetup : MonoBehaviour
    {
        [Header("Configuration")]
        [SerializeField] private BuildingConfig buildingConfig;
        [SerializeField] private PuzzleConfig puzzleConfig;

        [Header("Layout")]
        [SerializeField] private float playerGridSpacing = 8f;
        [SerializeField] private Vector2 leftPlayerOffset = new Vector2(-4f, 0f);
        [SerializeField] private Vector2 runnerZoneOffset = new Vector2(0f, -4f);

        [Header("Prefabs (Optional)")]
        [SerializeField] private GameObject gridRendererPrefab;
        [SerializeField] private GameObject runnerZoneRendererPrefab;

        private FactoryGameManager factoryGameManager;
        private FactorySimulator factorySimulator;
        private RunnerZoneManager runnerZoneManager;
        private GameHUD gameHUD;
        private GridInputHandler inputHandler;

        private void Awake()
        {
            SetupManagers();
        }

        private void Start()
        {
            SetupUI();

            // Subscribe to network events
            if (NetworkManager.Singleton != null)
            {
                NetworkManager.Singleton.OnClientConnectedCallback += OnClientConnected;
                NetworkManager.Singleton.OnClientDisconnectCallback += OnClientDisconnected;
            }
        }

        private void SetupManagers()
        {
            // Create FactoryGameManager if not exists
            factoryGameManager = FindObjectOfType<FactoryGameManager>();
            if (factoryGameManager == null)
            {
                var go = new GameObject("FactoryGameManager");
                factoryGameManager = go.AddComponent<FactoryGameManager>();
                go.AddComponent<NetworkObject>();
            }

            // Create FactorySimulator
            factorySimulator = FindObjectOfType<FactorySimulator>();
            if (factorySimulator == null)
            {
                var go = new GameObject("FactorySimulator");
                go.transform.SetParent(factoryGameManager.transform);
                factorySimulator = go.AddComponent<FactorySimulator>();
            }

            // Create RunnerZoneManager
            runnerZoneManager = FindObjectOfType<RunnerZoneManager>();
            if (runnerZoneManager == null)
            {
                var go = new GameObject("RunnerZoneManager");
                go.transform.SetParent(factoryGameManager.transform);
                runnerZoneManager = go.AddComponent<RunnerZoneManager>();
            }
        }

        private void SetupUI()
        {
            // Create GameHUD
            gameHUD = FindObjectOfType<GameHUD>();
            if (gameHUD == null)
            {
                var go = new GameObject("GameHUD");
                gameHUD = go.AddComponent<GameHUD>();
            }

            // Create GridInputHandler
            inputHandler = FindObjectOfType<GridInputHandler>();
            if (inputHandler == null)
            {
                var go = new GameObject("GridInputHandler");
                inputHandler = go.AddComponent<GridInputHandler>();
            }
        }

        private void OnClientConnected(ulong clientId)
        {
            Debug.Log($"FactoryChessSetup: Client {clientId} connected");

            // Wait a frame for the player object to spawn
            StartCoroutine(SetupPlayerVisualsDelayed(clientId));
        }

        private System.Collections.IEnumerator SetupPlayerVisualsDelayed(ulong clientId)
        {
            // Wait for FactoryPlayer to be registered
            float timeout = 5f;
            float elapsed = 0f;

            while (elapsed < timeout)
            {
                if (FactoryGameManager.Instance != null)
                {
                    var player = FactoryGameManager.Instance.GetPlayer(clientId);
                    if (player != null)
                    {
                        SetupPlayerVisuals(clientId, player);
                        yield break;
                    }
                }

                yield return null;
                elapsed += Time.deltaTime;
            }

            Debug.LogWarning($"Timeout waiting for FactoryPlayer for client {clientId}");
        }

        private void SetupPlayerVisuals(ulong clientId, FactoryPlayer player)
        {
            // Determine if this is player 1 or player 2 based on client ID
            int playerIndex = 0;
            foreach (var kvp in FactoryGameManager.Instance.FactoryPlayers)
            {
                if (kvp.Key == clientId) break;
                playerIndex++;
            }

            // Calculate position
            float xOffset = leftPlayerOffset.x + (playerIndex * playerGridSpacing);
            Vector3 gridPosition = new Vector3(xOffset, 0, 0);

            // Create grid renderer
            var gridGO = new GameObject($"GridRenderer_Player{clientId}");
            gridGO.transform.position = gridPosition;
            var gridRenderer = gridGO.AddComponent<GridRenderer>();
            gridRenderer.Initialize(player);

            // Create runner zone renderer
            Vector3 runnerPosition = gridPosition + new Vector3(runnerZoneOffset.x, runnerZoneOffset.y, 0);
            var runnerGO = new GameObject($"RunnerZoneRenderer_Player{clientId}");
            runnerGO.transform.position = runnerPosition;
            var runnerRenderer = runnerGO.AddComponent<RunnerZoneRenderer>();
            runnerRenderer.Initialize(player);

            // Add player label
            CreatePlayerLabel(gridPosition, clientId, playerIndex);

            Debug.Log($"Created visuals for player {clientId} at position {gridPosition}");
        }

        private void CreatePlayerLabel(Vector3 position, ulong clientId, int playerIndex)
        {
            var go = new GameObject($"PlayerLabel_{clientId}");
            go.transform.position = position + new Vector3(3f, 7f, 0);

            var textMesh = go.AddComponent<TextMesh>();
            bool isLocal = NetworkManager.Singleton != null && clientId == NetworkManager.Singleton.LocalClientId;
            textMesh.text = isLocal ? "YOU" : "OPPONENT";
            textMesh.fontSize = 48;
            textMesh.characterSize = 0.1f;
            textMesh.anchor = TextAnchor.MiddleCenter;
            textMesh.alignment = TextAlignment.Center;
            textMesh.color = isLocal ? Color.green : Color.red;
        }

        private void OnClientDisconnected(ulong clientId)
        {
            Debug.Log($"FactoryChessSetup: Client {clientId} disconnected");

            // Clean up player visuals
            var gridRenderer = GameObject.Find($"GridRenderer_Player{clientId}");
            if (gridRenderer != null) Destroy(gridRenderer);

            var runnerRenderer = GameObject.Find($"RunnerZoneRenderer_Player{clientId}");
            if (runnerRenderer != null) Destroy(runnerRenderer);

            var label = GameObject.Find($"PlayerLabel_{clientId}");
            if (label != null) Destroy(label);
        }

        private void OnDestroy()
        {
            if (NetworkManager.Singleton != null)
            {
                NetworkManager.Singleton.OnClientConnectedCallback -= OnClientConnected;
                NetworkManager.Singleton.OnClientDisconnectCallback -= OnClientDisconnected;
            }
        }
    }
}
