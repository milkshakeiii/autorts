using UnityEngine;
using UnityEngine.UI;
using UnityEngine.InputSystem;
using TMPro;
using Unity.Netcode;

namespace FactoryChess
{
    /// <summary>
    /// Main game HUD showing coins, building selection, and game state.
    /// </summary>
    public class GameHUD : MonoBehaviour
    {
        [Header("References")]
        [SerializeField] private Canvas canvas;
        [SerializeField] private BuildingConfig buildingConfig;

        [Header("UI Elements")]
        [SerializeField] private TextMeshProUGUI coinsText;
        [SerializeField] private TextMeshProUGUI gameStateText;
        [SerializeField] private Transform buildingPaletteContainer;
        [SerializeField] private GameObject buildingButtonPrefab;

        [Header("Selection")]
        [SerializeField] private Image selectedBuildingIcon;
        [SerializeField] private TextMeshProUGUI selectedBuildingName;
        [SerializeField] private TextMeshProUGUI rotationText;
        [SerializeField] private TextMeshProUGUI resultText;

        private FactoryPlayer localPlayer;
        private BuildingType selectedBuilding = BuildingType.Conveyor;
        private Direction currentRotation = Direction.Right;

        public BuildingType SelectedBuilding => selectedBuilding;
        public Direction CurrentRotation => currentRotation;

        public event System.Action<BuildingType> OnBuildingSelected;
        public event System.Action<Direction> OnRotationChanged;

        private void Start()
        {
            CreateUI();

            if (GameManager.Instance != null)
            {
                GameManager.Instance.OnGameStateChanged += UpdateGameState;
                GameManager.Instance.OnMatchComplete += HandleMatchComplete;
            }
        }

        private void Update()
        {
            // Find local player if not set
            if (localPlayer == null)
            {
                FindLocalPlayer();
            }

            var keyboard = Keyboard.current;
            if (keyboard == null) return;

            // Handle rotation input
            if (keyboard.rKey.wasPressedThisFrame)
            {
                RotateBuilding();
            }

            // Number keys for quick building selection
            if (keyboard.digit1Key.wasPressedThisFrame) SelectBuilding(BuildingType.Conveyor);
            if (keyboard.digit2Key.wasPressedThisFrame) SelectBuilding(BuildingType.Inserter);
            if (keyboard.digit3Key.wasPressedThisFrame) SelectBuilding(BuildingType.SwordFactory);
            if (keyboard.digit4Key.wasPressedThisFrame) SelectBuilding(BuildingType.ShieldFactory);
            if (keyboard.digit5Key.wasPressedThisFrame) SelectBuilding(BuildingType.CoinFactory);
        }

        private void FindLocalPlayer()
        {
            if (NetworkManager.Singleton == null || !NetworkManager.Singleton.IsConnectedClient)
                return;

            if (FactoryGameManager.Instance == null) return;

            var player = FactoryGameManager.Instance.GetPlayer(NetworkManager.Singleton.LocalClientId);
            if (player != null)
            {
                localPlayer = player;
                localPlayer.OnCoinsChanged += UpdateCoinsDisplay;
                UpdateCoinsDisplay(localPlayer.Coins.Value);
            }
        }

        private void CreateUI()
        {
            if (canvas == null)
            {
                // Create canvas if not assigned
                var canvasGO = new GameObject("GameHUD_Canvas");
                canvas = canvasGO.AddComponent<Canvas>();
                canvas.renderMode = RenderMode.ScreenSpaceOverlay;

                var scaler = canvasGO.AddComponent<CanvasScaler>();
                scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize;
                scaler.referenceResolution = new Vector2(1920, 1080);
                scaler.matchWidthOrHeight = 0.5f;

                canvasGO.AddComponent<GraphicRaycaster>();
            }

            CreateCoinsDisplay();
            CreateBuildingPalette();
            CreateSelectionDisplay();
            CreateGameStateDisplay();
        }

