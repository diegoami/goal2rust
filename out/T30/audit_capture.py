"""Audit genuine T30 captures and the saved T29 baseline after the writer exits."""

import hashlib
import json
import os
from pathlib import Path
import pickle
import subprocess

import capture_support as source


BASE = source.BASE
OUT = BASE / "out/T30"


def load(path):
    return json.loads(path.read_text())


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verify_capture():
    source.verify()
    input_path = OUT / "capture-inputs-v1.json"
    capture_path = OUT / "captures-v1.json"
    inventory_path = OUT / "inventory-v1.json"
    manifest, receipt, inventory = map(load, (input_path, capture_path, inventory_path))
    assert manifest["pure_oracle_only"] and manifest["no_candidate_or_candidate_test_imports"]
    assert receipt["source_unchanged"] and not receipt["original_bytes_committed"]
    assert manifest["oracle"] == receipt["oracle"] == inventory["oracle"] == source.PIN
    assert receipt["source_manifest_sha256"] == sha(input_path)
    assert receipt["source_sha256"] == manifest["source_sha256"]
    for path, digest in manifest["source_sha256"].items():
        assert sha(BASE / path) == digest, path
    assert sorted(receipt["captures"]) == manifest["capture_bodies"] == sorted(inventory["bodies"])
    assert all(value == 8 for value in receipt["captures"].values())
    bundle_path = BASE / receipt["private_file"]
    assert sha(bundle_path) == receipt["sha256"]
    bundle = pickle.loads(bundle_path.read_bytes())
    grouped = {root: [] for root in manifest["capture_bodies"]}
    journal = BASE / receipt["actual_drive_journal"]
    rows = [json.loads(line) for line in journal.read_text().splitlines()]
    assert rows and {row["drive"] for row in rows} == set(range(1, len(rows) + 1))
    assert all(row["runner_idle"] and row["guard_unchanged"] and row["source_unchanged"]
               and row["exit"] == "genuine-prefix-or-complete-drive" for row in rows)
    for path, digest in sorted(receipt["private_shards"].items()):
        path = BASE / path
        assert sha(path) == digest
        shard = pickle.loads(path.read_bytes())
        assert shard["oracle"] == source.PIN and shard["source_manifest_sha256"] == sha(input_path)
        assert any(row["drive"] == shard["drive"] for row in rows)
        memory, regs, entry = shard["state"]
        assert len(memory) == 0x110000 and 0 <= entry[0] <= 0xFFFF and isinstance(entry[1], bool)
        assert all(isinstance(value, int) for value in regs.values())
        grouped[shard["root"]].append(shard["state"])
    assert len(receipt["private_shards"]) == 16 and grouped == bundle
    assert set(bundle) == set(receipt["captures"]) and all(len(value) == 8 for value in bundle.values())
    try:
        os.kill(receipt["pid"], 0)
    except ProcessLookupError:
        pass
    else:
        raise AssertionError(f"Capture writer {receipt['pid']} is still present")

    snapshot = BASE / ".cache/T30-baseline/baseline-snapshot-v1.json"
    baseline = load(snapshot)
    for path, expected in baseline["source_and_binary_sha256"].items():
        assert sha(BASE / path) == expected, path
    tracked = subprocess.check_output(["git", "ls-files", "engine", "bindings"], cwd=BASE, text=True)
    for path in tracked.splitlines():
        assert sha(BASE / path) == baseline["source_and_binary_sha256"][baseline["source_map"][path]], path
    report = dict(pass_all=True, oracle=source.PIN, input_bindings=len(manifest["source_sha256"]),
                  genuine_shards=len(receipt["private_shards"]), capture_pid_stopped=receipt["pid"],
                  baseline_files=len(baseline["source_and_binary_sha256"]), drives=len(rows),
                  capture_receipt_sha256=sha(capture_path), source_manifest_sha256=sha(input_path),
                  drive_journal_sha256=sha(journal), baseline_snapshot_sha256=sha(snapshot),
                  script_sha256=sha(Path(__file__)))
    with (OUT / "capture-input-audit-v1.json").open("x") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")
    print(f"Verified {report['genuine_shards']} genuine entries and {report['baseline_files']} saved baseline files.")


if __name__ == "__main__":
    verify_capture()
