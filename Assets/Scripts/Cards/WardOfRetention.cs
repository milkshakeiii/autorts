using UnityEngine;
using System.Collections.Generic;

public class WardOfRetention : Card
{
    private int version = 0;

    public static List<Card> Versions()
    {
        return new List<Card> { new WardOfRetention(0), new WardOfRetention(1), new WardOfRetention(2) };
    }

    public WardOfRetention(int version)
    {
        this.version = version;
    }

    public override CardType GetCardType()
    {
        return CardType.Block;
    }

    public override string GetName()
    {
        return "Ward of Retention";
    }

    public override string GetText()
    {
        return "Put a card from your hand on the bottom of your deck, then draw a card.";
    }

    public override TargetSelection GetTargetSelection()
    {
        return new TargetSelection(1, 0, 0, 0, 0);
    }

    public override void DoEffect(TargetSelection targets, Hero caster)
    {
        Card card = targets.selectedCardsFromHand[0];
        caster.MoveToBottomOfDeck(card);
        caster.DrawCard();
    }

    public override int GetManaCost()
    {
        return 0;
    }

    public override int GetPitchValue()
    {
        return 1 + version;
    }

    public override int GetBlockValue()
    {
        return 5 - version;
    }
}
