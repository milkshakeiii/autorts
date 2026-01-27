using Unity.Netcode;

namespace FactoryChess
{
    /// <summary>
    /// Represents an entity (sword or shield) in the runner zone.
    /// </summary>
    public struct RunnerEntity : INetworkSerializable, System.IEquatable<RunnerEntity>
    {
        public ushort Id;                  // Unique ID for this entity
        public ItemType Type;              // Sword or Shield
        public float Position;             // 0.0 = start, 1.0 = end of lane
        public bool MovingForward;         // True = toward player (sword), False = away (shield)

        public RunnerEntity(ushort id, ItemType type, bool movingForward)
        {
            Id = id;
            Type = type;
            Position = movingForward ? 0f : 1f;
            MovingForward = movingForward;
        }

        public void NetworkSerialize<T>(BufferSerializer<T> serializer) where T : IReaderWriter
        {
            serializer.SerializeValue(ref Id);
            serializer.SerializeValue(ref Type);
            serializer.SerializeValue(ref Position);
            serializer.SerializeValue(ref MovingForward);
        }

        public bool Equals(RunnerEntity other)
        {
            return Id == other.Id && Type == other.Type &&
                   Position == other.Position && MovingForward == other.MovingForward;
        }

        public override bool Equals(object obj) => obj is RunnerEntity other && Equals(other);
        public override int GetHashCode() => Id;
    }
}
