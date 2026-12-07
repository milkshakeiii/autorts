"""Point costs, draft 4: Claude's calculator for the rules in ../team-value-rules.md.

Nothing here is decided: it's the first estimate Henry asked for (2026-12-06),
so the numbers can be looked at. Every number in LEVERS is a lever to tune.

The combat formula was fitted to 600 random unit designs fought in the pricing
lab (crates/tools/examples/lab.rs), R^2 0.91, typical error x1.37. Ability
prices come from the lab's ability and support runs; everything else is an
estimate (Henry: "let's start with an estimate and go from there").

Run: python3 design/points/points_draft.py [--md | --lab]
"""

import math
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

LEVERS = {
    # ---- Combat (fitted) ----
    # value = exp(c + a_hp*ln(EHP) + a_dps*ln(DPS) + a_spd*ln(speed) [+ a_rng*ln(range)]) x multipliers
    "melee": {"c": -9.414, "hp": 0.767, "dps": 0.566, "spd": 0.866},
    "ranged": {"c": -7.507, "hp": 0.480, "dps": 0.515, "spd": 0.547, "rng": 0.639},
    "ground_only": 0.75,  # of what hitting both is worth
    "air_only": 0.27,
    "flying": 1.51,
    "splash_per_tile": 0.676,  # x exp(this x effective radius)
    # Effective radius by shape, from the lab (on a Marine-like unit): a splash that
    # falls off counts its full radius plus half the rest.
    "shape": {"splash": 1.0, "cone": 1.15, "line": 1.3, "bounce": 0.18},
    "range_cap": 9.0,  # the fit's range; the lab saw range level off beyond
    "melee_below": 1.0,  # range under this uses the melee formula
    "min_range_per_tile": 0.94,
    "special_damage": 0.88,
    "size_step": 0.98,  # per size above 1 (the lab: bigger is slightly worse)
    "sight_per_tile": 1.05,  # from 7; the lab says 1.03 in a fight, scouting adds (estimate)
    "regen_per_hp_s": 1.04,  # per 1 HP/s; the lab sees fights only (estimate)
    "immobile_speed": 1.5,  # tiles/s a unit that can't move counts as (lab: fits at range 4 to 12)
    "effect_slow": 1.15,  # estimates
    "effect_weaken": 1.15,
    "scale": None,  # points per unit of lab value: set so a Marine's combat is 50
    # ---- Abilities: points added ----
    # From the lab: on a Marine-like unit with 200 mana, or (support) what one
    # caster adds to a group of fighters. Casters did two to three times better.
    "ability": {
        "heal": 50,  # support: a Medic is worth 0.9 to 1.2 Marines to the Marines it heals
        "defensive_matrix": 60,  # support: a Science Vessel with only this was worth 1.45 Marines
        "slow_cloud": 60,  # support: a Queen was worth about a Hydralisk (31 on the Marine)
        "poison_cloud": 50,  # support: a Defiler, 1 Hydralisk or 2.7 Zerglings (30 to 38 on the Marine)
        "lockdown": 15,  # on the Marine: x1.30
        "deathtouch": 21,  # on the Marine: x1.42
        "spell_attack": 28,  # on the Marine: x1.56
        "emp": 10,  # no gain seen; little in the panel has mana (estimate)
        "stim": 10,  # on the Marine: x0.90 without healing (estimate)
        "detection": 25,  # estimate
    },
    "invisibility_share": 0.25,  # of the unit's combat, plus...
    "invisibility_flat": 5,  # ...this (estimates)
    "two_forms_share": 0.15,  # a free switch between two forms: + this of the better (estimate)
    # ---- Roles: points added (estimates) ----
    "gather_per_resource": 20,
    "build": 10,
    "supply_per": 4,
    "production_slot": 20,
    "dropoff_per_resource": 15,
    "on_node": 15,
    "building_hp": 0.02,
    # ---- Discounts ----
    "resource_per_point": 1.0,  # minimum resource cost per point
    "resource_exponent": 1.0,  # points x (minimum / actual)^this
    "supply_min_per_point": 0.01,
    "supply_min_floor": 0.5,
    "supply_exponent": 0.5,
    "time_min_per_point": 0.1,  # seconds
    "time_min_floor": 3.0,
    "time_exponent": 0.25,
    "depth_step": 0.15,  # points / (1 + this x depth)
    # ---- Abilities allowed by depth (Henry) ----
    "abilities_allowed": [1, 3, 5],  # depth 0, 1, 2; then any number
    # ---- Team ----
    "team_ratio": 2 / 3,
}

