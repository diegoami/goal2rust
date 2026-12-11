"""Inventory the complete default-path offside-candidate call tree."""

import argparse
import ast
import hashlib
import importlib.util
import inspect
import json
from pathlib import Path
import subprocess


BASE = Path(__file__).resolve().parents[2]
ROOT = "0791:333F"
EXPECTED_SITES = {
    "0791:333F": [
        ("0791:30EA", "0791:3365", True),
        ("0791:30EA", "0791:3379", True),
        ("0791:2996", "0791:33CB", False),
        ("0791:2BE5", "0791:341A", True),
    ],
    "0791:30EA": [("0791:2974", "0791:30F9", True)],
}


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def inventory(profile_path):
    spec = importlib.util.spec_from_file_location("prior_inventory", BASE / "out/T26/inventory.py")
    prior = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prior)
    assert subprocess.check_output(["git", "-C", str(prior.ORACLE), "rev-parse", "HEAD"],
                                   text=True).strip() == prior.PIN
    assert not subprocess.check_output(["git", "-C", str(prior.ORACLE), "status", "--porcelain"])
    profile = json.loads(profile_path.read_text())
    assert profile["equal_to_fresh_state_v2"]
    assert profile["head"] == "c28e353f9f0b9b43ba200e225e29732248c288b2"
    assert profile["oracle"] == prior.PIN
    native = {address for address, count in profile["native_calls"].items() if count > 0}
    assert len(native) == 88
    ranked = sorted(((address, row) for address, row in profile["routines"].items()
                     if row["python_entries"]), key=lambda item: -item[1]["body_self_s"])
    assert [address for address, _ in ranked[:6]] == [
        "0791:6188", "0791:5049", "0791:5565", "0791:73BA", "0791:7621", ROOT
    ]

    bodies, boundaries = {}, set()
    todo = [ROOT]
    while todo:
        address = todo.pop()
        if address in bodies:
            continue
        if address in native:
            boundaries.add(address)
            continue
        entry = prior.ENTRIES[address]
        assert entry.stub is None and entry.return_stack_delta == 0
        node, calls = prior.sites(entry.fn)
        assert [(row["target"], row["ret_to"], row["far"]) for row in calls] == EXPECTED_SITES[address]
        scope = prior.owned(entry.fn)
        if address == "0791:30EA":
            # Regs.local16 is an attribute here. The ball.local16 helper is
            # reached by 333F through a separate bare call.
            assert not any(isinstance(c, ast.Name) and c.id == "local16" for c in ast.walk(node))
            collision, = [name for name in scope if name.startswith("original_match.port.ball.local16:")]
            del scope[collision]
        bodies[address] = dict(
            address=address, module=entry.fn.__module__, name=entry.fn.__name__,
            path=str(Path(inspect.getsourcefile(entry.fn)).relative_to(BASE)),
            line=node.lineno, end_line=node.end_lineno, ret=entry.ret, pop=entry.pop,
            long=entry.long, return_stack_delta=entry.return_stack_delta,
            sites=[dict(caller=address, **row) for row in calls], owned=scope,
        )
        todo.extend(row["target"] for row in calls)
    assert set(bodies) == set(EXPECTED_SITES)
    assert boundaries == {"0791:2974", "0791:2996", "0791:2BE5"}
    assert bodies[ROOT]["ret"] == "ret 2" and bodies["0791:30EA"]["ret"] == "retf 6"
    owned = {key: value for body in bodies.values() for key, value in body["owned"].items()}
    assert {row["symbol"].split(".")[-1] for row in owned.values()} == {
        "mark_offside_candidate", "slot_in_record_side", "local8", "local16", "s8", "s16", "cbw", "sx8", "mul"
    }
    sites = [row for body in bodies.values() for row in body["sites"]]
    moved = sum(profile["routines"][address]["python_entries"] for address in bodies)
    native_entries = sum(profile["native_calls"].values())
    assert moved == 1280 and native_entries == 2814710 and len(sites) == 5
    paths = {row["path"] for row in owned.values()}
    paths.update(f".cache/goal2-archaeology/runtime/original_match/port/{name}"
                 for name in ("runtime.py", "mem.py", "guest.py", "engine.py"))
    return dict(
        oracle=prior.PIN, root=ROOT, selection_profile_rank=6,
        higher_ranked_roots=[address for address, _ in ranked[:5]],
        profile_sha256=sha(profile_path), profile_head=profile["head"],
        boundaries=sorted(boundaries), bodies=bodies, guest_sites=sites, site_count=len(sites),
        owned_code_objects=owned, inventory_script_sha256=sha(Path(__file__)),
        source_sha256={path: sha(BASE / path) for path in sorted(paths)},
        prediction=dict(new_native_bodies=2, new_native_entries=moved, native_bodies=90,
                        native_entries=native_entries + moved,
                        python_entries=profile["python_guest_entries"] - moved,
                        total=profile["total_guest_entries"],
                        scope="Guest entry frequency on the bound fixture"),
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    report = inventory(args.profile)
    with args.out.open("x") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")
