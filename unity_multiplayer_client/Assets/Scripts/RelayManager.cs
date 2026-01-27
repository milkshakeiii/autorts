using System;
using System.Threading.Tasks;
using Unity.Netcode;
using Unity.Netcode.Transports.UTP;
using Unity.Networking.Transport.Relay;
using Unity.Services.Authentication;
using Unity.Services.Core;
using Unity.Services.Multiplayer;
using Unity.Services.Relay;
using Unity.Services.Relay.Models;
using UnityEngine;

/// <summary>
/// Handles Unity Relay connections for host/join multiplayer.
/// This can be swapped for Steam P2P later without changing game code.
/// </summary>
public class RelayManager : MonoBehaviour
{
    public static RelayManager Instance { get; private set; }

    public event Action<string> OnJoinCodeGenerated;
    public event Action OnConnected;
    public event Action<string> OnConnectionFailed;

    public string JoinCode { get; private set; }
    public bool IsHost { get; private set; }
    public bool IsConnected { get; private set; }

    private void Awake()
    {
        if (Instance != null && Instance != this)
        {
            Destroy(gameObject);
            return;
        }
        Instance = this;
    }

    private async void Start()
    {
        await InitializeUnityServices();
    }

    private async Task InitializeUnityServices()
    {
        try
        {
            if (UnityServices.State != ServicesInitializationState.Initialized)
            {
                await UnityServices.InitializeAsync();
            }

            if (!AuthenticationService.Instance.IsSignedIn)
            {
                await AuthenticationService.Instance.SignInAnonymouslyAsync();
                Debug.Log($"Signed in as: {AuthenticationService.Instance.PlayerId}");
            }
        }
        catch (Exception e)
        {
            Debug.LogError($"Failed to initialize Unity Services: {e.Message}");
            OnConnectionFailed?.Invoke($"Auth failed: {e.Message}");
        }
    }

    /// <summary>
    /// Host a new game session via Relay.
    /// </summary>
    public async Task<bool> HostGame(int maxPlayers = 2)
    {
        try
        {
            // Ensure services are ready
            if (!AuthenticationService.Instance.IsSignedIn)
            {
                await InitializeUnityServices();
            }

            // Create Relay allocation
            Allocation allocation = await RelayService.Instance.CreateAllocationAsync(maxPlayers - 1);
            JoinCode = await RelayService.Instance.GetJoinCodeAsync(allocation.AllocationId);

            Debug.Log($"Relay allocation created. Join code: {JoinCode}");
            OnJoinCodeGenerated?.Invoke(JoinCode);

            // Configure transport
            var transport = NetworkManager.Singleton.GetComponent<UnityTransport>();
            transport.SetRelayServerData(AllocationUtils.ToRelayServerData(allocation, "dtls"));

            // Start host
            IsHost = true;
            bool started = NetworkManager.Singleton.StartHost();

            if (started)
            {
                IsConnected = true;
                OnConnected?.Invoke();
                Debug.Log("Host started successfully");
            }
            else
            {
                OnConnectionFailed?.Invoke("Failed to start host");
            }

            return started;
        }
        catch (Exception e)
        {
            Debug.LogError($"Failed to host: {e.Message}");
            OnConnectionFailed?.Invoke($"Host failed: {e.Message}");
            return false;
        }
    }

    /// <summary>
    /// Join an existing game session via Relay join code.
    /// </summary>
    public async Task<bool> JoinGame(string joinCode)
    {
        try
        {
            // Ensure services are ready
            if (!AuthenticationService.Instance.IsSignedIn)
            {
                await InitializeUnityServices();
            }

            JoinCode = joinCode.ToUpper().Trim();

            // Join Relay allocation
            JoinAllocation joinAllocation = await RelayService.Instance.JoinAllocationAsync(JoinCode);

            Debug.Log($"Joined Relay allocation: {JoinCode}");

            // Configure transport
            var transport = NetworkManager.Singleton.GetComponent<UnityTransport>();
            transport.SetRelayServerData(AllocationUtils.ToRelayServerData(joinAllocation, "dtls"));

            // Start client
            IsHost = false;
            bool started = NetworkManager.Singleton.StartClient();

            if (started)
            {
                // Connection callback will set IsConnected
                NetworkManager.Singleton.OnClientConnectedCallback += OnClientConnected;
                NetworkManager.Singleton.OnClientDisconnectCallback += OnClientDisconnected;
                Debug.Log("Client connecting...");
            }
            else
            {
                OnConnectionFailed?.Invoke("Failed to start client");
            }

            return started;
        }
        catch (Exception e)
        {
            Debug.LogError($"Failed to join: {e.Message}");
            OnConnectionFailed?.Invoke($"Join failed: {e.Message}");
            return false;
        }
    }

    private void OnClientConnected(ulong clientId)
    {
        if (clientId == NetworkManager.Singleton.LocalClientId)
        {
            IsConnected = true;
            OnConnected?.Invoke();
            Debug.Log($"Client connected with ID: {clientId}");
        }
    }

    private void OnClientDisconnected(ulong clientId)
    {
        if (clientId == NetworkManager.Singleton.LocalClientId)
        {
            IsConnected = false;
            Debug.Log("Disconnected from server");
        }
    }

    /// <summary>
    /// Disconnect and cleanup.
    /// </summary>
    public void Disconnect()
    {
        if (NetworkManager.Singleton != null)
        {
            NetworkManager.Singleton.Shutdown();
        }
        IsConnected = false;
        IsHost = false;
        JoinCode = null;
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
