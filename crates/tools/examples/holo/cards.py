"""When a deck's cards get played in the card-only mode (design/holo-mode.md), reckoned.

One side's cards over 13 pauses, many times over, played by a simple rule: a town hall, a place
to train, a first creature for it, then new buildings, the deepest first, then new creatures. No match is
played: a building's taken to stand so many pauses after its card (STANDS, from the matches
counted in the note), and pays from then on. A mulligan is taken once, on a hand with no
production building or no creature that goes in it.

    python3 crates/tools/examples/holo/cards.py            every set
    python3 crates/tools/examples/holo/cards.py --den-only big creatures only where they're fair
    python3 crates/tools/examples/holo/cards.py --deal beetles 20 [SEED]
        twenty decks dealt out, one to a line, spread evenly from lucky to unlucky: the pause each card's played at, by the ids of the
        team files, for `holo matches --deals`. Big creatures only where they're fair.
"""
import random, sys
from collections import defaultdict

# card: (holo points, kind, pays, what it asks for, pauses till it stands)
# What's asked for is a list of roles: "hall", "production", "research", or "own research",
# "own production" (the same here, as a deck has one set).
BEETLES = {
    "Great Nest": (4, "hall", 2, [], 0), "Warren": (3, "production", 1, [], 2), "Supply Pod": (2, "support", 1, [], 1),
    "Observatory": (4, "research", 1, ["hall"], 1), "Roost": (4, "research", 1, ["production"], 1), "Beast Den": (5, "production", 1, ["hall", "research"], 2),
}
B_CREATURES = {"Slinger": (2, 0), "Stag Beetle": (3, 0), "Lancer": (3, 0), "Lantern Beetle": (3, 0), "Giraffe Beetle": (4, 2), "Megabeast": (5, 2)}
B_DECK = {"Great Nest": 4, "Warren": 4, "Supply Pod": 4, "Observatory": 3, "Roost": 2, "Beast Den": 3, "Slinger": 4, "Stag Beetle": 4, "Lancer": 4, "Lantern Beetle": 2, "Giraffe Beetle": 3, "Megabeast": 3}

DINOSAURS = {
    "Sun Gate": (4, "hall", 2, [], 0), "Horn Guard": (3, "production", 1, [], 2), "Clutch Vault": (2, "support", 1, [], 1),
    "Ember Eye": (4, "production", 1, ["production"], 1), "Fossil Archive": (4, "research", 1, ["hall"], 1), "Titan Works": (5, "production", 1, ["hall", "production"], 2),
}
D_CREATURES = {"Strider": (2, 0), "Raptor": (3, 0), "Triceratops": (4, 0), "Quillback": (3, 0), "Pterosaur": (4, 1), "Sauropod": (6, 2)}
D_DECK = {"Sun Gate": 4, "Horn Guard": 4, "Clutch Vault": 4, "Ember Eye": 3, "Fossil Archive": 2, "Titan Works": 3, "Strider": 4, "Raptor": 4, "Quillback": 3, "Triceratops": 4, "Pterosaur": 2, "Sauropod": 3}

AMPHIBIANS = {
    "Lotus Hall": (4, "hall", 2, [], 0), "Reedguard": (3, "production", 1, [], 2), "Lily Pond": (2, "support", 1, [], 1),
    "Nursery": (4, "production", 1, ["production"], 1), "Marsh Alchemist": (4, "research", 1, ["hall"], 1), "Drum Lodge": (5, "production", 1, ["hall", "production"], 2),
}
A_CREATURES = {"Toad": (2, 0), "Axolotl": (2, 0), "Caecilian": (3, 0), "Bullfrog": (4, 0), "Tree Frog": (2, 1), "Salamander": (5, 2)}
A_DECK = {"Lotus Hall": 4, "Reedguard": 4, "Lily Pond": 4, "Nursery": 3, "Marsh Alchemist": 2, "Drum Lodge": 3, "Toad": 4, "Tree Frog": 3, "Axolotl": 3, "Caecilian": 4, "Bullfrog": 3, "Salamander": 3}

PAUSES, RUNS = 13, 20000


def run(rng, buildings, creatures, deck, surcharge):
    cards = [c for c, n in deck.items() for _ in range(n)]
    for _ in range(2):
        rng.shuffle(cards)
        hand = cards[:7]
        if any(c in buildings and buildings[c][1] == "production" and not buildings[c][3] for c in hand) and any(c in creatures and creatures[c][1] == 0 for c in hand):
            break
    drawn, points, played, standing = 7, 7, {}, {}
    came, left = [], []
    for pause in range(PAUSES + 1):
        if pause:
            hand.append(cards[drawn])
            drawn += 1
            gain = sum(buildings[b][2] for b, at in standing.items() if pause > at)
            points += gain
            came.append(gain)
        while True:
            roles = [buildings[b][1] for b in played if b in buildings]
            depth = {b: len(buildings[b][3]) for b in played if b in buildings and buildings[b][1] == "production"}
            best = None
            for c in rng.sample(names := sorted(set(hand)), len(names)):
                if c in played:
                    continue
                if c in buildings:
                    cost, role, _, asks, _ = buildings[c]
                    if any(a not in roles for a in asks):
                        continue
                    want = 100 if role == "hall" else 90 if role == "production" and not depth else 60 + 5 * len(asks)
                else:
                    cost, deep = creatures[c]
                    if not depth:
                        continue
                    short = max(0, deep - max(depth.values()))
                    if short and not surcharge:
                        continue
                    cost += short
                    want = 90 if not any(x in creatures for x in played) else 35 + 3 * deep - 4 * short
                if cost <= points and (best is None or want > best[0]):
                    best = (want, c, cost)
            if not best:
                break
            _, c, cost = best
            points -= cost
            played[c] = pause
            hand.remove(c)
            if c in buildings:
                # (The first goes on a base spot, where a card puts it up at once.)
                standing[c] = pause + (buildings[c][4] if standing else 0)
        left.append(points)
        # Seven at most are held: what's let go is what's been played already, if anything.
        while len(hand) > 7:
            hand.remove(next((c for c in hand if c in played), hand[0]))
    return played, came, left