L = LEVERS


def load():
    rules = tomllib.load(open(ROOT / "data/rules.toml", "rb"))
    factions = [tomllib.load(open(ROOT / f"data/{n}.toml", "rb")) for n in ("terran", "zerg")]
    return rules, factions


def attack_value(hp, defenses, speed, a, flies, size, sight, regen):
    """The lab value of a unit fighting with this one attack, before what it can hit."""
    melee = a["range"] < L["melee_below"]
    dps = a["damage"] / a["cooldown"]
    for e in a.get("effects", []):
        if e["kind"] == "poison":
            dps += e["damage"] / max(a["cooldown"], e["duration"])
    mean_def = (defenses["melee"] + defenses["ranged"] + defenses["special"]) / 300
    ehp = hp / (1 - mean_def)
    spd = speed if speed > 0 else L["immobile_speed"]
    k = L["melee"] if melee else L["ranged"]
    v = k["c"] + k["hp"] * math.log(ehp) + k["dps"] * math.log(dps) + k["spd"] * math.log(spd)
    if not melee:
        v += k["rng"] * math.log(min(a["range"], L["range_cap"]))
    v = math.exp(v)
    if flies:
        v *= L["flying"]
    area = a.get("area")
    if area:
        r = area["radius"]
        full = area.get("full_radius")
        if full is not None:
            r = full + (r - full) / 2
        v *= math.exp(L["splash_per_tile"] * r * L["shape"][area["shape"]])
    if a.get("min_range", 0) > 0:
        v *= L["min_range_per_tile"] ** a["min_range"]
    if a["type"] == "special":
        v *= L["special_damage"]
    for e in a.get("effects", []):
        if e["kind"] == "slow":
            v *= L["effect_slow"]
        if e["kind"] == "weaken":
            v *= L["effect_weaken"]
    v *= L["size_step"] ** (size - 1)
    v *= L["sight_per_tile"] ** (sight - 7)
    v *= L["regen_per_hp_s"] ** regen
    return v


def combat_value(hp, defenses, speed, attacks, flies, size, sight, regen):
    """Ground and air apart: the best attack for each, weighted as the lab found."""
    best = {"ground": 0.0, "air": 0.0}
    for a in attacks:
        v = attack_value(hp, defenses, speed, a, flies, size, sight, regen)
        for t in ("ground", "air"):
            if a["targets"] in (t, "both"):
                best[t] = max(best[t], v)
    return L["ground_only"] * best["ground"] + L["air_only"] * best["air"]


def unit_combat(u):
    return combat_value(
        u["health"], u["defenses"], u["speed"], u.get("attack", []), "fly" in u["movement"], u["size"], u["sight"], u.get("health_regen", 0)
    )


class Faction:
    def __init__(self, data, rules):
        self.d = data
        self.rules = rules
        self.units = {u["id"]: u for u in data["unit"]}
        self.buildings = {b["id"]: b for b in data["building"]}
        self.research = {}
        for b in data["building"]:
            for r in b.get("research", []):
                self.research[r["id"]] = (r, b["id"])
        self.start = {b["id"] for b in data["building"] if b.get("start_count", 0) > 0}
        self.trainers = {}
        for b in data["building"]:
            for t in b.get("trains", []):
                self.trainers.setdefault(t, []).append(b["id"])
        # Free two-way forms, and paid transforms: unit -> the unit it comes from.
        self.form_of = {}
        self.comes_from = {}
        for u in data["unit"]:
            for ab in u.get("ability", []):
                if ab["kind"] == "transform":
                    for into in ab["into"]:
                        t = self.units[into]
                        back = any(a2["kind"] == "transform" and u["id"] in a2["into"] for a2 in t.get("ability", []))
                        if back and (t["cost"]["matter"] + t["cost"]["energy"] == 0):
                            self.form_of[into] = u["id"]
                        elif not back and t["cost"]["matter"] + t["cost"]["energy"] > 0:
                            self.comes_from[into] = (u["id"], ab.get("research"))

    def closure(self, needed):
        out, todo = set(), list(needed)
        while todo:
            b = todo.pop()
            if b in out:
                continue
            out.add(b)
            todo.extend(self.buildings[b].get("requires", []))
        return out

    def unit_needs(self, uid):
        """The buildings and research a unit needs, along the cheapest way to it."""
        u = self.units[uid]
        if uid in self.comes_from:
            src, res = self.comes_from[uid]
            blds, rs = self.unit_needs(src)
            blds = set(blds) | self.closure(u.get("requires", []))
            rs = set(rs)
            if res:
                r, at = self.research[res]
                blds |= self.closure([at] + r.get("requires", []))
                rs.add(res)
            return blds, rs
        options = []
        for t in self.trainers.get(uid, []):
            options.append(self.closure([t] + u.get("requires", [])))
        if not options:
            return set(), set()
        best = min(options, key=lambda s: (len(s - self.start), sorted(s)))
        return best, set()

    def full_cost(self, uid):
        """A paid transform's cost and time include the unit it comes from."""
        u = self.units[uid]
        cost, time = dict(u["cost"]), u["build_time"]
        if uid in self.comes_from:
            c2, t2 = self.full_cost(self.comes_from[uid][0])
            cost = {k: cost[k] + c2[k] for k in cost}
            time += t2
        return cost, time

    def depth(self, needed_blds, needed_res):
        return len(needed_blds - self.start) + len(needed_res)

    def building_depth(self, bid):
        return len(self.closure([bid]) - self.start)


