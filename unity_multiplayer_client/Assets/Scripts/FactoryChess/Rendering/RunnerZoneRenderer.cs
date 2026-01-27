using System.Collections.Generic;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Renders the runner zone lane with swords and shields.
    /// </summary>
    public class RunnerZoneRenderer : MonoBehaviour
    {
        [Header("Configuration")]
        [SerializeField] private float laneLength = 6f;
        [SerializeField] private float laneHeight = 1f;
        [SerializeField] private Vector2 laneOffset = Vector2.zero;

        [Header("Sprites")]
        [SerializeField] private Sprite swordRunnerSprite;
        [SerializeField] private Sprite shieldRunnerSprite;
        [SerializeField] private Sprite laneBackgroundSprite;

        [Header("Colors")]
        [SerializeField] private Color laneBgColor = new Color(0.15f, 0.15f, 0.2f, 1f);
        [SerializeField] private Color laneLineColor = new Color(0.4f, 0.4f, 0.5f, 1f);
        [SerializeField] private Color swordColor = new Color(0.9f, 0.22f, 0.27f);
        [SerializeField] private Color shieldColor = new Color(0.27f, 0.48f, 0.62f);

        [Header("Effects")]
        [SerializeField] private GameObject collisionEffectPrefab;

        private FactoryPlayer targetPlayer;
        private Dictionary<ushort, GameObject> entityObjects = new Dictionary<ushort, GameObject>();
        private GameObject laneBackground;
        private GameObject dangerZone;

        public void Initialize(FactoryPlayer player)
        {
            targetPlayer = player;

            LoadSpritesFromResources();
            CreateLaneBackground();
            RefreshEntities();

            player.OnRunnerZoneChanged += RefreshEntities;
        }

        private void LoadSpritesFromResources()
        {
            // Load runner sprites from Resources if not already assigned
            swordRunnerSprite ??= Resources.Load<Sprite>("FactoryChess/RunnerZone/SwordRunner");
            shieldRunnerSprite ??= Resources.Load<Sprite>("FactoryChess/RunnerZone/ShieldRunner");
        }

        private void OnDestroy()
        {
            if (targetPlayer != null)
            {
                targetPlayer.OnRunnerZoneChanged -= RefreshEntities;
            }
        }

        private void Update()
        {
            if (targetPlayer == null) return;

            // Smooth update entity positions
            UpdateEntityPositions();
        }

        private void CreateLaneBackground()
        {
            if (laneBackground != null) return;

            // Main lane
            laneBackground = new GameObject("LaneBackground");
            laneBackground.transform.SetParent(transform);
            laneBackground.transform.localPosition = new Vector3(
                laneOffset.x + laneLength / 2f,
                laneOffset.y,
                0.1f
            );

            var sr = laneBackground.AddComponent<SpriteRenderer>();
            sr.sprite = CreateLaneSprite();
            sr.color = Color.white;
            sr.sortingOrder = -5;

            // Danger zone indicator (where swords hit)
            dangerZone = new GameObject("DangerZone");
            dangerZone.transform.SetParent(transform);
            dangerZone.transform.localPosition = new Vector3(
                laneOffset.x + laneLength - 0.25f,
                laneOffset.y,
                0.05f
            );

            var dzSr = dangerZone.AddComponent<SpriteRenderer>();
            dzSr.sprite = CreateDangerZoneSprite();
            dzSr.color = new Color(1f, 0f, 0f, 0.3f);
            dzSr.sortingOrder = -4;
        }

        private Sprite CreateLaneSprite()
        {
            int texWidth = 64;
            int texHeight = 16;
            var tex = new Texture2D(texWidth, texHeight);
            tex.filterMode = FilterMode.Point;

            Color[] pixels = new Color[texWidth * texHeight];

            for (int x = 0; x < texWidth; x++)
            {
                for (int y = 0; y < texHeight; y++)
                {
                    bool isBorder = y == 0 || y == texHeight - 1;
                    pixels[y * texWidth + x] = isBorder ? laneLineColor : laneBgColor;
                }
            }

            tex.SetPixels(pixels);
            tex.Apply();

            return Sprite.Create(tex, new Rect(0, 0, texWidth, texHeight),
                new Vector2(0.5f, 0.5f), texWidth / laneLength);
        }

        private Sprite CreateDangerZoneSprite()
        {
            int size = 16;
            var tex = new Texture2D(size, size);
            tex.filterMode = FilterMode.Point;

            Color[] pixels = new Color[size * size];
            for (int i = 0; i < pixels.Length; i++)
            {
                pixels[i] = Color.white;
            }

            tex.SetPixels(pixels);
            tex.Apply();

            return Sprite.Create(tex, new Rect(0, 0, size, size),
                new Vector2(0.5f, 0.5f), size / (laneHeight * 0.5f));
        }

        public void RefreshEntities()
        {
            if (targetPlayer == null) return;

            // Track which entities still exist
            var existingIds = new HashSet<ushort>();

            for (int i = 0; i < targetPlayer.RunnerEntities.Count; i++)
            {
                var entity = targetPlayer.RunnerEntities[i];
                existingIds.Add(entity.Id);

                if (!entityObjects.ContainsKey(entity.Id))
                {
                    CreateEntityObject(entity);
                }
            }

            // Remove objects for entities that no longer exist
            var toRemove = new List<ushort>();
            foreach (var id in entityObjects.Keys)
            {
                if (!existingIds.Contains(id))
                {
                    toRemove.Add(id);
                }
            }

            foreach (var id in toRemove)
            {
                if (entityObjects.TryGetValue(id, out var obj))
                {
                    Destroy(obj);
                }
                entityObjects.Remove(id);
            }
        }

        private void CreateEntityObject(RunnerEntity entity)
        {
            var go = new GameObject($"Runner_{entity.Id}");
            go.transform.SetParent(transform);

            var sr = go.AddComponent<SpriteRenderer>();
            sr.sprite = GetEntitySprite(entity.Type);
            sr.color = entity.Type == ItemType.Sword ? swordColor : shieldColor;
            sr.sortingOrder = 5;

            // Flip shields to face the other way
            if (entity.Type == ItemType.Shield)
            {
                go.transform.localScale = new Vector3(-1, 1, 1);
            }

            entityObjects[entity.Id] = go;
            UpdateEntityPosition(entity, go);
        }

        private void UpdateEntityPositions()
        {
            for (int i = 0; i < targetPlayer.RunnerEntities.Count; i++)
            {
                var entity = targetPlayer.RunnerEntities[i];

                if (entityObjects.TryGetValue(entity.Id, out var obj))
                {
                    UpdateEntityPosition(entity, obj);
                }
            }
        }

        private void UpdateEntityPosition(RunnerEntity entity, GameObject obj)
        {
            float xPos = laneOffset.x + entity.Position * laneLength;
            obj.transform.localPosition = new Vector3(xPos, laneOffset.y, 0);
        }

        private Sprite GetEntitySprite(ItemType type)
        {
            if (type == ItemType.Sword && swordRunnerSprite != null)
                return swordRunnerSprite;
            if (type == ItemType.Shield && shieldRunnerSprite != null)
                return shieldRunnerSprite;

            return CreatePlaceholderEntitySprite(type);
        }

        private Sprite CreatePlaceholderEntitySprite(ItemType type)
        {
            int size = 24;
            var tex = new Texture2D(size, size);
            tex.filterMode = FilterMode.Point;

            Color fillColor = type == ItemType.Sword ?
                new Color(0.9f, 0.22f, 0.27f) :
                new Color(0.27f, 0.48f, 0.62f);

            Color[] pixels = new Color[size * size];

            if (type == ItemType.Sword)
            {
                // Simple sword shape (arrow pointing right)
                for (int x = 0; x < size; x++)
                {
                    for (int y = 0; y < size; y++)
                    {
                        int centerY = size / 2;
                        int dist = Mathf.Abs(y - centerY);
                        bool inBlade = x > 4 && x < size - 4 && dist < 3;
                        bool inTip = x >= size - 4 && dist < (size - x);
                        bool inHilt = x >= 2 && x <= 6 && dist < 5;

                        pixels[y * size + x] = (inBlade || inTip || inHilt) ? fillColor : Color.clear;
                    }
                }
            }
            else
            {
                // Simple shield shape (rounded rectangle)
                for (int x = 0; x < size; x++)
                {
                    for (int y = 0; y < size; y++)
                    {
                        int centerX = size / 2;
                        int centerY = size / 2;
                        float distX = Mathf.Abs(x - centerX) / (float)(size / 2);
                        float distY = Mathf.Abs(y - centerY) / (float)(size / 2);
                        bool inShield = (distX * distX + distY * distY * 0.7f) < 0.8f;

                        pixels[y * size + x] = inShield ? fillColor : Color.clear;
                    }
                }
            }

            tex.SetPixels(pixels);
            tex.Apply();

            return Sprite.Create(tex, new Rect(0, 0, size, size),
                new Vector2(0.5f, 0.5f), size / 0.5f);
        }

        /// <summary>
        /// Play collision effect at a position.
        /// </summary>
        public void PlayCollisionEffect(float position)
        {
            float xPos = laneOffset.x + position * laneLength;
            Vector3 worldPos = transform.TransformPoint(new Vector3(xPos, laneOffset.y, 0));

            if (collisionEffectPrefab != null)
            {
                var effect = Instantiate(collisionEffectPrefab, worldPos, Quaternion.identity);
                Destroy(effect, 1f);
            }
            else
            {
                // Simple particle burst fallback
                Debug.Log($"Collision effect at position {position}");
            }
        }
    }
}
