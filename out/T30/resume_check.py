"""Validation of a campaign journal before a resume (no dependency, so it can be tested alone).

A journal may be resumed only by the same freeze and the same admission mode that started it:
a stage exit or milestone from another freeze, a spliced journal, a failed stage, or a run that mixes
admission modes (rereview finding 3) must never carry results across. Returns (done stages, milestones).
"""
import json


def validate(rows, freeze_sha256, admission):
    controllers = [row for row in rows if row["event"] == "controller"]
    assert controllers and rows[0] is controllers[0] and not controllers[0]["resumed"], \
        "the journal does not start with the original controller row"
    assert all(row["freeze_sha256"] == freeze_sha256 for row in controllers), \
        "the journal belongs to another freeze: file it, do not resume it"
    assert all(row["resumed"] for row in controllers[1:]), "a second original controller row"
    modes = {row.get("admission", "default") for row in controllers}
    assert modes == {admission}, \
        f"the journal's admission mode {sorted(modes)} differs from this run's {admission!r}: file it, do not resume it"
    done, milestones = set(), set()
    for row in rows:
        assert not (row["event"] == "exit" and row["code"]), \
            "a stage failed: the attempt is rejected, not resumable; preserve it whole"
        if row["event"] == "exit":
            done.add(row["name"])
        elif row["event"] == "milestone":
            milestones.add(row["name"])
    return done, milestones


def load(path, freeze_sha256, admission):
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    return validate(rows, freeze_sha256, admission)