def special_abilities(u):
    """Henry: basic attacks and gathering don't count. (Build is counted with
    gathering here: Claude's reading.)"""
    return [a for a in u.get("ability", []) if a["kind"] not in ("gather", "build")]


def ability_points(f, u, combat, researched):
    """Points from abilities and roles, added to the combat part."""
    pts, ab_pts = 0.0, 0.0
    for a in u.get("ability", []):
        if a.get("research") and a["research"] not in researched:
            continue
        k = a["kind"]
        if k == "gather":
            pts += L["gather_per_resource"]
        elif k == "build":
            pts += L["build"]
        elif k == "invisibility":
            ab_pts += L["invisibility_share"] * combat + L["invisibility_flat"]
        elif k == "transform":
            pass  # free forms are handled with combat; paid ones are units of their own
        elif k in L["ability"]:
            ab_pts += L["ability"][k]
        else:
            raise ValueError(f"no price for ability {k}")
    pts += L["supply_per"] * u.get("supply_provided", 0)
    return pts, ab_pts


def apply_research(u, f, rid, levels):
    """A copy of a unit with a research's stat effects applied, `levels` times."""
    import copy

    u = copy.deepcopy(u)
    r, _ = f.research[rid]
    for e in r.get("effects", []):
        if u["id"] not in e["units"]:
            continue
        add = e["add"] * levels
        st = e["stat"]
        if st == "damage":
            for a in u.get("attack", []):
                a["damage"] += add
        elif st == "range":
            for a in u.get("attack", []):
                a["range"] += add
        elif st == "defense":
            for k in ("melee", "ranged", "special"):
                u["defenses"][k] = min(90, u["defenses"][k] + add)
        elif st == "speed":
            u["speed"] += add
        elif st == "sight":
            u["sight"] += add
        elif st == "attack_speed_percent":
            for a in u.get("attack", []):
                a["cooldown"] /= 1 + add / 100
        elif st == "max_mana":
            pass  # (not priced yet)
    return u


def unit_raw(f, uid, researched=frozenset(), applied=()):
    """Raw points: combat, then abilities and roles. Free forms count as their best."""
    u = f.units[uid]
    for rid, lv in applied:
        u = apply_research(u, f, rid, lv)
    combat = unit_combat(u)
    forms = [fid for fid, of in f.form_of.items() if of == uid]
    for fid in forms:
        fu = f.units[fid]
        for rid, lv in applied:
            fu = apply_research(fu, f, rid, lv)
        combat = max(combat, unit_combat(fu)) * (1 + L["two_forms_share"])
    combat *= L["scale"]
    roles, ab = ability_points(f, u, combat, researched)
    for fid in forms:
        r2, ab2 = ability_points(f, f.units[fid], combat, researched)
        ab += ab2
    return combat, ab, roles


