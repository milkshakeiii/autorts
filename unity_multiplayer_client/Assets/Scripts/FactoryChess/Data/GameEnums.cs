namespace FactoryChess
{
    /// <summary>
    /// Types of buildings that can be placed on the grid.
    /// </summary>
    public enum BuildingType : byte
    {
        Empty = 0,
        ResourceCell = 1,      // Generates raw resources
        SwordFactory = 2,      // Converts resources to swords
        ShieldFactory = 3,     // Converts resources to shields
        CoinFactory = 4,       // Converts resources to coins
        Conveyor = 5,          // Moves items in a direction
        Inserter = 6,          // Transfers items between buildings
        OutputChute = 7        // Exit point for items
    }

    /// <summary>
    /// Types of items that flow through the factory.
    /// </summary>
    public enum ItemType : byte
    {
        None = 0,
        Resource = 1,          // Raw material from resource cells
        Sword = 2,             // Attacks enemy
        Shield = 3,            // Defends self
        Coin = 4               // Currency
    }

    /// <summary>
    /// Cardinal directions for conveyors and inserters.
    /// </summary>
    public enum Direction : byte
    {
        Up = 0,
        Right = 1,
        Down = 2,
        Left = 3
    }

    /// <summary>
    /// Extensions for Direction enum.
    /// </summary>
    public static class DirectionExtensions
    {
        public static (int dx, int dy) ToOffset(this Direction dir)
        {
            return dir switch
            {
                Direction.Up => (0, 1),
                Direction.Right => (1, 0),
                Direction.Down => (0, -1),
                Direction.Left => (-1, 0),
                _ => (0, 0)
            };
        }

        public static Direction Opposite(this Direction dir)
        {
            return (Direction)(((int)dir + 2) % 4);
        }

        public static Direction RotateCW(this Direction dir)
        {
            return (Direction)(((int)dir + 1) % 4);
        }

        public static Direction RotateCCW(this Direction dir)
        {
            return (Direction)(((int)dir + 3) % 4);
        }
    }
}
