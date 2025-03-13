using UnityEngine;

[System.Serializable]
public struct TargetSelection
{
    public int requestedCardsFromHand;
    public int requestedCardsFromChain;
    public int requestedPositions;
    public int requestedMonsters;
    public int requestedHeroes;

    public Card[] selectedCardsFromHand;
    public Card[] selectedCardsFromChain;
    public Vector2Int[] selectedPositions;
    public Monster[] targettedMonsters;
    public Hero[] targettedHeroes;

    public TargetSelection(int requestedCardsFromHand, int requestedCardsFromChain, int requestedPositions, int requestedMonsters, int requestedHeroes)
    {
        this.requestedCardsFromHand = requestedCardsFromHand;
        this.requestedCardsFromChain = requestedCardsFromChain;
        this.requestedPositions = requestedPositions;
        this.requestedMonsters = requestedMonsters;
        this.requestedHeroes = requestedHeroes;

        selectedCardsFromHand = new Card[requestedCardsFromHand];
        selectedCardsFromChain = new Card[requestedCardsFromChain];
        selectedPositions = new Vector2Int[requestedPositions];
        for (int i = 0; i < requestedPositions; i++)
        {
            selectedPositions[i] = new Vector2Int(-1, -1);
        }
        targettedMonsters = new Monster[requestedMonsters];
        targettedHeroes = new Hero[requestedHeroes];
    }

    public bool IsComplete()
    {
        bool isComplete = true;
        foreach (Card card in selectedCardsFromHand)
        {
            if (card == null)
            {
                isComplete = false;
                break;
            }
        }
        foreach (Card card in selectedCardsFromChain)
        {
            if (card == null)
            {
                isComplete = false;
                break;
            }
        }
        foreach (Vector2Int position in selectedPositions)
        {
            if (position.x == -1 || position.y == -1)
            {
                isComplete = false;
                break;
            }
        }
        foreach (Monster monster in targettedMonsters)
        {
            if (monster == null)
            {
                isComplete = false;
                break;
            }
        }
        foreach (Hero hero in targettedHeroes)
        {
            if (hero == null)
            {
                isComplete = false;
                break;
            }
        }
        return isComplete;
    }
}