def discounts(raw, ab_raw, cost, supply, time, depth):
    """The discounts, and the minimums. `supply` is None for buildings and
    research, and for units that give supply (Claude's reading: a supply giver
    isn't held to a supply minimum)."""
    m_min = (raw - ab_raw) * L["resource_per_point"]
    e_min = ab_raw * L["resource_per_point"]
    total_min = m_min + e_min
    total = cost["matter"] + cost["energy"]
    flags = []
    if cost["matter"] + 1e-9 < m_min:
        flags.append(f"matter {cost['matter']} < {m_min:.0f}")
    if cost["energy"] + 1e-9 < e_min:
        flags.append(f"energy {cost['energy']} < {e_min:.0f}")
    d_res = min(1.0, (total_min / total) ** L["resource_exponent"]) if total > 0 else 1.0
    d_sup = 1.0
    if supply is not None:
        s_min = max(L["supply_min_floor"], raw * L["supply_min_per_point"])
        if supply + 1e-9 < s_min:
            flags.append(f"supply {supply} < {s_min:.2f}")
        elif supply > 0:
            d_sup = (s_min / supply) ** L["supply_exponent"]
    t_min = max(L["time_min_floor"], raw * L["time_min_per_point"])
    d_time = 1.0
    if time + 1e-9 < t_min:
        flags.append(f"time {time:.1f}s < {t_min:.1f}s")
    elif time > 0:
        d_time = (t_min / time) ** L["time_exponent"]
    d_depth = 1 / (1 + L["depth_step"] * depth)
    return d_res * d_sup * d_time * d_depth, (d_res, d_sup, d_time, d_depth), (m_min, e_min), flags


# What the lab measured for the real units as they are (value x the scale), for
# comparison: `lab units`, 2026-12-06.
LAB = {"marine": 0.0439, "scv": 0.0136, "firebat": 0.0611, "ghost": 0.0696, "siege_tank": 0.1157, "goliath": 0.1362, "vulture": 0.0902, "wraith": 0.1192, "battlecruiser": 0.4846, "drone": 0.0076, "valkyrie": 0.0851, "hydralisk": 0.0926, "zergling": 0.0099, "mutalisk": 0.0925, "guardian": 0.1969, "ultralisk": 0.2837, "devourer": 0.0438}


def calibrate():
    _, factions = load()
    marine = next(u for u in factions[0]["unit"] if u["id"] == "marine")
    L["scale"] = 50 / unit_combat(marine)


