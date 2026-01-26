using Unity.Collections;
using Unity.Netcode;
using UnityEngine;

/// <summary>
/// Networked player object. Minimal for now - expand with actual game logic later.
/// This prefab gets spawned for each connected player.
/// </summary>
public class NetworkPlayer : NetworkBehaviour
{
    // Synced player data - expand as needed
    public NetworkVariable<FixedString64Bytes> PlayerName = new NetworkVariable<FixedString64Bytes>(
        default,
        NetworkVariableReadPermission.Everyone,
        NetworkVariableWritePermission.Owner
    );

    public override void OnNetworkSpawn()
    {
        base.OnNetworkSpawn();

        if (IsOwner)
        {
            // Set initial player name
            PlayerName.Value = $"Player_{OwnerClientId}";
            Debug.Log($"Local player spawned: {PlayerName.Value}");
        }
        else
        {
            Debug.Log($"Remote player spawned: Client {OwnerClientId}");
        }
    }

    public override void OnNetworkDespawn()
    {
        Debug.Log($"Player despawned: {OwnerClientId}");
        base.OnNetworkDespawn();
    }
}
