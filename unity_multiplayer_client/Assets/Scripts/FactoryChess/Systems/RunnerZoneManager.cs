using System.Collections.Generic;
using Unity.Netcode;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Server-side runner zone combat resolution.
    /// Handles sword/shield movement and collision detection.
    /// </summary>
    public class RunnerZoneManager : NetworkBehaviour
    {
        [Header("Configuration")]
        [SerializeField] private BuildingConfig buildingConfig;

        private bool isRunning;

        private float RunnerSpeed => buildingConfig != null ? buildingConfig.RunnerSpeed : 0.2f;
        private float CollisionThreshold => buildingConfig != null ? buildingConfig.CollisionThreshold : 0.05f;

        public void StartProcessing()
        {
            if (!IsServer) return;
            isRunning = true;
            Debug.Log("Runner zone processing started");
        }

        public void StopProcessing()
        {
            if (!IsServer) return;
            isRunning = false;
            Debug.Log("Runner zone processing stopped");
        }

        private void Update()
        {
            if (!IsServer || !isRunning) return;
            if (FactoryGameManager.Instance == null) return;

            float deltaTime = Time.deltaTime;

            foreach (var kvp in FactoryGameManager.Instance.FactoryPlayers)
            {
                ProcessRunnerZone(kvp.Key, kvp.Value, deltaTime);
            }
        }

        private void ProcessRunnerZone(ulong clientId, FactoryPlayer player, float deltaTime)
        {
            var entitiesToRemove = new List<int>();
            var collisionPairs = new List<(int swordIndex, int shieldIndex)>();

            // Move all entities
            for (int i = 0; i < player.RunnerEntities.Count; i++)
            {
                var entity = player.RunnerEntities[i];

                // Move entity
                float direction = entity.MovingForward ? 1f : -1f;
                entity.Position += direction * RunnerSpeed * deltaTime;

                // Check if entity has left the zone
                if (entity.Position >= 1f)
                {
                    if (entity.Type == ItemType.Sword)
                    {
                        // Sword reached the end - this player loses!
                        Debug.Log($"Sword reached end for player {clientId}!");
                        FactoryGameManager.Instance.PlayerHitBySword(clientId);
                        return; // Game is over
                    }
                    else
                    {
                        // Shield went off the end (shouldn't happen, but cleanup)
                        entitiesToRemove.Add(i);
                    }
                }
                else if (entity.Position <= 0f)
                {
                    if (entity.Type == ItemType.Shield)
                    {
                        // Shield successfully deployed to defense position
                        // Keep it at position 0
                        entity.Position = 0f;
                    }
                    else
                    {
                        // Sword went backwards off the zone (shouldn't happen)
                        entitiesToRemove.Add(i);
                    }
                }

                player.UpdateRunnerEntity(i, entity);
            }

            // Check for collisions between swords and shields
            for (int i = 0; i < player.RunnerEntities.Count; i++)
            {
                var entityA = player.RunnerEntities[i];
                if (entityA.Type != ItemType.Sword) continue;

                for (int j = 0; j < player.RunnerEntities.Count; j++)
                {
                    if (i == j) continue;

                    var entityB = player.RunnerEntities[j];
                    if (entityB.Type != ItemType.Shield) continue;

                    // Check collision
                    float distance = Mathf.Abs(entityA.Position - entityB.Position);
                    if (distance < CollisionThreshold)
                    {
                        collisionPairs.Add((i, j));
                    }
                }
            }

            // Process collisions - add all involved entities to removal list
            foreach (var (swordIndex, shieldIndex) in collisionPairs)
            {
                if (!entitiesToRemove.Contains(swordIndex))
                {
                    entitiesToRemove.Add(swordIndex);

                    // Get position for visual effect
                    var sword = player.RunnerEntities[swordIndex];
                    player.OnRunnerCollisionClientRpc(sword.Position);
                }

                if (!entitiesToRemove.Contains(shieldIndex))
                {
                    entitiesToRemove.Add(shieldIndex);
                }
            }

            // Remove entities in reverse order to maintain indices
            entitiesToRemove.Sort();
            for (int i = entitiesToRemove.Count - 1; i >= 0; i--)
            {
                player.RemoveRunnerEntity(entitiesToRemove[i]);
            }
        }
    }
}
