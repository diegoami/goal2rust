"""One frozen input ledger for every T29 candidate and baseline producer."""

import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

import capture_support as pure

BASE, ORACLE, PIN, TABLES, STATE = pure.BASE, pure.ORACLE, pure.PIN, pure.TABLES, pure.STATE
OUT = BASE / "out/T29"
PRIOR = BASE / "out/T28"
BASELINE = os.environ.get("GOAL2RUST_BASELINE") == "1"
ENGINE = BASE / (".cache/T29-baseline/engine" if BASELINE else "engine")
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
        *BASE.glob("docs/plans/T29/*.py"),
        *BASE.glob("engine/src/*.rs"),
        *BASE.glob("engine/tests/*.py"),
        *BASE.glob("engine/python/**/*.py"),
        *ORACLE.glob("runtime/original_match/**/*.py"),
        *ORACLE.glob("experiments/E036-match-port/*.py"),
        ORACLE / "experiments/E033-original-match-kit/save_boundaries.py",
    }
    paths.update(BASE / name for name in [
        "engine/Cargo.toml", "engine/Cargo.lock", "engine/pyproject.toml", "requirements-build.txt",
        ".github/workflows/build.yml", "docs/plans/T29/attestation/sitecustomize.py",
        "tools/campaign_attestation.py", "tools/backend_receipt.py", "tools/attest_checkpoint.py",
    ])
    return {str(p.relative_to(BASE)): sha(p) for p in sorted(paths)}


def prior_bindings():
    ledger = load(PRIOR / "validation-final-v1.json")
    assert ledger["pass_all"]
    remap = load(OUT / "baseline-snapshot-v1.json")["source_map"]
    primary = {remap.get(name, name): value for name, value in ledger["source_sha256"].items()}
    assert len(primary) == 3061 and len(ledger["evidence_sha256"]) == 338
    assert len(ledger["supplemental_source_sha256"]) == 5
    audit = load(BASE / ".cache/T28-merged-binding-audit-v1.json")
    assert audit["pass_all"] and audit["identical_tree"] and audit["controller_stopped"]
    return {
        **primary,
        **{"out/T28/" + name: value for name, value in ledger["evidence_sha256"].items()},
        **ledger["supplemental_source_sha256"],
        ".cache/T28-merged-binding-audit-v1.json": load(
            OUT / "baseline-snapshot-v1.json"
        )["accepted_merged_audit_sha256"],
    }


def development_bindings():
    capture = load(OUT / "captures-v1.json")
    baseline = load(OUT / "baseline-snapshot-v1.json")
    earlier = {
        **capture["source_sha256"],
        **capture["private_shards"],
        capture["private_file"]: capture["sha256"],
        **baseline["source_and_binary_sha256"],
    }
    for receipt, row_key in [
        ("development-controller-v2.json", "final_source_sha256"),
        ("post-development-v2.json", "source_sha256"),
        ("development-probe-v1.json", "executed_source_sha256"),
        ("live-development-v1.json", "executed_source_sha256"),
    ]:
        report = load(OUT / receipt)
        assert report["pass_all"]
        earlier.update({saved: report[row_key][name] for name, saved in report["preserved_source_map"].items()})
    for log in ["development-jobs-v1.jsonl", "post-development-jobs-v1.jsonl"]:
        for line in (OUT / log).read_text().splitlines():
            row = json.loads(line)
            if "preserved_source_map" in row:
                hashes = row.get("source_sha256", row.get("template_sha256"))
                earlier.update({saved: hashes[name] for name, saved in row["preserved_source_map"].items()})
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
    paths.update(OUT / name for name in [
        "source-inputs-v1.json", "artifact-archive-v1.json", "baseline-snapshot-v1.json",
        "inventory-v1.json", "capture-inputs-v1.json", "capture-drives-v1.jsonl",
        "captures-v1.json", "capture-input-audit-v1.json", "proof-plan-v1.json",
        "development-probe-v1.json", "live-development-v1.json", "development-controller-v2.json",
        "post-development-v2.json", "development-jobs-v1.jsonl", "development-jobs-v2.jsonl",
        "post-development-jobs-v1.jsonl", "post-development-jobs-v2.jsonl", "before-native-v1.log",
        "build-cpython-development-v1.log", "public-cpython-development-v2.log",
        "public-pypy-development-v2.log", "public-cpython-preflight-v1.log",
        "public-pypy-preflight-v1.log", "rust-development-v2.log",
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
    baseline = load(OUT / "baseline-snapshot-v1.json")["source_map"]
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
