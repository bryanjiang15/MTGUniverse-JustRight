"""Milestone 0 v1. Independent, closed-form reference cases, never engine evidence."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import time
from urllib.parse import quote
from urllib.request import Request, urlopen


def emit(case, **facts):
    print(json.dumps(dict(source="reference-only", case=case, **facts), sort_keys=True))


def check_decks(online):
    manifest = Path(__file__).with_name("decks.tsv").read_bytes().replace(b"\r\n", b"\n")
    assert sha256(manifest).hexdigest() == "7a35bc45dc04a5f80c724a638b7304cb9f1bc1ebef5238a7d79db53ff55b1e6f"
    lands = {"Mountain", "Island", "Plains"}
    counts = [[0, 0], [0, 0]]
    names = []
    for line in manifest.decode().splitlines():
        seat, copies, name = line.split("\t")
        assert seat in {"0", "1"} and name not in names  # v1 decks are disjoint
        assert int(copies) > 0 and (name in lands or int(copies) <= 4)
        names.append(name)
        counts[int(seat)][int(name not in lands)] += int(copies)
    assert counts == [[22, 38], [26, 34]]
    emit("decks", lands_and_spells=counts)
    if online:
        rows = []
        for name in names + ["Make a Stand", "Centaur Courser", "Supreme Verdict", "Sunfall"]:
            request = Request("https://api.scryfall.com/cards/named?exact=" + quote(name),
                              headers={"User-Agent": "MTGUniverseJustRight/0.1 (Milestone 0 research)",
                                       "Accept": "application/json"})
            with urlopen(request, timeout=15) as response:
                card = json.load(response)
            assert card["name"] == name
            rows.append([card.get(k, "") for k in ("name", "oracle_id", "mana_cost", "power",
                                                   "toughness", "type_line", "oracle_text")])
            time.sleep(0.2)
        digest = sha256(json.dumps(rows).encode()).hexdigest()
        emit("card-reference", count=len(rows), sha256=digest)
        assert digest == "383c30097ade6d228d50e4ad8becec1623a3e092637c469317510c4a7f573fad"


def payable(pool, cost):
    """Only one digit generic plus colored symbols. Each source produces one fixed color."""
    generic = int(cost[0]) if cost[0].isdigit() else 0
    for symbol in cost.lstrip("0123456789"):
        if symbol not in pool:
            return False
        pool = pool.replace(symbol, "", 1)
    return len(pool) >= generic


def deck_lines():
    for pool, expected in (("UW", [False, True, False]), ("UU", [True, True, False]),
                            ("UUWW", [True, True, True]), ("UUUW", [True, True, False])):
        casts = [payable(pool, cost) for cost in ("UU", "1U", "2WW")]
        assert casts == expected
        emit("mana", pool=pool, counterspell_negate_day=casts)
    for answer in ("pass", "Negate"):
        stack = ["Shock"]
        events = ["A casts Shock at B", "A passes"]
        if answer != "pass":
            stack.append(answer)
            events.extend(["B casts Negate at Shock", "B passes", "A passes"])
        else:
            events.append("B passes")
        life = 2
        if stack.pop() == "Negate":
            assert stack.pop() == "Shock"
            events.extend(["Negate counters Shock", "A gets priority"])
        else:
            life -= 2
            events.extend(["Shock deals 2", "B loses before priority"])
        assert not stack and life == (2 if answer == "Negate" else 0)
        emit("priority", response=answer, events=events, life=life)
    emit("empty-library", draw_last_card="continue", next_draw_attempt="lose before priority")


def cards():
    payments = [payable(pool, "1R") for pool in ("R", "UU", "RU", "RR")]
    assert payments == [False, False, True, True]
    # UUW can pay for Revitalize, but it cannot leave UU for Counterspell.
    assert payable("UUW", "1W") and not payable("UUW", "1WUU") and payable("UUWW", "1WUU")
    damage = {"v1": 2, "v2": 3}
    life = [20 - damage[v] for v in ("v1", "v2", "v1")]
    assert life == [18, 17, 18]
    emit("scout", paid_R_UU_RU_RR=payments, unblocked_life=life,
         blocks_v1_2_2="both die, defending player takes 0")
    for response in ("pass", "Unsummon"):
        stack = ["Arc"] + ([response] if response != "pass" else [])
        resolved = []
        target_present = True
        marked = 0
        while stack:
            spell = stack.pop()
            if spell == "Unsummon":
                target_present = False
            elif target_present:
                marked += 2
            resolved.append(spell if spell != "Arc" or target_present else "illegal target")
        assert marked == (0 if response == "Unsummon" else 2)
        emit("arc", response=response, after_consecutive_passes=resolved, damage=marked)
    for hand, accept in [(("spare",), True), (("spare",), False), ((), False)]:
        paid = bool(hand) and accept
        after = ("new",) if paid else hand
        assert len(after) == len(hand)
        assert (after == ("new",)) == accept
        emit("broker", hand=hand, may_discard=bool(hand), accepts=accept,
             private_after=after, visible_hand_count=len(after), discards=int(paid), draws=int(paid))


def tax_line(counter_slot, open_now, land, wait):
    # Index 0 is in hand. Index 1 is the opponent's next draw.
    events = []
    if wait:
        events += ["reserve removal", "pass", "opponent draws", "3/3 attacks",
                   "spend 1 to remove attacker", "untap 3", "draw inert"]
        if land:
            events.append("play land 4")
    events.append("spend 3 on lethal")
    if (wait or open_now) and counter_slot <= int(wait):
        events.append("opponent spends 2 on tax")
        if not (wait and land):
            return False, events + ["countered", "no lethal by horizon"]
        events.append("pay 1")
    return True, events + ["deal 4", "opponent loses"]


def tax():
    for name, open_now, land, expected in [
        ("original", True, True, (4, 5, "wait")),
        ("tapped", False, True, (5, 5, "cast")),
        ("missing_land", True, False, (4, 3, "cast")),
    ]:
        worlds = [[tax_line(i, open_now, land, wait) for i in range(5)] for wait in (False, True)]
        now, later = [sum(win for win, _ in line) for line in worlds]
        # One policy for the entire information set. Prefer immediate wins on ties.
        root = "wait" if later > now else "cast"
        assert (now, later, root) == expected
        emit("tax." + name, baseline="cast", planned=root, wins=[now, later],
             cast_worlds=worlds[0], wait_worlds=worlds[1])


def sweeper():
    assert payable("WGU", "2W") and payable("WGU", "2G") and not payable("WGU", "4WG")
    for life, threat, expected in [
        (4, "destroy", (4, 0)), (4, "none", (4, 7)),
        (4, "exile", (0, 0)), (6, "none", (4, 7)),
    ]:
        reserve = 4 >= life
        lines = []
        for deploy in (False, True):
            response = threat == "destroy" and not deploy
            events = ["deploy" if deploy else "hold", threat]
            if response:
                events += ["cast Stand", "resolve Stand", "resolve Verdict"]
            survivors = threat == "none" or response
            # Stand expires before the following combat.
            power = (4 + 3 * deploy) if survivors else 0
            lines.append((power, events, power >= life))
        assert tuple(line[0] for line in lines) == expected
        emit("sweep", life=life, threat=threat, reserve=reserve, hold=lines[0], deploy=lines[1],
             late_stand_after_destruction=0)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required. Disable Python optimization.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--online", action="store_true", help="also check reference data against Scryfall")
    check_decks(parser.parse_args().online)
    deck_lines()
    cards()
    tax()
    sweeper()
