using System.Collections.Generic;
using UnityEngine;

[System.Serializable]
public class GameState
{
    public int height;
    public int width;

    public Monster[] monsters;

    public Hero[] heroes;
}
