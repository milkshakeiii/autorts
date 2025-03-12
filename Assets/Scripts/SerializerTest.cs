using UnityEngine;

public class SerializerTest : MonoBehaviour
{
    // Start is called once before the first execution of Update after the MonoBehaviour is created
    void Start()
    {
        GameState gameState = new GameState()
        {
            height = 10,
            width = 10,
            deck = new Card[]
            {
                new Card()
                {
                    name = "Card 1"
                },
                new Card()
                {
                    name = "Card 2"
                }
            },
            monsters = new Monster[]
            {
                new Monster()
                {
                    position = new Vector2Int(1, 1)
                },
                new Monster()
                {
                    position = new Vector2Int(2, 2)
                }
            },
        };
        string json = JsonUtility.ToJson(gameState);
        Debug.Log(json);
        GameState deserialized = JsonUtility.FromJson<GameState>(json);
        Debug.Log(deserialized.height);
        Debug.Log(deserialized.monsters.Length);
        Debug.Log(deserialized.monsters[0].position);
    }

    // Update is called once per frame
    void Update()
    {
        
    }
}
