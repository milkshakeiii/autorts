using System.Collections.Generic;
using UnityEngine;

[System.Serializable]
public class GameState
{
    public int height;
    public int width;

    public Card[] deck;
    public Card[] hand;
    public Card[] discard;
    public Card[] banished;
    public Card arsenal;

    public Monster[] monsters;

    public Hero[] heroes;
}
