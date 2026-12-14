"""One frozen input ledger for every T30 candidate and baseline producer."""

import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

import capture_support as pure

BASE, ORACLE, PIN, TABLES, STATE = pure.BASE, pure.ORACLE, pure.PIN, pure.TABLES, pure.STATE
OUT = BASE / "out/T30"
PRIOR = BASE / "out/T29"
SNAPSHOT = BASE / ".cache/T30-baseline/baseline-snapshot-v1.json"
BASELINE = os.environ.get("GOAL2RUST_BASELINE") == "1"
ENGINE = BASE / (".cache/T30-baseline/engine" if BASELINE else "engine")
if sys.implementation.name == "cpython":
    sys.path.insert(0, str(ENGINE / "python"))
verify, image, deny_original = pure.verify, pure.image, pure.deny_original


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def load(path):
    return json.loads(path.read_text())


def git(*args):
    return subprocess.check_output(["git", *args], cwd=BASE, text=True).strip()


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, default=repr).encode()).hexdigest()


def campaign_sources():
    paths = {
        *OUT.glob("*.py"),
        OUT / "prior-gates.json",
        OUT / "canonical-expectations.json",
        *BASE.glob("docs/plans/T30/*.py"),
        *BASE.glob("engine/src/*.rs"),
        *BASE.glob("engine/tests/*.py"),
        *BASE.glob("engine/python/**/*.py"),
        *ORACLE.glob("runtime/original_match/**/*.py"),
        *ORACLE.glob("experiments/E036-match-port/*.py"),
        ORACLE / "experiments/E033-original-match-kit/save_boundaries.py",
    }
    # The cloud admission shim runs at interpreter start in every child: bind its tracked source and the
    # bytes installed in each campaign interpreter, and require them to be identical.
    shim = BASE / "tools/cloud_admission"
    for name in ("goal2rust_cloud_admission.py", "goal2rust_cloud_admission.pth"):
        paths.add(shim / name)
        for venv in (".venv", ".venv-pypy"):
            installed = list(BASE.glob(f"{venv}/lib/*/site-packages/{name}"))
            assert len(installed) == 1, (venv, name, installed)
            assert sha(installed[0]) == sha(shim / name), ("installed shim differs from its source", installed[0])
            paths.add(installed[0])
    paths.update(BASE / name for name in [
        "engine/Cargo.toml", "engine/Cargo.lock", "engine/pyproject.toml", "requirements-build.txt",
        ".github/workflows/build.yml", "docs/plans/T30/attestation/sitecustomize.py",
        "tools/campaign_attestation.py", "tools/backend_receipt.py", "tools/attest_checkpoint.py",
    ])
    return {str(p.relative_to(BASE)): sha(p) for p in sorted(paths)}


def prior_bindings():
    ledger = load(PRIOR / "validation-final-v1.json")
    assert ledger["pass_all"] and ledger["canonical_groups"] == 111 and ledger["timing_groups"] == 24
    remap = load(SNAPSHOT)["source_map"]
    primary = {remap.get(name, name): value for name, value in ledger["source_sha256"].items()}
    assert len(primary) == 3759 and len(ledger["evidence_sha256"]) == 355
    assert len(ledger["supplemental_source_sha256"]) == 3
    audit = load(SNAPSHOT)
    assert audit["preserved_before_build"] and audit["prior_fidelity_audit_sha256"] == ledger["fidelity_audit_sha256"]
    assert audit["prior_freeze_sha256"] == ledger["freeze_sha256"]
    assert audit["prior_ledger_sha256"] == sha(PRIOR / "validation-final-v1.json")
    return {
        **primary,
        **{"out/T29/" + name: value for name, value in ledger["evidence_sha256"].items()},
        **ledger["supplemental_source_sha256"],
    }


