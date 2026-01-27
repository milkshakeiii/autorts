using System.Collections.Generic;
using UnityEngine;

namespace FactoryChess
{
    /// <summary>
    /// Renders a player's factory grid using sprite-based visuals.
    /// Reacts to NetworkList changes to update the display.
    /// </summary>
    public class GridRenderer : MonoBehaviour
    {
        [Header("Configuration")]
        [SerializeField] private float cellSize = 0.5f;
        [SerializeField] private Vector2 gridOffset = Vector2.zero;

        [Header("Sprites")]
        [SerializeField] private Sprite emptySprite;
        [SerializeField] private Sprite resourceCellSprite;
        [SerializeField] private Sprite swordFactorySprite;
        [SerializeField] private Sprite shieldFactorySprite;
        [SerializeField] private Sprite coinFactorySprite;
        [SerializeField] private Sprite conveyorSprite;
        [SerializeField] private Sprite inserterSprite;
        [SerializeField] private Sprite outputChuteSprite;

        [Header("Item Sprites")]
        [SerializeField] private Sprite resourceItemSprite;
        [SerializeField] private Sprite swordItemSprite;
        [SerializeField] private Sprite shieldItemSprite;
        [SerializeField] private Sprite coinItemSprite;

        [Header("Colors")]
        [SerializeField] private Color gridLineColor = new Color(0.55f, 0.6f, 0.68f, 0.5f);
        [SerializeField] private Color gridBgColor = new Color(0.17f, 0.18f, 0.26f, 1f);

        private FactoryPlayer targetPlayer;
        private Dictionary<int, GameObject> cellObjects = new Dictionary<int, GameObject>();
        private Dictionary<int, GameObject> itemObjects = new Dictionary<int, GameObject>();
        private GameObject gridBackground;
        private int gridWidth = 12;
        private int gridHeight = 12;

        public FactoryPlayer TargetPlayer => targetPlayer;

        public void Initialize(FactoryPlayer player)
        {
            targetPlayer = player;
            gridWidth = player.GridWidth;
            gridHeight = player.GridHeight;

            LoadSpritesFromResources();
            CreateGridBackground();
            RefreshGrid();

            player.OnGridChanged += RefreshGrid;
        }

        private void LoadSpritesFromResources()
        {
            // Load building sprites from Resources if not already assigned
            resourceCellSprite ??= Resources.Load<Sprite>("FactoryChess/Buildings/ResourceCell");
            swordFactorySprite ??= Resources.Load<Sprite>("FactoryChess/Buildings/SwordFactory");
            shieldFactorySprite ??= Resources.Load<Sprite>("FactoryChess/Buildings/ShieldFactory");
            coinFactorySprite ??= Resources.Load<Sprite>("FactoryChess/Buildings/CoinFactory");
            conveyorSprite ??= Resources.Load<Sprite>("FactoryChess/Buildings/Conveyor");
            inserterSprite ??= Resources.Load<Sprite>("FactoryChess/Buildings/Inserter");
            outputChuteSprite ??= Resources.Load<Sprite>("FactoryChess/Buildings/OutputChute");

            // Load item sprites from Resources if not already assigned
            resourceItemSprite ??= Resources.Load<Sprite>("FactoryChess/Items/Resource");
            swordItemSprite ??= Resources.Load<Sprite>("FactoryChess/Items/Sword");
            shieldItemSprite ??= Resources.Load<Sprite>("FactoryChess/Items/Shield");
            coinItemSprite ??= Resources.Load<Sprite>("FactoryChess/Items/Coin");
        }

        private void OnDestroy()
        {
            if (targetPlayer != null)
            {
                targetPlayer.OnGridChanged -= RefreshGrid;
            }
        }

        private void CreateGridBackground()
        {
            if (gridBackground != null) return;

            gridBackground = new GameObject("GridBackground");
            gridBackground.transform.SetParent(transform);
            gridBackground.transform.localPosition = new Vector3(
                gridOffset.x + (gridWidth * cellSize) / 2f - cellSize / 2f,
                gridOffset.y + (gridHeight * cellSize) / 2f - cellSize / 2f,
                0.1f
            );

            var sr = gridBackground.AddComponent<SpriteRenderer>();
            sr.sprite = CreateGridTexture();
            sr.color = Color.white;
            sr.sortingOrder = -10;
        }

        private Sprite CreateGridTexture()
        {
            int texWidth = gridWidth * 16;
            int texHeight = gridHeight * 16;
            var tex = new Texture2D(texWidth, texHeight);
            tex.filterMode = FilterMode.Point;

            Color[] pixels = new Color[texWidth * texHeight];

            // Fill background
            for (int i = 0; i < pixels.Length; i++)
            {
                pixels[i] = gridBgColor;
            }

            // Draw grid lines
            for (int x = 0; x < texWidth; x++)
            {
                for (int y = 0; y < texHeight; y++)
                {
                    bool isGridLine = (x % 16 == 0) || (y % 16 == 0);
                    if (isGridLine)
                    {
                        pixels[y * texWidth + x] = gridLineColor;
                    }
                }
            }

            tex.SetPixels(pixels);
            tex.Apply();

            return Sprite.Create(tex, new Rect(0, 0, texWidth, texHeight), new Vector2(0.5f, 0.5f), 16f / cellSize);
        }

