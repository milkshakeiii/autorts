using System;
using Unity.Netcode;
using UnityEngine;

/// <summary>
/// Result of a completed match. This interface stays the same
/// regardless of what backend/matchmaking system is used.
/// </summary>
public interface IMatchResult
{
    ulong WinnerId { get; }
    ulong LoserId { get; }
    DateTime CompletedAt { get; }
}

public class MatchResult : IMatchResult
{
    public ulong WinnerId { get; set; }
    public ulong LoserId { get; set; }
    public DateTime CompletedAt { get; set; }
}

public enum GameState
{
    WaitingForPlayers,
    Playing,
    GameOver
}

/// <summary>
/// Manages game state for a 1v1 match.
/// Game logic is decoupled from matchmaking - this doesn't care
/// how players connected, just that they're here.
/// </summary>
public class GameManager : NetworkBehaviour
{
    public static GameManager Instance { get; private set; }

    public event Action<GameState> OnGameStateChanged;
    public event Action<IMatchResult> OnMatchComplete;
    public event Action<int> OnPlayerCountChanged;

    [Header("Settings")]
    [SerializeField] private int requiredPlayers = 2;

    // Synced game state
    private NetworkVariable<GameState> gameState = new NetworkVariable<GameState>(
        GameState.WaitingForPlayers,
        NetworkVariableReadPermission.Everyone,
        NetworkVariableWritePermission.Server
    );

    private NetworkVariable<ulong> winnerId = new NetworkVariable<ulong>(
        0,
        NetworkVariableReadPermission.Everyone,
        NetworkVariableWritePermission.Server
    );

    public GameState CurrentState => gameState.Value;
    public int PlayerCount => NetworkManager.Singleton?.ConnectedClientsIds?.Count ?? 0;
    public bool IsPlaying => gameState.Value == GameState.Playing;

    private void Awake()
    {
        if (Instance != null && Instance != this)
        {
            Destroy(gameObject);
            return;
        }
        Instance = this;
    }

    public override void OnNetworkSpawn()
    {
        base.OnNetworkSpawn();

        gameState.OnValueChanged += HandleGameStateChanged;
        winnerId.OnValueChanged += HandleWinnerChanged;

        if (IsServer)
        {
            NetworkManager.Singleton.OnClientConnectedCallback += OnPlayerConnected;
            NetworkManager.Singleton.OnClientDisconnectCallback += OnPlayerDisconnected;

            // Check if we already have enough players
            CheckPlayerCount();
        }

        Debug.Log($"GameManager spawned. IsServer: {IsServer}, IsClient: {IsClient}");
    }

    public override void OnNetworkDespawn()
    {
        gameState.OnValueChanged -= HandleGameStateChanged;
        winnerId.OnValueChanged -= HandleWinnerChanged;

        if (IsServer && NetworkManager.Singleton != null)
        {
            NetworkManager.Singleton.OnClientConnectedCallback -= OnPlayerConnected;
            NetworkManager.Singleton.OnClientDisconnectCallback -= OnPlayerDisconnected;
        }

        base.OnNetworkDespawn();
    }

    private void OnPlayerConnected(ulong clientId)
    {
        Debug.Log($"Player connected: {clientId}. Total: {PlayerCount}");
        OnPlayerCountChanged?.Invoke(PlayerCount);
        CheckPlayerCount();
    }

    private void OnPlayerDisconnected(ulong clientId)
    {
        Debug.Log($"Player disconnected: {clientId}. Total: {PlayerCount}");
        OnPlayerCountChanged?.Invoke(PlayerCount);

        // If a player disconnects during a game, the other player wins
        if (gameState.Value == GameState.Playing)
        {
            // Find the remaining player
            foreach (var id in NetworkManager.Singleton.ConnectedClientsIds)
            {
                if (id != clientId)
                {
                    DeclareWinner(id, clientId);
                    break;
                }
            }
        }
    }

    private void CheckPlayerCount()
    {
        if (!IsServer) return;

        if (PlayerCount >= requiredPlayers && gameState.Value == GameState.WaitingForPlayers)
        {
            StartGame();
        }
    }

    private void StartGame()
    {
        if (!IsServer) return;

        Debug.Log("Starting game!");
        gameState.Value = GameState.Playing;
    }

    /// <summary>
    /// Called when a player claims victory (stub: "click to win" button).
    /// In a real game, this would be called by game logic when win condition is met.
    /// </summary>
    [Rpc(SendTo.Server)]
    public void ClaimVictoryRpc(RpcParams rpcParams = default)
    {
        if (gameState.Value != GameState.Playing)
        {
            Debug.Log("Cannot claim victory - game not in Playing state");
            return;
        }

        ulong claimingPlayer = rpcParams.Receive.SenderClientId;
        ulong otherPlayer = 0;

        // Find the other player
        foreach (var id in NetworkManager.Singleton.ConnectedClientsIds)
        {
            if (id != claimingPlayer)
            {
                otherPlayer = id;
                break;
            }
        }

        Debug.Log($"Player {claimingPlayer} claims victory over {otherPlayer}");
        DeclareWinner(claimingPlayer, otherPlayer);
    }

    /// <summary>
    /// Server-side method to declare a winner. Can be called by game-specific managers.
    /// </summary>
    public void DeclareWinner(ulong winner, ulong loser)
    {
        if (!IsServer) return;

        winnerId.Value = winner;
        gameState.Value = GameState.GameOver;

        // Create match result
        var result = new MatchResult
        {
            WinnerId = winner,
            LoserId = loser,
            CompletedAt = DateTime.UtcNow
        };

        // Notify all clients about the result
        NotifyMatchCompleteClientRpc(winner, loser);

        Debug.Log($"Game Over! Winner: {winner}, Loser: {loser}");
    }

    [Rpc(SendTo.Everyone)]
    private void NotifyMatchCompleteClientRpc(ulong winner, ulong loser)
    {
        var result = new MatchResult
        {
            WinnerId = winner,
            LoserId = loser,
            CompletedAt = DateTime.UtcNow
        };

        OnMatchComplete?.Invoke(result);

        // Log locally
        bool iWon = winner == NetworkManager.Singleton.LocalClientId;
        Debug.Log(iWon ? "YOU WIN!" : "YOU LOSE!");
    }

    private void HandleGameStateChanged(GameState previous, GameState current)
    {
        Debug.Log($"Game state changed: {previous} -> {current}");
        OnGameStateChanged?.Invoke(current);
    }

    private void HandleWinnerChanged(ulong previous, ulong current)
    {
        if (current != 0)
        {
            Debug.Log($"Winner declared: {current}");
        }
    }

    /// <summary>
    /// Reset game for another round (call from server).
    /// </summary>
    public void ResetGame()
    {
        if (!IsServer) return;

        winnerId.Value = 0;
        gameState.Value = GameState.WaitingForPlayers;
        CheckPlayerCount();
    }
}
