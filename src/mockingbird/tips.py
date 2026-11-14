"""Tip checking: every number in a tip must come from the comparison.

The LLM tip writer (added later) is untrusted. Before a tip is shown, ``check_tip``
pulls every number out of it and requires each one to match a value the pipeline
actually computed, allowing only for rounding. It also requires at least one cited
number per tip and rejects anything that drifts into medical or injury advice.
"""

from __future__ import annotations

import re
from collections.abc import Iterable, Mapping
from dataclasses import dataclass, field

# A number, optionally signed, optionally followed by a percent sign.
_NUMBER = re.compile(r"(?<![\w.])([-+]?\d+(?:\.\d+)?)(\s*%)?")

# Leading list markers like "1." or "2)" are formatting, not claims.
_LIST_MARKER = re.compile(r"^\s*\d+[.)]\s+")

_MEDICAL = re.compile(
    r"\b(injur\w*|pain\w*|sprain\w*|strain\w*|tendon\w*|tendinitis|ligament\w*|"
    r"doctor|physician|physio\w*|physical therap\w*|diagnos\w*|surgery|medic\w*|rehab\w*)\b",
    re.IGNORECASE,
)


@dataclass(frozen=True)
class CitedNumber:
    text: str
    value: float
    is_percent: bool
    decimals: int


@dataclass
class TipCheck:
    tip: str
    ok: bool
    numbers: list[CitedNumber] = field(default_factory=list)
    unmatched: list[CitedNumber] = field(default_factory=list)
    problems: list[str] = field(default_factory=list)


def extract_numbers(text: str) -> list[CitedNumber]:
    text = _LIST_MARKER.sub("", text)
    out = []
    for m in _NUMBER.finditer(text):
        num = m.group(1)
        decimals = len(num.split(".")[1]) if "." in num else 0
        out.append(CitedNumber(m.group(0).strip(), float(num), bool(m.group(2)), decimals))
    return out


def _matches(n: CitedNumber, value: float, abs_tol: float) -> bool:
    # Allow the rounding implied by how many decimals the tip used (52 matches 51.7, but
    # 52.0 does not), and allow sign to be dropped ("5 degrees less" for a diff of -5).
    tol = max(0.5 * 10.0**-n.decimals, abs_tol)
    candidates = [value]
    if n.is_percent:
        candidates.append(value * 100)  # ratio 0.62 written as 62%
    return any(abs(abs(n.value) - abs(c)) <= tol + 1e-9 for c in candidates)


def check_tip(
    tip: str,
    computed: Mapping[str, float],
    extra_allowed: Iterable[float] = (),
    abs_tol: float = 0.0,
    require_number: bool = True,
) -> TipCheck:
    """Check one tip against the computed metric values.

    ``computed`` holds every number the tip may cite (user means, reference values,
    differences, spreads). ``extra_allowed`` covers numbers from retrieved drill notes,
    such as "3 sets of 10".
    """
    allowed = list(computed.values()) + list(extra_allowed)
    numbers = extract_numbers(tip)
    unmatched = [n for n in numbers if not any(_matches(n, v, abs_tol) for v in allowed)]
    problems = []
    if unmatched:
        problems.append("numbers not in comparison: " + ", ".join(n.text for n in unmatched))
    if require_number and not numbers:
        problems.append("tip cites no number")
    if m := _MEDICAL.search(tip):
        problems.append(f"medical or injury language: {m.group(0)!r}")
    return TipCheck(tip, not problems, numbers, unmatched, problems)


def check_tips(tips: Iterable[str], computed: Mapping[str, float], **kwargs) -> list[TipCheck]:
    return [check_tip(t, computed, **kwargs) for t in tips]
