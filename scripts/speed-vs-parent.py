#!/usr/bin/env python3
"""Fails if this commit made one of Tempo's modes slower than the commit before it.

Usage: speed-vs-parent.py OLD_COMPARE NEW_COMPARE

Both arguments are `compare` programs (crates/native/src/bin/compare.rs), built from the
two commits. They run in turns, old, new, new, old, and so on, on the same machine, and
each mode keeps its best speed. A Tempo mode that is more than 10% slower than before
fails. The hand-written engine is the same code in both, so how much its speed differs
shows how noisy the machine is.
"""

import subprocess
import sys

ROUNDS = 3
LEAST = 0.90
TEMPO_MODES = (
    "Tempo, simple mode (interpreter)",
    "Tempo, faster mode (VM)",
    "Tempo, generated Rust code",
)
CONTROL = "Hand-written engine"


def speeds(program):
    """Runs one `compare` and reads each mode's speed (million positions per second)."""
    out = subprocess.run([program], check=True, capture_output=True, text=True).stdout
    found = {}
    for line in out.splitlines():
        for mode in TEMPO_MODES + (CONTROL,):
            if line.startswith(mode):
                found[mode] = float(line.split()[-1])
    return found


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    old, new = sys.argv[1], sys.argv[2]
    best = {old: {}, new: {}}
    for i in range(ROUNDS):
        for program in (old, new) if i % 2 == 0 else (new, old):
            for mode, speed in speeds(program).items():
                best[program][mode] = max(best[program].get(mode, 0), speed)

    print(f"{'mode':<34} {'before':>8} {'after':>8} {'change':>8}")
    failed = False
    for mode in TEMPO_MODES + (CONTROL,):
        before, after = best[old][mode], best[new][mode]
        ratio = after / before
        mark = ""
        if mode in TEMPO_MODES and ratio < LEAST:
            failed = True
            mark = "  too slow"
        print(f"{mode:<34} {before:>8.2f} {after:>8.2f} {ratio - 1:>+8.1%}{mark}")
    print("\n(Speeds in million positions per second. The hand-written engine didn't change,")
    print("so its difference is the machine's noise.)")
    if failed:
        sys.exit(f"A Tempo mode is more than {1 - LEAST:.0%} slower than before this commit.")
    print("No mode got slower.")


if __name__ == "__main__":
    main()