def faction_report(f):
    items = []
    seconds_per_hp = f.rules["building_seconds_per_hp"]
    for uid, u in f.units.items():
        if u["cost"]["matter"] + u["cost"]["energy"] == 0:
            continue  # free forms and summons go with their unit
        cost, time = f.full_cost(uid)
        blds, rs = f.unit_needs(uid)
        depth = f.depth(blds, rs)
        combat, ab, roles = unit_raw(f, uid)
        raw = combat + ab + roles
        supply = None if u.get("supply_provided", 0) > 0 else u["supply"]
        mult, parts, mins, flags = discounts(raw, ab, cost, supply, time, depth)
        n_sp = len(special_abilities(u))
        allowed = L["abilities_allowed"][depth] if depth < len(L["abilities_allowed"]) else None
        if allowed is not None and n_sp > allowed:
            flags.append(f"{n_sp} special abilities, {allowed} allowed at depth {depth}")
        items.append(dict(kind="unit", id=uid, combat=combat, abilities=ab, roles=roles, raw=raw, depth=depth, parts=parts, mins=mins, cost=cost, points=raw * mult, flags=flags, supply=u["supply"], time=time))
    for bid, b in f.buildings.items():
        combat = 0.0
        if b.get("attack"):
            combat = combat_value(b["hp"], f.rules["building_defenses"], 0, b["attack"], False, 1, b["sight"], b.get("health_regen", 0)) * L["scale"]
        roles = L["building_hp"] * b["hp"] + L["supply_per"] * b.get("supply_provided", 0)
        if b.get("trains"):
            roles += L["production_slot"] * b.get("production_slots", 1)
        roles += L["dropoff_per_resource"] * len(b.get("dropoff", []))
        if b.get("on_node"):
            roles += L["on_node"] * b.get("collection_speed", 1)
        ab = L["ability"]["detection"] if b.get("detection") else 0
        raw = combat + roles + ab
        depth = f.building_depth(bid)
        mult, parts, mins, flags = discounts(raw, ab, b["cost"], None, b["hp"] * seconds_per_hp, depth)
        if b.get("start_count", 0) > 0:
            flags.append("starts in play")
        items.append(dict(kind="building", id=bid, combat=combat, abilities=ab, roles=roles, raw=raw, depth=depth, parts=parts, mins=mins, cost=b["cost"], points=raw * mult, flags=flags, supply=None, time=b["hp"] * seconds_per_hp))
    for rid, (r, at) in f.research.items():
        levels = r.get("levels", 1)
        raw = 0.0
        ab = 0.0
        touched = []
        for uid, u in f.units.items():
            if u["cost"]["matter"] + u["cost"]["energy"] == 0 and uid not in f.form_of:
                continue
            base_c, base_ab, base_roles = unit_raw(f, uid)
            new_c, new_ab, new_roles = unit_raw(f, uid, researched=frozenset([rid]), applied=[(rid, levels)])
            d = (new_c + new_ab + new_roles) - (base_c + base_ab + base_roles)
            if d > 0.01:
                raw += d
                ab += max(0.0, new_ab - base_ab)
                touched.append(uid)
        cost = {"matter": r["cost"]["matter"] * levels + r.get("cost_per_level", {}).get("matter", 0) * (levels - 1) * levels // 2, "energy": r["cost"]["energy"] * levels + r.get("cost_per_level", {}).get("energy", 0) * (levels - 1) * levels // 2}
        depth = f.building_depth(at) + 1
        mult, parts, mins, flags = discounts(raw, ab, cost, None, r["time"] * levels, depth)
        if raw == 0:
            flags.append("unlocks a unit (priced with the unit)" if any(f.comes_from.get(x, (None, None))[1] == rid for x in f.units) else "improves nothing priced yet")
        items.append(dict(kind="research", id=rid + (f" x{levels}" if levels > 1 else ""), combat=0, abilities=ab, roles=0, raw=raw, depth=depth, parts=parts, mins=mins, cost=cost, points=raw * mult, flags=flags, supply=None, time=r["time"] * levels, touched=touched))
    pts = sorted((i["points"] for i in items), reverse=True)
    team = sum(p * L["team_ratio"] ** i for i, p in enumerate(pts))
    return items, team


def lab_check(rules, factions):
    """The formula's combat points against what the lab measured, unit by unit,
    both relative to the Marine (free forms in, as the lab's bot uses them)."""
    print("| Unit | Formula ÷ lab |\n|---|---|")
    fs = [Faction(d, rules) for d in factions]
    combat = {uid: unit_raw(f, uid)[0] for f in fs for uid in f.units if uid in LAB}
    k = combat["marine"] / LAB["marine"]
    for uid, v in LAB.items():
        print(f"| {uid.replace('_', ' ')} | {combat[uid] / v / k:.2f} |")


def main():
    rules, factions = load()
    calibrate()
    if "--lab" in sys.argv:
        lab_check(rules, factions)
        return
    md = "--md" in sys.argv
    for data in factions:
        f = Faction(data, rules)
        items, team = faction_report(f)
        name = data["faction"]["name"]
        top = sorted((i["points"] for i in items), reverse=True)
        print(f"\n## {name}: team cost {team:.0f}\n")
        print(f"The sum of all {len(items)} items' points is {sum(top):.0f}; the top five count {', '.join(f'{p:.0f}' for p in top[:5])} at 1, 2/3, 4/9, 8/27 and 16/81.\n")
        if md:
            print("| | Raw points (combat + abilities + roles) | Depth | Fair cost (matter+energy) | Actual cost | Discounts (resources × supply × time × depth) | Points | Notes |")
            print("|---|---|---|---|---|---|---|---|")
        for i in sorted(items, key=lambda i: -i["points"]):
            fair = f"{i['mins'][0]:.0f}+{i['mins'][1]:.0f}"
            act = f"{i['cost']['matter']}+{i['cost']['energy']}"
            disc = " × ".join(f"{p:.2f}" for p in i["parts"])
            raw = f"{i['raw']:.0f} ({i['combat']:.0f} + {i['abilities']:.0f} + {i['roles']:.0f})"
            if i["kind"] == "research":
                raw = f"{i['raw']:.0f} (improves {', '.join(t.replace('_', ' ') for t in i['touched']) or 'nothing priced'})"
            notes = "; ".join(i["flags"])
            if md:
                print(f"| {i['id'].replace('_', ' ')} | {raw} | {i['depth']} | {fair} | {act} | {disc} | {i['points']:.0f} | {notes} |")
            else:
                print(f"{i['kind'][0]} {i['id']:26} raw {raw:24} depth {i['depth']}  fair {fair:>9}  actual {act:>9}  disc {disc}  = {i['points']:6.1f}  {notes}")


if __name__ == "__main__":
    main()
