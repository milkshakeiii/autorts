using Unity.Netcode;

namespace FactoryChess
{
    /// <summary>
    /// Represents a single cell in the factory grid.
    /// Stored sparsely - only non-empty cells are in the NetworkList.
    /// </summary>
    public struct GridCell : INetworkSerializable, System.IEquatable<GridCell>
    {
        public byte X;                     // Grid X position (0-11)
        public byte Y;                     // Grid Y position (0-11)
        public BuildingType Building;      // What building is here
        public Direction Rotation;         // Building rotation
        public ItemType HeldItem;          // Item currently on this cell (for conveyors)
        public byte ProcessingProgress;   // 0-255 progress for factories

        public GridCell(byte x, byte y, BuildingType building, Direction rotation = Direction.Up)
        {
            X = x;
            Y = y;
            Building = building;
            Rotation = rotation;
            HeldItem = ItemType.None;
            ProcessingProgress = 0;
        }

        public void NetworkSerialize<T>(BufferSerializer<T> serializer) where T : IReaderWriter
        {
            serializer.SerializeValue(ref X);
            serializer.SerializeValue(ref Y);
            serializer.SerializeValue(ref Building);
            serializer.SerializeValue(ref Rotation);
            serializer.SerializeValue(ref HeldItem);
            serializer.SerializeValue(ref ProcessingProgress);
        }

        public bool Equals(GridCell other)
        {
            return X == other.X && Y == other.Y &&
                   Building == other.Building && Rotation == other.Rotation &&
                   HeldItem == other.HeldItem && ProcessingProgress == other.ProcessingProgress;
        }

        public override bool Equals(object obj) => obj is GridCell other && Equals(other);
        public override int GetHashCode() => (X << 24) | (Y << 16) | ((byte)Building << 8) | (byte)Rotation;

        public static int GetCellIndex(byte x, byte y) => y * 256 + x;
        public int CellIndex => GetCellIndex(X, Y);
    }
}