        private void CreateCoinsDisplay()
        {
            if (coinsText != null) return;

            var go = new GameObject("CoinsText");
            go.transform.SetParent(canvas.transform);

            var rect = go.AddComponent<RectTransform>();
            rect.anchorMin = new Vector2(0, 1);
            rect.anchorMax = new Vector2(0, 1);
            rect.pivot = new Vector2(0, 1);
            rect.anchoredPosition = new Vector2(20, -20);
            rect.sizeDelta = new Vector2(200, 40);

            coinsText = go.AddComponent<TextMeshProUGUI>();
            coinsText.text = "Coins: 0";
            coinsText.fontSize = 24;
            coinsText.color = new Color(0.96f, 0.64f, 0.38f);
        }

        private void CreateBuildingPalette()
        {
            if (buildingPaletteContainer != null) return;

            var container = new GameObject("BuildingPalette");
            container.transform.SetParent(canvas.transform);

            var rect = container.AddComponent<RectTransform>();
            rect.anchorMin = new Vector2(0, 0);
            rect.anchorMax = new Vector2(0, 0);
            rect.pivot = new Vector2(0, 0);
            rect.anchoredPosition = new Vector2(20, 20);
            rect.sizeDelta = new Vector2(500, 60);

            var layout = container.AddComponent<HorizontalLayoutGroup>();
            layout.spacing = 10;
            layout.childAlignment = TextAnchor.MiddleLeft;
            layout.childForceExpandWidth = false;
            layout.childForceExpandHeight = false;

            buildingPaletteContainer = container.transform;

            // Create buttons for each building type
            CreateBuildingButton(BuildingType.Conveyor, "1: Belt", Color.gray);
            CreateBuildingButton(BuildingType.Inserter, "2: Arm", Color.cyan);
            CreateBuildingButton(BuildingType.SwordFactory, "3: Sword", new Color(0.9f, 0.22f, 0.27f));
            CreateBuildingButton(BuildingType.ShieldFactory, "4: Shield", new Color(0.27f, 0.48f, 0.62f));
            CreateBuildingButton(BuildingType.CoinFactory, "5: Coin", new Color(0.96f, 0.64f, 0.38f));
        }

        private void CreateBuildingButton(BuildingType type, string label, Color color)
        {
            var go = new GameObject($"Button_{type}");
            go.transform.SetParent(buildingPaletteContainer, false);

            var rect = go.AddComponent<RectTransform>();
            rect.sizeDelta = new Vector2(90, 50);

            // Add LayoutElement to ensure proper sizing in layout group
            var layoutElement = go.AddComponent<LayoutElement>();
            layoutElement.minWidth = 90;
            layoutElement.minHeight = 50;
            layoutElement.preferredWidth = 90;
            layoutElement.preferredHeight = 50;

            var image = go.AddComponent<Image>();
            image.color = color;

            var button = go.AddComponent<Button>();
            button.onClick.AddListener(() => SelectBuilding(type));

            // Add cost label
            var textGO = new GameObject("Text");
            textGO.transform.SetParent(go.transform, false);

            var textRect = textGO.AddComponent<RectTransform>();
            textRect.anchorMin = Vector2.zero;
            textRect.anchorMax = Vector2.one;
            textRect.sizeDelta = Vector2.zero;
            textRect.anchoredPosition = Vector2.zero;

            var text = textGO.AddComponent<TextMeshProUGUI>();
            int cost = buildingConfig != null ? buildingConfig.GetBuildingCost(type) : GetDefaultCost(type);
            text.text = $"{label} ${cost}";
            text.fontSize = 14;
            text.alignment = TextAlignmentOptions.Center;
            text.color = Color.white;
            text.enableWordWrapping = false;
            text.overflowMode = TextOverflowModes.Overflow;
        }

        private void CreateSelectionDisplay()
        {
            if (selectedBuildingName != null) return;

            var go = new GameObject("SelectionDisplay");
            go.transform.SetParent(canvas.transform);

            var rect = go.AddComponent<RectTransform>();
            rect.anchorMin = new Vector2(0, 0);
            rect.anchorMax = new Vector2(0, 0);
            rect.pivot = new Vector2(0, 0);
            rect.anchoredPosition = new Vector2(20, 110);
            rect.sizeDelta = new Vector2(300, 30);

            selectedBuildingName = go.AddComponent<TextMeshProUGUI>();
            selectedBuildingName.fontSize = 18;
            selectedBuildingName.color = Color.white;

            UpdateSelectionDisplay();
        }

