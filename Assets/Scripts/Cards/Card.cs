using NUnit.Framework;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.EventSystems;

public enum CardType
{
    Block,
    Invocation,
    Spell,
    Resource
}

[System.Serializable]
public abstract class Card
{
    public abstract CardType GetCardType();

    public abstract string GetName();

    public abstract string GetText();

    public abstract TargetSelection GetTargetSelection();

    public abstract void DoEffect(TargetSelection targets, Hero caster);

    public abstract int GetManaCost();

    public abstract int GetPitchValue();

    public abstract int GetBlockValue();
}