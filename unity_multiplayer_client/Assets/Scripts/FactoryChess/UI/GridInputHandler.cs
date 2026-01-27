using UnityEngine;
using UnityEngine.InputSystem;
using Unity.Netcode;

namespace FactoryChess
{
    /// <summary>
    /// Handles mouse input for building placement on the grid.
    /// </summary>
    public class GridInputHandler : MonoBehaviour
    {
        [Header("References")]
        [SerializeField] private GameHUD gameHUD;
        [SerializeField] private Camera gameCamera;

        [Header("Visual Feedback")]
        [SerializeField] private Color validPlacementColor = new Color(0, 1, 0, 0.5f);
        [SerializeField] private Color invalidPlacementColor = new Color(1, 0, 0, 0.5f);

        private GridRenderer targetGrid;
        private FactoryPlayer localPlayer;
        private GameObject previewObject;
        private SpriteRenderer previewRenderer;

        private void Start()
        {
            if (gameCamera == null)
            {
                gameCamera = Camera.main;
            }

            CreatePreviewObject();
        }

        private void Update()
        {
            // Find local player and their grid if not set
            if (localPlayer == null || targetGrid == null)
            {
                FindLocalPlayerGrid();
            }

            if (localPlayer == null || targetGrid == null || gameHUD == null)
            {
                HidePreview();
                return;
            }

            // Only allow placement during gameplay
            if (GameManager.Instance == null || GameManager.Instance.CurrentState != GameState.Playing)
            {
                HidePreview();
                return;
            }

            UpdatePreview();
            HandleInput();
        }

        private void FindLocalPlayerGrid()
        {
            if (NetworkManager.Singleton == null || !NetworkManager.Singleton.IsConnectedClient)
                return;

            if (FactoryGameManager.Instance == null) return;

            localPlayer = FactoryGameManager.Instance.GetPlayer(NetworkManager.Singleton.LocalClientId);

            if (localPlayer != null)
            {
                // Find the GridRenderer for this player
                var renderers = FindObjectsOfType<GridRenderer>();
                foreach (var renderer in renderers)
                {
                    if (renderer.TargetPlayer == localPlayer)
                    {
                        targetGrid = renderer;
                        break;
                    }
                }
            }
        }

        private void CreatePreviewObject()
        {
            previewObject = new GameObject("BuildingPreview");
            previewRenderer = previewObject.AddComponent<SpriteRenderer>();
            previewRenderer.sortingOrder = 100;
            previewObject.SetActive(false);
        }

        private void UpdatePreview()
        {
            Vector3 mouseWorld = GetMouseWorldPosition();
            var (cellX, cellY) = targetGrid.GetCellFromPosition(mouseWorld);

            if (!targetGrid.IsValidCell(cellX, cellY))
            {
                HidePreview();
                return;
            }

            // Show preview
            previewObject.SetActive(true);
            previewObject.transform.position = targetGrid.GetCellPosition(cellX, cellY);
            previewObject.transform.rotation = Quaternion.Euler(0, 0, -90 * (int)gameHUD.CurrentRotation);

            // Update preview sprite
            previewRenderer.sprite = CreatePreviewSprite(gameHUD.SelectedBuilding);

            // Check if placement is valid
            bool canPlace = localPlayer.CanPlaceBuilding((byte)cellX, (byte)cellY, gameHUD.SelectedBuilding, out _);
            int cost = GetBuildingCost(gameHUD.SelectedBuilding);
            bool canAfford = localPlayer.Coins.Value >= cost;

            previewRenderer.color = (canPlace && canAfford) ? validPlacementColor : invalidPlacementColor;
        }

        private void HidePreview()
        {
            if (previewObject != null)
            {
                previewObject.SetActive(false);
            }
        }