        private void CreateGameStateDisplay()
        {
            if (gameStateText != null) return;

            var go = new GameObject("GameStateText");
            go.transform.SetParent(canvas.transform);

            var rect = go.AddComponent<RectTransform>();
            rect.anchorMin = new Vector2(0.5f, 1);
            rect.anchorMax = new Vector2(0.5f, 1);
            rect.pivot = new Vector2(0.5f, 1);
            rect.anchoredPosition = new Vector2(0, -20);
            rect.sizeDelta = new Vector2(400, 40);

            gameStateText = go.AddComponent<TextMeshProUGUI>();
            gameStateText.fontSize = 28;
            gameStateText.alignment = TextAlignmentOptions.Center;
            gameStateText.color = Color.white;

            UpdateGameState(GameManager.Instance?.CurrentState ?? GameState.WaitingForPlayers);
        }

        public void SelectBuilding(BuildingType type)
        {
            selectedBuilding = type;
            UpdateSelectionDisplay();
            OnBuildingSelected?.Invoke(type);
        }

        public void RotateBuilding()
        {
            currentRotation = currentRotation.RotateCW();
            UpdateSelectionDisplay();
            OnRotationChanged?.Invoke(currentRotation);
        }

        private void UpdateSelectionDisplay()
        {
            if (selectedBuildingName == null) return;

            int cost = buildingConfig != null ? buildingConfig.GetBuildingCost(selectedBuilding) : GetDefaultCost(selectedBuilding);
            string directionStr = currentRotation switch
            {
                Direction.Up => "Up",
                Direction.Right => "Right",
                Direction.Down => "Down",
                Direction.Left => "Left",
                _ => ""
            };

            selectedBuildingName.text = $"Selected: {selectedBuilding} (${cost}) | Rotation: {directionStr} [R to rotate]";
        }

        private void UpdateCoinsDisplay(int coins)
        {
            if (coinsText != null)
            {
                coinsText.text = $"Coins: {coins}";
            }
        }

        private void UpdateGameState(GameState state)
        {
            if (gameStateText == null) return;

            gameStateText.text = state switch
            {
                GameState.WaitingForPlayers => "Waiting for opponent...",
                GameState.Playing => "GAME ON!",
                GameState.GameOver => "GAME OVER",
                _ => ""
            };

            gameStateText.color = state switch
            {
                GameState.WaitingForPlayers => Color.yellow,
                GameState.Playing => Color.green,
                GameState.GameOver => Color.red,
                _ => Color.white
            };

            // Hide result text when starting new game
            if (state == GameState.Playing && resultText != null)
            {
                resultText.gameObject.SetActive(false);
            }
        }

        private void HandleMatchComplete(IMatchResult result)
        {
            if (resultText == null)
            {
                CreateResultDisplay();
            }

            bool won = result.WinnerId == NetworkManager.Singleton.LocalClientId;
            resultText.text = won ? "YOU WIN!" : "YOU LOSE!";
            resultText.color = won ? Color.green : Color.red;
            resultText.gameObject.SetActive(true);
        }

        private void CreateResultDisplay()
        {
            var go = new GameObject("ResultText");
            go.transform.SetParent(canvas.transform);

            var rect = go.AddComponent<RectTransform>();
            rect.anchorMin = new Vector2(0.5f, 0.5f);
            rect.anchorMax = new Vector2(0.5f, 0.5f);
            rect.pivot = new Vector2(0.5f, 0.5f);
            rect.anchoredPosition = Vector2.zero;
            rect.sizeDelta = new Vector2(400, 100);

            resultText = go.AddComponent<TextMeshProUGUI>();
            resultText.fontSize = 72;
            resultText.alignment = TextAlignmentOptions.Center;
            resultText.fontStyle = FontStyles.Bold;
        }

        private int GetDefaultCost(BuildingType type)
        {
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

        private void OnDestroy()
        {
            if (localPlayer != null)
            {
                localPlayer.OnCoinsChanged -= UpdateCoinsDisplay;
            }

            if (GameManager.Instance != null)
            {
                GameManager.Instance.OnGameStateChanged -= UpdateGameState;
                GameManager.Instance.OnMatchComplete -= HandleMatchComplete;
            }
        }
    }
}