        public void RefreshGrid()
        {
            if (targetPlayer == null) return;

            // Clear existing objects
            foreach (var obj in cellObjects.Values)
            {
                if (obj != null) Destroy(obj);
            }
            cellObjects.Clear();

            foreach (var obj in itemObjects.Values)
            {
                if (obj != null) Destroy(obj);
            }
            itemObjects.Clear();

            // Create objects for each cell
            for (int i = 0; i < targetPlayer.GridCells.Count; i++)
            {
                var cell = targetPlayer.GridCells[i];
                CreateCellObject(cell);

                if (cell.HeldItem != ItemType.None)
                {
                    CreateItemObject(cell);
                }
            }
        }

        private void CreateCellObject(GridCell cell)
        {
            var go = new GameObject($"Cell_{cell.X}_{cell.Y}");
            go.transform.SetParent(transform);
            go.transform.localPosition = GetCellPosition(cell.X, cell.Y);

            var sr = go.AddComponent<SpriteRenderer>();
            sr.sprite = GetBuildingSprite(cell.Building);
            sr.sortingOrder = 0;

            // Apply rotation
            go.transform.localRotation = Quaternion.Euler(0, 0, -90 * (int)cell.Rotation);

            cellObjects[cell.CellIndex] = go;
        }

        private void CreateItemObject(GridCell cell)
        {
            var go = new GameObject($"Item_{cell.X}_{cell.Y}");
            go.transform.SetParent(transform);
            go.transform.localPosition = GetCellPosition(cell.X, cell.Y) + new Vector3(0, 0, -0.1f);
            go.transform.localScale = Vector3.one * 0.5f;

            var sr = go.AddComponent<SpriteRenderer>();
            sr.sprite = GetItemSprite(cell.HeldItem);
            sr.sortingOrder = 1;

            itemObjects[cell.CellIndex] = go;
        }

        public Vector3 GetCellPosition(int x, int y)
        {
            return new Vector3(
                gridOffset.x + x * cellSize,
                gridOffset.y + y * cellSize,
                0
            );
        }

        public (int x, int y) GetCellFromPosition(Vector3 worldPos)
        {
            Vector3 local = transform.InverseTransformPoint(worldPos);
            int x = Mathf.FloorToInt((local.x - gridOffset.x + cellSize / 2f) / cellSize);
            int y = Mathf.FloorToInt((local.y - gridOffset.y + cellSize / 2f) / cellSize);
            return (x, y);
        }

        public bool IsValidCell(int x, int y)
        {
            return x >= 0 && x < gridWidth && y >= 0 && y < gridHeight;
        }

        private Sprite GetBuildingSprite(BuildingType type)
        {
            return type switch
            {
                BuildingType.ResourceCell => resourceCellSprite ?? CreatePlaceholderSprite(Color.magenta),
                BuildingType.SwordFactory => swordFactorySprite ?? CreatePlaceholderSprite(new Color(0.9f, 0.22f, 0.27f)),
                BuildingType.ShieldFactory => shieldFactorySprite ?? CreatePlaceholderSprite(new Color(0.27f, 0.48f, 0.62f)),
                BuildingType.CoinFactory => coinFactorySprite ?? CreatePlaceholderSprite(new Color(0.96f, 0.64f, 0.38f)),
                BuildingType.Conveyor => conveyorSprite ?? CreatePlaceholderSprite(Color.gray),
                BuildingType.Inserter => inserterSprite ?? CreatePlaceholderSprite(Color.cyan),
                BuildingType.OutputChute => outputChuteSprite ?? CreatePlaceholderSprite(Color.black),
                _ => emptySprite ?? CreatePlaceholderSprite(Color.clear)
            };
        }

        private Sprite GetItemSprite(ItemType type)
        {
            return type switch
            {
                ItemType.Resource => resourceItemSprite ?? CreatePlaceholderSprite(Color.magenta, 8),
                ItemType.Sword => swordItemSprite ?? CreatePlaceholderSprite(Color.red, 8),
                ItemType.Shield => shieldItemSprite ?? CreatePlaceholderSprite(Color.blue, 8),
                ItemType.Coin => coinItemSprite ?? CreatePlaceholderSprite(Color.yellow, 8),
                _ => null
            };
        }

        private Dictionary<Color, Sprite> placeholderCache = new Dictionary<Color, Sprite>();

        private Sprite CreatePlaceholderSprite(Color color, int size = 16)
        {
            // Use cached sprite if available
            if (placeholderCache.TryGetValue(color, out var cached))
            {
                return cached;
            }

            var tex = new Texture2D(size, size);
            tex.filterMode = FilterMode.Point;

            Color[] pixels = new Color[size * size];
            for (int i = 0; i < pixels.Length; i++)
            {
                pixels[i] = color;
            }

            // Add border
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

            var sprite = Sprite.Create(tex, new Rect(0, 0, size, size), new Vector2(0.5f, 0.5f), size / cellSize);
            placeholderCache[color] = sprite;

            return sprite;
        }
    }
}
