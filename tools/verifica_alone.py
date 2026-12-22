"""Second look at the red e2e of a night (tools/verifica.py --part): each one runs once more by itself after the pool, and its line of the report says how that went.
The test stays FAIL either way: a green second run only says where to look (a race, or a ceiling read on a loaded runner) and a red one that the fault is steady."""
import time
from typing import Callable

MOST = 6          # more reds than this in one part are one common cause (a missing file, a moved button): running them again says nothing new
SPARE = 240       # seconds that must be left in the budget before each second run

One = Callable[[str], tuple[str, str, float, list[str]]]


def second_look(results: list, one: One, deadline: float | None, now: Callable[[], float] = time.time) -> list:
    """`results` with the outcome of the second run added to the notes of every red e2e; `one(name)` runs a test and gives (name, state, seconds, notes)."""
    reds = [r[0] for r in results if r[0].startswith("e2e") and r[1] == "FAIL" and not (r[3] and r[3][0].startswith("TIMEOUT budget"))]
    if not reds or len(reds) > MOST:
        return results
    note = {}
    for n in reds:
        if deadline is not None and deadline - now() < SPARE:
            note[n] = "again alone: no time left"
            continue
        _, state, dt, why = one(n)
        note[n] = f"again alone: OK ({dt:.0f} s): a race or the load of the runner" if state == "OK" else f"again alone: {state} ({dt:.0f} s): {(why or ['?'])[0][:120]}"
    return [(r[0], r[1], r[2], r[3] + [note[r[0]]]) if r[0] in note else r for r in results]
