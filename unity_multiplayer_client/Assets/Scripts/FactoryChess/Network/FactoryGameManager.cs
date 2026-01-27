using System.Collections.Generic;
using Unity.Netcode;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Manages factory chess game logic, integrating with the base GameManager.
    /// Handles player tracking and win condition detection.
    /// </summary>
    public class FactoryGameManager : NetworkBehaviour
    {
        public static FactoryGameManager Instance { get; private set; }

        [Header("Configuration")]
        [SerializeField] private BuildingConfig buildingConfig;
        [SerializeField] private PuzzleConfig puzzleConfig;

        [Header("References")]
        [SerializeField] private FactorySimulator factorySimulator;
        [SerializeField] private RunnerZoneManager runnerZoneManager;

        // Track factory players by client ID
        private Dictionary<ulong, FactoryPlayer> factoryPlayers = new Dictionary<ulong, FactoryPlayer>();

        public IReadOnlyDictionary<ulong, FactoryPlayer> FactoryPlayers => factoryPlayers;
        public BuildingConfig BuildingConfig => buildingConfig;
        public PuzzleConfig PuzzleConfig => puzzleConfig;

        public event System.Action<ulong> OnPlayerLost;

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

            if (IsServer)
            {
                // Subscribe to game state changes
                if (GameManager.Instance != null)
                {
                    GameManager.Instance.OnGameStateChanged += HandleGameStateChanged;
                }
            }

            Debug.Log($"FactoryGameManager spawned. IsServer: {IsServer}");
        }

        public override void OnNetworkDespawn()
        {
            if (IsServer && GameManager.Instance != null)
            {
                GameManager.Instance.OnGameStateChanged -= HandleGameStateChanged;
            }

            base.OnNetworkDespawn();
        }

        /// <summary>
        /// Register a factory player when they spawn.
        /// </summary>
        public void RegisterFactoryPlayer(ulong clientId, FactoryPlayer player)
        {
            factoryPlayers[clientId] = player;
            Debug.Log($"Registered FactoryPlayer for client {clientId}. Total: {factoryPlayers.Count}");
        }

        /// <summary>
        /// Unregister a factory player when they despawn.
        /// </summary>
        public void UnregisterFactoryPlayer(ulong clientId)
        {
            factoryPlayers.Remove(clientId);
            Debug.Log($"Unregistered FactoryPlayer for client {clientId}. Total: {factoryPlayers.Count}");
        }

        /// <summary>
        /// Get the opponent's FactoryPlayer for a given client.
        /// </summary>
        public FactoryPlayer GetOpponent(ulong clientId)
        {
            foreach (var kvp in factoryPlayers)
            {
                if (kvp.Key != clientId)
                {
                    return kvp.Value;
                }
            }
            return null;
        }

        /// <summary>
        /// Get a player's FactoryPlayer by client ID.
        /// </summary>
        public FactoryPlayer GetPlayer(ulong clientId)
        {
            factoryPlayers.TryGetValue(clientId, out var player);
            return player;
        }

        /// <summary>
        /// Called when a sword reaches the end of a player's runner zone.
        /// That player loses.
        /// </summary>
        public void PlayerHitBySword(ulong losingPlayerId)
        {
            if (!IsServer) return;

            Debug.Log($"Player {losingPlayerId} was hit by a sword!");

            OnPlayerLost?.Invoke(losingPlayerId);

            // Find the winner (the other player)
            ulong winnerId = 0;
            foreach (var clientId in factoryPlayers.Keys)
            {
                if (clientId != losingPlayerId)
                {
                    winnerId = clientId;
                    break;
                }
            }

            // Stop the simulation
            StopFactoryGame();

            // Use the base GameManager to handle the win
            if (GameManager.Instance != null)
            {
                GameManager.Instance.DeclareWinner(winnerId, losingPlayerId);
            }
        }

        private void HandleGameStateChanged(GameState newState)
        {
            if (!IsServer) return;

            switch (newState)
            {
                case GameState.Playing:
                    StartFactoryGame();
                    break;

                case GameState.GameOver:
                    StopFactoryGame();
                    break;

                case GameState.WaitingForPlayers:
                    ResetFactoryGame();
                    break;
            }
        }

        private void StartFactoryGame()
        {
            Debug.Log("Starting factory game simulation");

            if (factorySimulator != null)
            {
                factorySimulator.StartSimulation();
            }

            if (runnerZoneManager != null)
            {
                runnerZoneManager.StartProcessing();
            }
        }

        private void StopFactoryGame()
        {
            Debug.Log("Stopping factory game simulation");

            if (factorySimulator != null)
            {
                factorySimulator.StopSimulation();
            }

            if (runnerZoneManager != null)
            {
                runnerZoneManager.StopProcessing();
            }
        }

        private void ResetFactoryGame()
        {
            Debug.Log("Resetting factory game");
            // Players will be reinitialized when they spawn
        }
    }
}