def table(name, buildings, creatures, deck, surcharge):
    assert sum(deck.values()) == 40, sum(deck.values())
    rng = random.Random(1)
    at, came, left = defaultdict(list), [0] * PAUSES, [0] * (PAUSES + 1)
    big, ready = [], []
    for _ in range(RUNS):
        played, c, l = run(rng, buildings, creatures, deck, surcharge)
        for k, v in played.items():
            at[k].append(v)
        came = [a + b for a, b in zip(came, c)]
        left = [a + b for a, b in zip(left, l)]
        big.append(min((played[k] for k in creatures if creatures[k][1] == 2 and k in played), default=99))
        ready.append(min((played[k] for k in creatures if k in played), default=99))
    marks = [0, 1, 2, 3, 5, 6, 8, 10, 13]
    say = lambda v: "".join(f"{100 * sum(x <= m for x in v) / RUNS:5.0f}%" for m in marks)
    half = lambda v: next((str(p) for p in range(PAUSES + 1) if sum(x <= p for x in v) * 2 >= RUNS), "-")
    print(f"{name}: played by pause        " + "".join(f"{m:>6}" for m in marks) + "   half of decks by")
    for k in list(buildings) + list(creatures):
        print(f"  {k:<28}{say(at[k])}   {half(at[k])}")
    print(f"  {'any creature, and its place':<28}{say(ready)}   {half(ready)}")
    print(f"  {'the biggest (depth 2)':<28}{say(big)}   {half(big)}")
    print("  points that come in: " + " ".join(f"{x / RUNS:.1f}" for x in came) + f" ({sum(came) / RUNS:.0f} in all); left over: " + " ".join(f"{x / RUNS:.1f}" for x in left))


# What does little fighting of its own.
HELPERS = {"Lantern Beetle", "Axolotl"}
IDS = {"Stag Beetle": "stag", "Giraffe Beetle": "giraffe", "Lantern Beetle": "lantern", "Tree Frog": "treefrog"}


def deal(buildings, creatures, deck, n, seed):
    """So many decks, as lucky and unlucky as decks are: fifty times as many are dealt, ranked by
    how soon they have a first creature that fights and a second, and one's taken out of the
    middle of each fiftieth. (Twenty dealt by chance had their first fighter at pause 0.7, where
    it's 2.1 over thousands, and that alone could win a match.)"""
    rng = random.Random(seed)
    first = next(b for b, v in buildings.items() if v[1] == "production" and not v[3])

    def luck(played):
        place = played.get(first, 99)
        came = sorted(max(place, played.get(c, 99)) for c, (_, deep) in creatures.items() if deep == 0 and c not in HELPERS)
        return came[0], came[1], sum(min(v, 14) for v in played.values()) + 14 * (len(creatures) + len(buildings) - len(played))

    dealt = sorted((run(rng, buildings, creatures, deck, False)[0] for _ in range(50 * n)), key=luck)
    chosen = [dealt[50 * i + 25] for i in range(n)]
    # (In the same order whatever the set and the seed, so that a lucky deck meets one as lucky.
    # Otherwise it's the luck of the deal that wins most matches, and not the set.)
    random.Random(0).shuffle(chosen)
    # (The town hall's always there: in the team files it's also what starts a new base.)
    names = [c for c in list(buildings) + list(creatures) if c in creatures or buildings[c][1] != "hall"]
    for played in chosen:
        print(",".join(f"{IDS.get(c, c.lower().replace(' ', '_'))}={played.get(c, 99)}" for c in names))


if __name__ == "__main__":
    if "--deal" in sys.argv:
        i = sys.argv.index("--deal")
        set_ = {"beetles": (BEETLES, B_CREATURES, B_DECK), "dinosaurs": (DINOSAURS, D_CREATURES, D_DECK), "amphibians": (AMPHIBIANS, A_CREATURES, A_DECK)}[sys.argv[i + 1]]
        deal(*set_, int(sys.argv[i + 2]), int(sys.argv[i + 3]) if len(sys.argv) > i + 3 else 1)
        sys.exit()
    surcharge = "--den-only" not in sys.argv
    table("Beetles", BEETLES, B_CREATURES, B_DECK, surcharge)
    table("Dinosaurs", DINOSAURS, D_CREATURES, D_DECK, surcharge)
    table("Amphibians", AMPHIBIANS, A_CREATURES, A_DECK, surcharge)
