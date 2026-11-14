from mockingbird.tips import check_tip, check_tips, extract_numbers

COMPUTED = {
    "elbow_user": 97.4,
    "elbow_ref": 88.0,
    "elbow_diff": 9.4,
    "release_ratio_user": 1.18,
    "release_ratio_ref": 1.26,
    "knee_diff": -12.0,
}


def test_extract_numbers_skips_list_marker():
    nums = extract_numbers("2. Raise your release by 8% to 126%.")
    assert [n.text for n in nums] == ["8%", "126%"]
    assert all(n.is_percent for n in nums)


def test_accepts_rounded_numbers():
    tip = "Your elbow is at 97 degrees at the set point versus 88 for the reference."
    assert check_tip(tip, COMPUTED).ok


def test_accepts_percent_of_ratio_and_dropped_sign():
    tip = "You release at 118% of body height; the reference is at 126%. Bend 12 degrees more."
    assert check_tip(tip, COMPUTED).ok


def test_rejects_planted_wrong_number():
    tip = "Your elbow is 15 degrees wider than the reference at the set point."
    res = check_tip(tip, COMPUTED)
    assert not res.ok
    assert [n.text for n in res.unmatched] == ["15"]


def test_precision_matters():
    # 97.0 claims more precision than 97.4 supports.
    assert not check_tip("Elbow at 97.0 degrees.", COMPUTED).ok
    assert check_tip("Elbow at 97.4 degrees.", COMPUTED).ok


def test_requires_a_number():
    assert "tip cites no number" in check_tip("Keep your elbow in.", COMPUTED).problems


def test_drill_note_numbers_allowed_when_passed():
    tip = "Your elbow is 9.4 degrees wide; do 3 sets of 10 one-hand form shots."
    assert not check_tip(tip, COMPUTED).ok
    assert check_tip(tip, COMPUTED, extra_allowed=[3, 10]).ok


def test_blocks_medical_language():
    tip = "Your knee bends 12 degrees less; this could cause knee pain, see a physio."
    res = check_tip(tip, COMPUTED)
    assert not res.ok
    assert any("medical" in p for p in res.problems)


def test_check_tips_batch():
    results = check_tips(["Elbow 97 deg.", "Elbow 50 deg."], COMPUTED)
    assert [r.ok for r in results] == [True, False]
