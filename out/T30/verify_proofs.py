"""Verify every inherited proof and the offside-candidate proofs on the T30 artifact."""

import json
import sys

import evidence as e


def load(name):
    return e.load(e.OUT / f"{name}.json")


def load29(name):
    return e.load(e.BASE / "out/T29" / f"{name}.json")


def verify_prior_proofs():
    # The accepted T28 validator keeps the inherited per-body assertions in one
    # contiguous section. The T30 freeze binds that file via the T29 ledger.
    validator = e.BASE / "out/T28" / "validate_final_v2.py"
    source = validator.read_text()
    start = source.index("legacy=load('legacy-v1')")
    end = source.index("for name in ['public-cpython-v1','public-pypy-v1']:", start)
    assertions = source[start:end]
    exec(compile(assertions, str(validator), "exec"), dict(e=e, json=json, load=load, sha=e.sha))

    # T28's cumulative helper also checks historical absolute profile counts and
    # reads historical attestations. Those receipts remain bound by the ledger.
    # The replayed receiver and earlier proof receipts come from this campaign.
    # T30's own full profile and attestation checks run after their producers.
    sys.path.insert(0, str(e.BASE / "out/T28"))
    try:
        from new_proof_assertions import check_new

        def load_receiver(name):
            if name in {"profile-after-v1", "proof-plan-v1"}:
                return e.load(e.BASE / "out/T28" / f"{name}.json")
            # T28's receiver chain names its 640-comparison, 4-scenario matrix
            # live-observers-v1; in this campaign that run is receiver-live-observers-v1.
            return load("receiver-live-observers-v1" if name == "live-observers-v1" else name)

        check_new(load_receiver)
    finally:
        sys.path.pop(0)


def verify_t29_inherited():
    # The accepted T29 near-player-zone proofs, re-run fresh on this artifact
    # against T29's own plan, inventory and genuine captures.
    plan = load29("proof-plan-v1")
    inventory = load29("inventory-v1")
    assert plan["test_source_sha256"] == e.sha(e.BASE / "engine/tests/test_near_zone.py")
    assert plan["inventory_sha256"] == e.sha(e.BASE / "out/T29/inventory-v1.json")
    assert plan["branch_probe_sha256"] == e.sha(e.BASE / "out/T29/branch_probe.py")
    assert plan["distinct_error_selectors"] == len(plan["preseal_reached_errors"]) == 24
    root, = inventory["bodies"]
    proof = load("near-zone-normal-v1")
    assert proof["all_equal"] and proof["control_scope_verified"] and proof["all_inventory_helper_scope"]
    assert sum(row["total"] for row in proof["comparisons"].values()) == 4096
    assert proof["captures"] == {root: 8}
    assert proof["owned_code_objects"] == inventory["owned_code_objects"]
    for field in ("source_owned_calls", "outside_native_owned_calls", "nondefault_owned_calls"):
        assert set(proof[field]) == set(inventory["owned_code_objects"]) and all(proof[field].values())
    assert proof["closure_checks"] == {root: 2096}
    assert proof["branch_comparisons"] == 320 and sorted(proof["branches"]) == plan["branch_outcomes"]
    assert all(proof["branches"].values()) and proof["variants"] == 64
    assert proof["error_comparisons"] == plan["error_comparisons"] == 3840
    assert len(proof["errors_seen"]) == 24 and all(proof["errors_seen"].values())
    for suite, total in (("body", 2096), ("output", 14672)):
        proof = load(f"near-zone-{suite}-v1")
        assert proof["control_scope_verified"] and not proof["all_equal"] and proof["differences"]
        rows = proof["comparisons"]
        assert sum(row["total"] for row in rows.values()) == total
        assert all(row["equal"] == 0 for row in rows.values())
        if suite == "output":
            for control in range(437, 444):
                assert sum(row["total"] for key, row in rows.items()
                           if key.endswith(f"/control{control}")) == 2096
    returns = load("near-zone-returns-v1")
    assert set(returns["return_controls"]) == {"0791:4500"}
    row = returns["return_controls"]["0791:4500"]
    assert row["total"] == 160 and row["reached"] == row["detected"] > 0
    live = load("near-zone-live-v1")
    assert live["pass_all"] and live["comparisons"] == 800 and len(live["scenarios"]) == 5
    assert all(row["comparisons"] == row["effect_witnesses"] == 160 and row["hits"]
               and all(row["hits"].values()) for row in live["scenarios"].values())