def development_bindings():
    capture = load(OUT / "captures-v1.json")
    baseline = load(SNAPSHOT)
    earlier = {
        **capture["source_sha256"],
        **capture["private_shards"],
        capture["private_file"]: capture["sha256"],
        **baseline["source_and_binary_sha256"],
    }
    for receipt, row_key, map_key in [
        ("development-controller-v1.json", "final_source_sha256", "initial_preserved_source_map"),
        ("development-controller-v2.json", "final_source_sha256", "initial_preserved_source_map"),
        ("development-probe-v2.json", "executed_source_sha256", "preserved_source_map"),
        ("live-observers-v1.json", "executed_source_sha256", "preserved_source_map"),
    ]:
        report = load(OUT / receipt)
        assert report["pass_all"]
        earlier.update({saved: report[row_key][name] for name, saved in report[map_key].items()})
    post = load(OUT / "post-development-controller-v2.json")
    assert post["pass_all"] and post["source_unchanged"]
    for name, saved in post["bound_epoch"].items():
        assert sha(BASE / saved) == Path(saved).name, saved
        earlier[saved] = Path(saved).name
    for log in ["development-jobs-v1.jsonl", "development-jobs-v2.jsonl",
                "post-development-jobs-v1.jsonl", "post-development-jobs-v2.jsonl"]:
        for line in (OUT / log).read_text().splitlines():
            row = json.loads(line)
            saved = row.get("preserved_source_map") or row.get("bound_epoch")
            if saved:
                hashes = row.get("source_sha256", row.get("template_sha256", {}))
                if hashes:
                    earlier.update({saved_path: hashes[name] for name, saved_path in saved.items()
                                    if name in hashes})
                else:
                    for saved_path in saved.values():
                        assert sha(BASE / saved_path) == Path(saved_path).name, saved_path
                        earlier[saved_path] = Path(saved_path).name
    # The development-epoch plan (v1) was sealed against the test source and probe of that epoch, which
    # are preserved by hash; the live test file and probe are bound by the final plan (v2) below.
    plan = load(OUT / "proof-plan-v1.json")
    archive = ".cache/T30-post-development-sources/"
    earlier.update({
        archive + plan["test_source_sha256"]: plan["test_source_sha256"],
        "out/T30/inventory-v1.json": plan["inventory_sha256"],
        "docs/plans/T30/branch_probe.py": plan["branch_probe_sha256"],
    })
    final = load(OUT / "proof-plan-v2.json")
    assert final["inventory_sha256"] == plan["inventory_sha256"]
    earlier.update({
        "engine/tests/test_offside_candidate.py": final["test_source_sha256"],
        "out/T30/offside_candidate_probe.py": final["branch_probe_sha256"],
    })
    return earlier


def all_bindings():
    sources = load(OUT / "source-inputs-v1.json")["sources"]
    artifact_file = OUT / "artifact-archive-v1.json"
    artifacts = load(artifact_file)["artifacts"]
    previous = {**prior_bindings(), **development_bindings(), **sources}
    for artifact in artifacts:
        for location in ("original", "archive"):
            previous[artifact[location]] = artifact["sha256"]
    paths = {BASE / name for name in previous}
    paths.add(SNAPSHOT)
    paths.update(OUT / name for name in [
        "source-inputs-v1.json", "artifact-archive-v1.json",
        "inventory-v1.json", "capture-inputs-v1.json", "capture-drives-v1.jsonl",
        "captures-v1.json", "capture-input-audit-v1.json", "proof-plan-v1.json", "proof-plan-v2.json",
        "plan-proofs-v2.log",
        "development-probe-v2.json", "live-observers-v1.json", "development-controller-v2.json",
        "post-development-controller-v2.json", "development-controller-v1.json",
        "development-jobs-v1.jsonl", "development-jobs-v2.jsonl",
        "post-development-jobs-v1.jsonl", "post-development-jobs-v2.jsonl",
        "before-native-v1.log", "development-controller-v1.log", "development-controller-v2.log",
        "public-cpython-development-v2.log", "public-pypy-development-v2.log",
        "public-cpython-preflight-v1.log", "public-pypy-preflight-v1.log", "rust-development-v2.log",
    ])
    result = {str(path.relative_to(BASE)): sha(path) for path in sorted(paths)}
    for path, want in previous.items():
        assert result[path] == want, path
    return result


def hashes():
    from goal2rust import machine
    import goal2rust_engine.goal2rust_engine as extension

    expected = all_bindings()
    loaded = Path(extension.__file__).resolve().relative_to(BASE).as_posix()
    row, = [a for a in load(OUT / "artifact-archive-v1.json")["artifacts"]
            if a["interpreter"] == sys.implementation.name]
    baseline = load(SNAPSHOT)["source_map"]
    wanted = baseline[row["original"]] if BASELINE else row["original"]
    assert loaded == wanted and expected[wanted] == sha(BASE / loaded), loaded
    assert sha(Path(machine.__file__)) == expected[str((ENGINE / "python/goal2rust/machine.py").relative_to(BASE))]
    frozen = OUT / "freeze-v1.json"
    if frozen.exists():
        assert expected == load(frozen)["source_sha256"], "canonical freeze changed"
    return expected


def select(backend):
    if backend == "rust":
        from goal2rust import install
        install()


def identity(match):
    core = getattr(match.m, "_core", None)
    return dict(
        machine_type=type(match.m).__module__ + "." + type(match.m).__name__,
        native_calls={} if core is None else core.native_calls,
        arm=("baseline" if BASELINE else "candidate") if core is not None else "plain",
        bridge_fast_calls={} if core is None else core.bridge_fast_calls,
    )


def write(path, report, before):
    report.update(oracle=PIN, source_sha256=before, source_unchanged=before == hashes(),
                  python=sys.version, node=platform.node())
    assert report["source_unchanged"]
    with Path(path).open("x") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")