        private void HandleInput()
        {
            var mouse = Mouse.current;
            if (mouse == null) return;

            // Left click to place
            if (mouse.leftButton.wasPressedThisFrame)
            {
                TryPlaceBuilding();
            }

            // Right click to remove
            if (mouse.rightButton.wasPressedThisFrame)
            {
                TryRemoveBuilding();
            }
        }

        private void TryPlaceBuilding()
        {
            Vector3 mouseWorld = GetMouseWorldPosition();
            var (cellX, cellY) = targetGrid.GetCellFromPosition(mouseWorld);

            if (!targetGrid.IsValidCell(cellX, cellY)) return;

            var buildingType = gameHUD.SelectedBuilding;
            var rotation = gameHUD.CurrentRotation;

            // Validate locally first for immediate feedback
            if (!localPlayer.CanPlaceBuilding((byte)cellX, (byte)cellY, buildingType, out string reason))
            {
                Debug.Log($"Cannot place: {reason}");
                return;
            }

            int cost = GetBuildingCost(buildingType);
            if (localPlayer.Coins.Value < cost)
            {
                Debug.Log($"Not enough coins. Need {cost}, have {localPlayer.Coins.Value}");
                return;
            }

            // Send placement request to server
            localPlayer.PlaceBuildingRpc((byte)cellX, (byte)cellY, buildingType, rotation);
        }

        private void TryRemoveBuilding()
        {
            Vector3 mouseWorld = GetMouseWorldPosition();
            var (cellX, cellY) = targetGrid.GetCellFromPosition(mouseWorld);

            if (!targetGrid.IsValidCell(cellX, cellY)) return;

            // Check if there's a building to remove
            var cell = localPlayer.GetCellAt((byte)cellX, (byte)cellY);
            if (cell == null) return;

            // Can't remove preplaced buildings
            if (cell.Value.Building == BuildingType.ResourceCell ||
                cell.Value.Building == BuildingType.OutputChute)
            {
                Debug.Log("Cannot remove preplaced buildings");
                return;
            }

            // Send removal request to server
            localPlayer.RemoveBuildingRpc((byte)cellX, (byte)cellY);
        }

        private Vector3 GetMouseWorldPosition()
        {
            var mouse = Mouse.current;
            if (mouse == null) return Vector3.zero;

            Vector3 mousePos = mouse.position.ReadValue();
            mousePos.z = -gameCamera.transform.position.z;
            return gameCamera.ScreenToWorldPoint(mousePos);
        }

        private int GetBuildingCost(BuildingType type)
        {
            if (FactoryGameManager.Instance?.BuildingConfig != null)
            {
                return FactoryGameManager.Instance.BuildingConfig.GetBuildingCost(type);
            }

            return type switch
            {
                BuildingType.SwordFactory => 5,
                BuildingType.ShieldFactory => 5,
                BuildingType.CoinFactory => 8,
                BuildingType.Conveyor => 1,
                BuildingType.Inserter => 2,
                _ => 0
            };
        }

        private Sprite CreatePreviewSprite(BuildingType type)
        {
            Color color = type switch
            {
                BuildingType.SwordFactory => new Color(0.9f, 0.22f, 0.27f),
                BuildingType.ShieldFactory => new Color(0.27f, 0.48f, 0.62f),
                BuildingType.CoinFactory => new Color(0.96f, 0.64f, 0.38f),
                BuildingType.Conveyor => Color.gray,
                BuildingType.Inserter => Color.cyan,
                _ => Color.white
            };

            int size = 16;
            var tex = new Texture2D(size, size);
            tex.filterMode = FilterMode.Point;

            Color[] pixels = new Color[size * size];
            for (int i = 0; i < pixels.Length; i++)
            {
                pixels[i] = color;
            }

            tex.SetPixels(pixels);
            tex.Apply();

            return Sprite.Create(tex, new Rect(0, 0, size, size), new Vector2(0.5f, 0.5f), 32);
        }

        private void OnDestroy()
        {
            if (previewObject != null)
            {
                Destroy(previewObject);
            }
        }
    }
}
