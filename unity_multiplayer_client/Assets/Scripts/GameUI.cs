using Unity.Netcode;
using UnityEngine;

/// <summary>
/// Simple test UI for host/join and "click to win" functionality.
/// Uses OnGUI for quick prototyping - replace with proper UI later.
/// </summary>
public class GameUI : MonoBehaviour
{
    private string joinCode = "";
    private string statusMessage = "Not connected";
    private bool isConnecting = false;
    private GameState currentGameState = GameState.WaitingForPlayers;
    private string gameResultMessage = "";

    private void Start()
    {
        // Subscribe to events
        if (RelayManager.Instance != null)
        {
            RelayManager.Instance.OnJoinCodeGenerated += code =>
            {
                statusMessage = $"Hosting! Join code: {code}";
            };
            RelayManager.Instance.OnConnected += () =>
            {
                statusMessage = RelayManager.Instance.IsHost
                    ? $"Hosting. Join code: {RelayManager.Instance.JoinCode}"
                    : "Connected to host!";
                isConnecting = false;
            };
            RelayManager.Instance.OnConnectionFailed += error =>
            {
                statusMessage = $"Error: {error}";
                isConnecting = false;
            };
        }
    }

    private void Update()
    {
        // Track game state
        if (GameManager.Instance != null)
        {
            currentGameState = GameManager.Instance.CurrentState;
        }
    }

    private void OnGUI()
    {
        GUILayout.BeginArea(new Rect(10, 10, 300, 400));

        // Title
        GUILayout.Label("<size=20><b>1v1 Multiplayer Test</b></size>", new GUIStyle(GUI.skin.label) { richText = true });
        GUILayout.Space(10);

        // Status
        GUILayout.Label($"Status: {statusMessage}");
        GUILayout.Label($"Game State: {currentGameState}");

        if (GameManager.Instance != null && NetworkManager.Singleton != null && NetworkManager.Singleton.IsConnectedClient)
        {
            GUILayout.Label($"Players: {GameManager.Instance.PlayerCount}/2");
            GUILayout.Label($"My Client ID: {NetworkManager.Singleton.LocalClientId}");
        }

        GUILayout.Space(10);

        // Show different UI based on connection state
        if (NetworkManager.Singleton == null || (!NetworkManager.Singleton.IsConnectedClient && !isConnecting))
        {
            DrawConnectionUI();
        }
        else if (isConnecting)
        {
            GUILayout.Label("Connecting...");
        }
        else
        {
            DrawGameUI();
        }

        // Result message
        if (!string.IsNullOrEmpty(gameResultMessage))
        {
            GUILayout.Space(20);
            GUILayout.Label($"<size=24><b>{gameResultMessage}</b></size>",
                new GUIStyle(GUI.skin.label) { richText = true });
        }

        GUILayout.EndArea();
    }

    private void DrawConnectionUI()
    {
        GUILayout.Label("<b>Host or Join:</b>", new GUIStyle(GUI.skin.label) { richText = true });

        // Host button
        if (GUILayout.Button("Host Game", GUILayout.Height(40)))
        {
            HostGame();
        }

        GUILayout.Space(10);

        // Join section
        GUILayout.Label("Or join with code:");
        joinCode = GUILayout.TextField(joinCode, 6).ToUpper();

        GUI.enabled = joinCode.Length == 6;
        if (GUILayout.Button("Join Game", GUILayout.Height(40)))
        {
            JoinGame();
        }
        GUI.enabled = true;
    }

    private void DrawGameUI()
    {
        switch (currentGameState)
        {
            case GameState.WaitingForPlayers:
                GUILayout.Label("Waiting for opponent...");
                if (RelayManager.Instance.IsHost && !string.IsNullOrEmpty(RelayManager.Instance.JoinCode))
                {
                    GUILayout.Space(10);
                    GUILayout.Label($"Share this code: <b>{RelayManager.Instance.JoinCode}</b>",
                        new GUIStyle(GUI.skin.label) { richText = true });
                }
                break;

            case GameState.Playing:
                GUILayout.Label("<color=green><b>GAME IN PROGRESS</b></color>",
                    new GUIStyle(GUI.skin.label) { richText = true });
                GUILayout.Space(20);

                // THE STUB: Click to win button
                if (GUILayout.Button("CLICK TO WIN!", GUILayout.Height(60)))
                {
                    ClaimVictory();
                }
                GUILayout.Label("<i>(This is the stub game - first to click wins)</i>",
                    new GUIStyle(GUI.skin.label) { richText = true });
                break;

            case GameState.GameOver:
                GUILayout.Label("<b>GAME OVER</b>", new GUIStyle(GUI.skin.label) { richText = true });

                if (RelayManager.Instance.IsHost)
                {
                    GUILayout.Space(10);
                    if (GUILayout.Button("Play Again", GUILayout.Height(40)))
                    {
                        GameManager.Instance.ResetGame();
                        gameResultMessage = "";
                    }
                }
                break;
        }

        GUILayout.Space(20);
        if (GUILayout.Button("Disconnect"))
        {
            Disconnect();
        }
    }

    private async void HostGame()
    {
        isConnecting = true;
        statusMessage = "Creating game...";
        gameResultMessage = "";

        bool success = await RelayManager.Instance.HostGame(2);
        if (success)
        {
            SubscribeToGameEvents();
        }
    }

    private async void JoinGame()
    {
        isConnecting = true;
        statusMessage = $"Joining {joinCode}...";
        gameResultMessage = "";

        bool success = await RelayManager.Instance.JoinGame(joinCode);
        if (success)
        {
            SubscribeToGameEvents();
        }
    }

    private void SubscribeToGameEvents()
    {
        // Wait for GameManager to be available
        StartCoroutine(WaitForGameManager());
    }

    private System.Collections.IEnumerator WaitForGameManager()
    {
        while (GameManager.Instance == null)
        {
            yield return null;
        }

        GameManager.Instance.OnMatchComplete += result =>
        {
            bool iWon = result.WinnerId == NetworkManager.Singleton.LocalClientId;
            gameResultMessage = iWon ? "YOU WIN!" : "YOU LOSE!";
        };

        GameManager.Instance.OnGameStateChanged += state =>
        {
            if (state == GameState.Playing)
            {
                gameResultMessage = "";
            }
        };
    }

    private void ClaimVictory()
    {
        if (GameManager.Instance != null)
        {
            GameManager.Instance.ClaimVictoryRpc();
        }
    }

    private void Disconnect()
    {
        RelayManager.Instance?.Disconnect();
        statusMessage = "Disconnected";
        gameResultMessage = "";
        currentGameState = GameState.WaitingForPlayers;
    }
}
