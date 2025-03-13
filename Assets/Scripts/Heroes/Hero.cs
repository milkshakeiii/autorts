using JetBrains.Annotations;
using Steamworks;
using System;
using System.Runtime.InteropServices;
using UnityEngine;

[System.Serializable]
public class Hero
{
    public Vector2Int position;

    public Card[] deck; // top to bottom
    public Card[] hand; // unordered
    public Card[] discard; // top to bottom
    public Card[] banished; // unordered
    public Card[] chain; // left to right
    public Card arsenal;

    public int maxHealth;
    public int damage;
    public int mana;

    private Card[] ArrayWithoutCard(Card[] array, int index)
    {
        Card[] newArray = new Card[array.Length - 1];
        int newArrayIndex = 0;
        for (int i = 0; i < array.Length; i++)
        {
            if (i != index)
            {
                newArray[newArrayIndex] = array[i];
                newArrayIndex++;
            }
        }
        return newArray;
    }

    private Card[] AppendToArray(Card[] array, Card card)
    {
        Card[] newArray = new Card[array.Length + 1];
        for (int i = 0; i < array.Length; i++)
        {
            newArray[i] = array[i];
        }
        newArray[array.Length] = card;
        return newArray;
    }

    private Card[] PrependToArray(Card[] array, Card card)
    {
        Card[] newArray = new Card[array.Length + 1];
        newArray[0] = card;
        for (int i = 0; i < array.Length; i++)
        {
            newArray[i + 1] = array[i];
        }
        return newArray;
    }
 
    private void RemoveCardFromAnywhere(Card card)
    {
        for (int i = 0; i < deck.Length; i++)
        {
            if (deck[i] == card)
            {
                deck = ArrayWithoutCard(deck, i);
                return;
            }
        }
        for (int i = 0; i < hand.Length; i++)
        {
            if (hand[i] == card)
            {
                hand = ArrayWithoutCard(hand, i);
                return;
            }
        }
        for (int i = 0; i < discard.Length; i++)
        {
            if (discard[i] == card)
            {
                discard = ArrayWithoutCard(discard, i);
                return;
            }
        }
        for (int i = 0; i < banished.Length; i++)
        {
            if (banished[i] == card)
            {
                banished = ArrayWithoutCard(banished, i);
                return;
            }
        }
        for (int i = 0; i < chain.Length; i++)
        {
            if (chain[i] == card)
            {
                chain = ArrayWithoutCard(chain, i);
                return;
            }
        }
        if (arsenal == card)
        {
            arsenal = null;
            return;
        }
        throw new System.InvalidOperationException("Card not found anywhere in hero's cards.");
    }

    public void MoveToBottomOfDeck(Card card)
    {
        RemoveCardFromAnywhere(card);
        deck = AppendToArray(deck, card);
    }

    /// <summary>
    /// Returns null if deck is empty.
    /// </summary>
    public Card TopCardOfDeck()
    {
        if (deck.Length == 0)
        {
            return null;
        }
        return deck[0];
    }

    public void DrawCard()
    {
        if (deck.Length == 0)
        {
            MoveDiscardIntoDeck();
            if (deck.Length == 0)
            {
                return;
            }
            ShuffleDeck();
        }
        Card topCard = TopCardOfDeck();
        RemoveCardFromAnywhere(topCard);
        hand = AppendToArray(hand, topCard);
    }

    private void MoveDiscardIntoDeck()
    {
        Card[] newDeck = new Card[deck.Length + discard.Length];
        for (int i = 0; i < deck.Length; i++)
        {
            newDeck[i] = deck[i];
        }
        for (int i = 0; i < discard.Length; i++)
        {
            newDeck[deck.Length + i] = discard[i];
        }
        deck = newDeck;
        discard = new Card[0];
    }

    private void ShuffleDeck()
    {
        for (int i = 0; i < deck.Length; i++)
        {
            int randomIndex = UnityEngine.Random.Range(i, deck.Length);
            (deck[randomIndex], deck[i]) = (deck[i], deck[randomIndex]);
        }
    }
}