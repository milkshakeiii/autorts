# FactoryChess: 8×8 Asymmetric Hero Logistics Duel

**FactoryChess** is a 1v1 real-time tactical factory puzzle game. Two players share the exact same **8×8 puzzle board** layout (preplaced `Ore Nodes`, `Rock` obstacles, and 1–2 `Output Chutes`) and race to build compact logistics engines that fund their economy, stack defenders, and overwhelm their opponent's Tug-of-War lane.

Instead of everyone using identical grey belts and square assemblers, each player chooses one of **5 Logistics Heroes** (**Archimedes**, **Alchemist**, **Wizard**, **Robot**, **Hacker**). Each Hero has **only 5 buildings** (`Keys 1–5`), but their buildings obey fundamentally different spatial rules on the 8×8 grid.

---

## 1. Universal Core Rules

### The 8×8 Puzzle Board
* **Shared Sight-Reading Puzzle:** Both players receive an identical **8×8 grid** (`x = 0..7, y = 0..7`) at the start of a match.
* **Preplaced Tiles (Immovable):**
  * **`Ore Node` (`◆`):** Produces 1 raw `Ore` every **2 ticks** and pushes it into any adjacent Hero transport or building pointing away from the node (rotating round-robin if multiple outputs are attached).
  * **`Output Chute` (`▼`):** Consumes any item that enters it from **any of its 4 orthogonal sides** (or lands directly on it via a Catapult arc or Wizard Leyline beam):
    * **Economy Items** immediately grant `Coins`.
    * **Defense Items** spawn a **Defender** at your base (`Position = 1.0`) in your Tug-of-War lane, which marches forward to `Position = 0.0` and holds position as a standing shield wall.
    * **Offense Items** spawn an **Attacker** at `Position = 0.0` of **your opponent's** Tug-of-War lane, marching toward their base (`Position = 1.0`).
  * **`Rock` (`█`):** Impassable obstacle tile. Cannot be built on (though Archimedes' Catapult can lob items over Rocks).
* **Fluid Pivoting (100% Sell Refund):** Right-clicking any player-placed building removes it and **refunds 100% of its Coin cost**, allowing fast "chess-like" mid-match pivots between booming economy, emergency defense, and all-in siege.

### The Tug-of-War Battle Lanes & Core HP
* Each player has a **Defensive Lane** (`Position 0.0` front line $\rightarrow$ `1.0` Base Core) and **10 Core HP**.
* **Defenders** spawn at `1.0`, march up to `0.0`, and stack into a defensive phalanx.
* **Attackers** spawn at the opponent's `0.0` and march toward `1.0`.
* **Combat Resolution:** When an Attacker and Defender meet, they trade damage equal to their current HP (`1:1` mutual damage, modified by unit traits like `Acid 2× vs Shields`, `AoE Splash`, `Ranged Zap`, or `Stealth Phase`). Any unit with remaining HP survives and continues!
* **Win Condition:** If an Attacker reaches `Position = 1.0`, it deals its remaining HP as damage to the defender's **Core**. Dropping the opponent's Core to `0 HP` wins the match.

---

## 2. The 5 Asymmetric Heroes (5 Buildings Each)

Every Hero maps cleanly to keys **`[1]`–`[5]`**, **`[R]`** to rotate (`Up`, `Right`, `Down`, `Left`), **Left-Click** to build, and **Right-Click** to refund.

---

### I. Archimedes — *Momentum, Levers & Ballistics*
> **Spatial Hook:** Items moving in an unbroken straight line along **Aqueducts** build **Momentum (`0 → 1 → 2 → 3`)**. Turning a 90° corner resets Momentum to `0`. All Archimedes factories scale their output by the incoming item's **Momentum (`M`)**!

| Key | Building | Cost | Spatial & Simulation Rule |
| :--- | :--- | :---: | :--- |
| **`1`** | **Aqueduct** | `1` | Moves items 1 tile every `2 ticks`. Moving straight into another Aqueduct of the same direction grants **`+1 Momentum`** (max `3`). Turning resets Momentum to `0`. |
| **`2`** | **Catapult** | `3` | Pulls an item from behind and **flings it 3 tiles forward through the air** (over Rocks, belts, or buildings!) into the target tile, preserving Momentum and adding **`+1 Momentum`**. |
| **`3`** | **Screw Mint** | `7` | Processes incoming `Ore` (`3 ticks`) into a **Coin Pouch** worth **`1 + M` Coins** when fed into the Output Chute. |
| **`4`** | **Phalanx Foundry** | `5` | Processes `Ore` (`4 ticks`) into a **Hoplite Defender** with **`2 + M` Shield HP**. |
| **`5`** | **Ballista Works** | `6` | Processes `Ore` (`4 ticks`) into a **Rolling Boulder Attacker** with **`2 + M` HP/Damage** (crushes through smaller shields and keeps rolling with leftover HP!). |

---

### II. Alchemist — *Transmutation Tiers & 2-Input Cauldron Recipes*
> **Spatial Hook:** Raw `Ore` starts as **Tier 1 (`Lead`)**. Passing a reagent through an **Alembic** upgrades its Tier (`Lead T1` $\rightarrow$ `Mercury T2` $\rightarrow$ `Gold T3`). Feeding **two reagents** into a **Crucible Cauldron** synthesizes an unit determined by the **sum of their Tiers (`T1+T1 = 2` up to `T3+T3 = 6`)**!

| Key | Building | Cost | Spatial & Simulation Rule |
| :--- | :--- | :---: | :--- |
| **`1`** | **Glass Pipe** | `1` | Moves reagents 1 tile every `2 ticks`. |
| **`2`** | **Alembic** | `3` | Pass-through refiner (`3 ticks`): upgrades item Tier by **`+1`** (`Lead T1` $\rightarrow$ `Mercury T2` $\rightarrow$ `Gold T3`). *Feeding raw `Gold (T3)` directly into the Output Chute cashes out for **`+4 Coins`**!* |
| **`3`** | **Bunsen Furnace** | `6` | Thermal beacon: **heats all 4 orthogonally adjacent buildings to tick `2× faster`**, and generates **`+1 Coin`** directly whenever an adjacent Alembic completes a transmutation! |
| **`4`** | **Elixir Vat** | `5` | Converts 1 reagent (`4 ticks`) into a **Slime Defender**: `T1` = **Tar Slime** (`2 HP`), `T2` = **Regen Slime** (`4 HP`, heals `0.5 HP/s`), `T3` = **Aegis Slime** (`7 HP` + `+1 Coin`). |
| **`5`** | **Crucible** | `6` | **2-Input Combiner** (`3 ticks` once 2 reagents enter from any side). Output depends on **`Tier A + Tier B`**:<br>• **Sum 2 (`T1+T1`):** **Homunculus Pair** (`2×` fast `1.5 HP` attackers)<br>• **Sum 3 (`T1+T2`):** **Acid Slime** (`3 HP`, deals **`2× damage` to Shields**)<br>• **Sum 4 (`T2+T2` / `T1+T3`):** **Alchemical Bomb** (`3 HP`, deals **`4 AoE splash damage`** to all nearby Shields on impact)<br>• **Sum 5–6 (`T2+T3` / `T3+T3`):** **Golden Golem** (`9 HP` Juggernaut + grants **`+2 Coins`** on brew!) |

---

### III. Wizard — *Open-Space Leyline Beams, Mirrors & Intersections*
> **Spatial Hook:** **No conveyor belts!** The Wizard fires **Mana Orbs** as beams across **empty tiles**. Every empty tile an orb crosses grants **`+1 Arcane Charge` (up to `Max 5`)**. Placing a building in a beam's path blocks your own beam!

| Key | Building | Cost | Spatial & Simulation Rule |
| :--- | :--- | :---: | :--- |
| **`1`** | **Prism / Emitter** | `1` | • If adjacent to an `Ore Node` or Wizard building, pulls items and shoots them as a **Mana Beam** across empty tiles (`1 tile/tick`, gaining **`+1 Charge` per empty tile**).<br>• If hit by a flying Mana Orb from any side, redirects it **90°** along its facing arrow without losing Charge! |
| **`2`** | **Arcane Nexus** | `3` | **Beam Combiner:** When 2 Mana Orbs enter from any sides, fuses them into a **Supercharged Orb** (`Charge = Charge A + Charge B + 2`, max `8`) and fires it out the front! |
| **`3`** | **Astral Sanctum** | `7` | Absorbs a Mana Orb (`3 ticks`) and emits a **Mana Crystal** worth **`1 + Charge` Coins** (or directly credits Coins on absorption when adjacent to Chute). |
| **`4`** | **Ward Obelisk** | `5` | Absorbs a Mana Orb (`4 ticks`) and outputs a **Runic Ward Defender** (`2 + Charge` HP) with **Ranged Zap** (fires a `1.5 dmg` arcane bolt at incoming attackers before collision!). |
| **`5`** | **Summoning Circle** | `6` | Absorbs a Mana Orb (`4 ticks`) and summons an Attacker scaled by **`Charge`**:<br>• `Charge 0–2`: **Imp** (`2 HP`, fast)<br>• `Charge 3–5`: **Storm Elemental** (`5 HP`, fast + zaps first shield for `1 dmg`)<br>• `Charge 6+`: **Archon** (`11 HP` boss + ranged zap!) |

---

### IV. Robot — *Modular Pass-Through Assembly Lines*
> **Spatial Hook:** Instead of separate unit factories, **Robot** stamps raw `Ore` into a blank **Bot Chassis** and runs it through **1×1 Pass-Through Welder Gates** directly on the belt! A single **Smart Splitter** at the end of the line dynamically routes upgraded bots between the **Scrapper (Coins)** and the **Output Chute (War)**.

| Key | Building | Cost | Spatial & Simulation Rule |
| :--- | :--- | :---: | :--- |
| **`1`** | **Mag-Belt** | `1` | Moves items 1 tile every `2 ticks`. |
| **`2`** | **Smart Splitter** | `2` | Alternates routing incoming items between its **Front** (`0°`) and **Right** (`+90°`) outputs (falls back if one side is blocked). |
| **`3`** | **Stamp & Scrapper** | `5` | • Feed it raw **`Ore`** (`2 ticks`) $\rightarrow$ outputs a blank **`Bot Chassis [0⚔, 0🛡]`**.<br>• Feed it an **existing `Bot Chassis`** (`2 ticks`) $\rightarrow$ recycles it directly into **`1 + 2 × (⚔ + 🛡)` Coins**! |
| **`4`** | **Armor Plater** | `5` | **Pass-Through Gate** (`2 ticks`): Welds **`+1 Armor Module` (`+2.5 Shield HP`)** onto any passing `Bot Chassis` (up to 3 modules) and pushes it forward. *(A Chassis entering the Chute with `🛡 > ⚔` deploys as a **Shield-Bot Defender**!)* |
| **`5`** | **Blade Welder** | `5` | **Pass-Through Gate** (`2 ticks`): Welds **`+1 Blade Module` (`+2.5 Attack HP` & `+15% Speed`)** onto any passing `Bot Chassis` (up to 3 modules). *(A Chassis entering the Chute with `⚔ >= 🛡` and `⚔ > 0` deploys as a **Saw-Bot Attacker** with total HP = `1 + 2.5×(⚔ + 🛡)`!)* |

---

### V. Hacker — *High-Speed Packet Buses & Parasitic Board Mirroring*
> **Spatial Hook:** The Hacker moves `Data Packets` at double belt speed and exploits **coordinate mirroring**: placing a **Network Tap** or **Exploit Compiler** at `(x, y)` on your board checks whether your **opponent** has built an active building at the **exact same `(x, y)` coordinate on their board**!

| Key | Building | Cost | Spatial & Simulation Rule |
| :--- | :--- | :---: | :--- |
| **`1`** | **Data Bus** | `1` | High-speed circuit trace: moves items 1 tile every **`1 tick`** (twice as fast as standard belts!). |
| **`2`** | **Packet Duplicator** | `3` | High-speed router (`2 ticks`) that passes items forward AND **clones every 3rd item** that passes through it to its **Right (`+90°`)** tile! |
| **`3`** | **Network Tap** | `6` | Converts `Ore` (`3 ticks`) into a **Crypto Token** worth **`2 Coins`**. **Mirrored Siphon:** If the opponent has any building at `(x, y)` on their board, ticks **`2× faster`** and generates **`+1 passive Coin`** every `8 ticks`! |
| **`4`** | **Firewall Node** | `5` | Compiles `Ore` (`4 ticks`) into a **Firewall Defender** (`3 HP`). **Kill Bounty:** Whenever a Firewall destroys an enemy attacker in the lane, you immediately gain **`+1 Coin`**! |
| **`5`** | **Exploit Compiler** | `6` | Compiles `Ore` (`4 ticks`) into a **Trojan Attacker** (`2.5 HP`, fast). **Zero-Day Stealth:** If this Compiler is placed on a **Mirrored `(x, y)` tile** (where the opponent also has a building), its Trojans gain **Stealth Phase** — bypassing the first enemy Defender they touch in the lane to strike the backline or Core! |