def verify_t30_new():
    plan = load("proof-plan-v2")
    inventory = load("inventory-v1")
    assert plan["test_source_sha256"] == e.sha(e.BASE / "engine/tests/test_offside_candidate.py")
    assert plan["inventory_sha256"] == e.sha(e.OUT / "inventory-v1.json")
    assert plan["branch_probe_sha256"] == e.sha(e.OUT / "offside_candidate_probe.py")
    plan_sha, probe_sha = e.sha(e.OUT / "proof-plan-v2.json"), e.sha(e.OUT / "offside_candidate_probe.py")
    selectors = {f"{root}/{row['selector']}" for root, rows in plan["errors"].items() for row in rows}
    assert plan["distinct_error_selectors"] == len(plan["preseal_reached_errors"]) == 67
    assert all(row["error"] is not None for row in plan["preseal_reached_errors"].values())
    proof = load("offside-candidate-normal-v1")
    assert proof["all_equal"] and proof["control_scope_verified"] and proof["all_inventory_helper_scope"]
    assert sum(row["total"] for row in proof["comparisons"].values()) == 8192
    assert proof["captures"] == {root: 8 for root in inventory["bodies"]}
    assert proof["owned_code_objects"] == inventory["owned_code_objects"]
    for field in ("source_owned_calls", "outside_native_owned_calls", "nondefault_owned_calls"):
        assert set(proof[field]) == set(inventory["owned_code_objects"]) and all(proof[field].values())
    assert proof["closure_checks"] == {root: 2096 for root in inventory["bodies"]}
    assert proof["plan_sha256"] == plan_sha and proof["probe_source_sha256"] == probe_sha
    assert proof["branch_comparisons"] == 640 and sorted(proof["branches"]) == plan["branch_outcomes"]
    assert all(proof["branches"].values()) and proof["variants"] == 128
    assert proof["error_comparisons"] == plan["error_comparisons"] == 10720
    assert set(proof["errors_seen"]) == selectors and len(selectors) == 67 and all(proof["errors_seen"].values())
    for suite, total in (("body", 4192), ("output", 29344)):
        proof = load(f"offside-candidate-{suite}-v1")
        assert proof["control_scope_verified"] and not proof["all_equal"] and proof["differences"]
        assert proof["plan_sha256"] == plan_sha
        rows = proof["comparisons"]
        assert sum(row["total"] for row in rows.values()) == total
        assert all(row["equal"] == 0 for row in rows.values())
        if suite == "output":
            for control in range(447, 461):
                assert sum(row["total"] for key, row in rows.items()
                           if key.endswith(f"/control{control}")) == 2096
    returns = load("offside-candidate-returns-v1")
    assert set(returns["return_controls"]) == {site["ret_to"] for site in inventory["guest_sites"]}
    for row in returns["return_controls"].values():
        assert row["total"] == 160 and row["reached"] == row["detected"] > 0
    live = load("offside-candidate-live-v1")
    assert live["pass_all"] and live["comparisons"] == 960 and len(live["scenarios"]) == 6
    assert all(row["comparisons"] == row["effect_witnesses"] == 160 and row["hits"]
               and all(row["hits"].values()) for row in live["scenarios"].values())


def main():
    e.verify()
    before = e.hashes()
    if "--new-only" in sys.argv[1:]:
        # Early check of the offside-candidate receipts alone (run right after they are written); the
        # complete verification below still runs once every prior receipt exists. Writes nothing.
        for suite in ("normal", "body", "output", "returns", "live"):
            proof = e.load(e.OUT / f"offside-candidate-{suite}-v1.json")
            assert proof["source_unchanged"] and proof["source_sha256"] == before, suite
        verify_t30_new()
        print("T30 offside-candidate receipts verified", flush=True)
        return
    names = [name for name, prior, script, *extra in e.load(e.OUT / "prior-gates.json") if script != "tests"]
    names += ["public-cpython-v1.status", "public-pypy-v1.status", "rust-unit-v1.status"]
    names += ["near-zone-" + suite + "-v1" for suite in ("normal", "body", "output", "returns", "live")]
    names += ["offside-candidate-" + suite + "-v1" for suite in ("normal", "body", "output", "returns", "live")]
    receipt_digests = {}
    for name in names:
        path = e.OUT / f"{name}.json"
        proof = e.load(path)
        assert proof["source_unchanged"] and proof["source_sha256"] == before, name
        receipt_digests[path.name] = e.sha(path)

    gc = load("gc-parity-v1")
    assert gc["pass_all"] and len(gc["cases"]) == 20
    observers = load("observer-matrix-v2")
    assert observers["pass_all"] and observers["error_comparisons"] == 252
    assert all(observers["errors_seen"].values())
    verify_prior_proofs()
    verify_t29_inherited()
    verify_t30_new()
    e.write(e.OUT / "combined-proofs-v1.json", dict(pass_all=True, receipts=receipt_digests,
                                                    distinct_error_selectors=67,
                                                    branch_outcomes=len(load("proof-plan-v2")["branch_outcomes"])), before)


if __name__ == "__main__":
    main()
