"""Preserve the accepted T29 comparator before any T30 build on Ryder."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys


MERGED_T29 = "6e49a474f456f3993a9bec2a5a78ee84132005a6"
TESTED_T29 = "c28e353f9f0b9b43ba200e225e29732248c288b2"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--t29", required=True, type=Path)
    args = parser.parse_args()
    prior = args.t29.resolve()
    root = Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(prior / "out/T29"))
    import evidence as e

    e.verify()
    freeze_path = e.OUT / "freeze-v1.json"
    ledger_path = e.OUT / "validation-final-v1.json"
    audit_path = e.OUT / "fidelity-final-audit-v1.json"
    profile = e.OUT / "profile-after-v1.json"
    ledger = e.load(ledger_path)
    audit = e.load(audit_path)
    assert e.BASE == prior and e.git("rev-parse", "HEAD") == TESTED_T29
    assert ledger["pass_all"] and ledger["premerge_evidence_closed"]
    assert ledger["revision"] == TESTED_T29 and ledger["freeze_sha256"] == e.sha(freeze_path)
    assert ledger["source_sha256"] == e.hashes()
    assert ledger["fidelity_audit_sha256"] == e.sha(audit_path)
    assert audit["profile"]["profile_sha256"] == e.sha(profile)
    for path, digest in ledger["evidence_sha256"].items():
        assert e.sha(e.OUT / path) == digest, path

    def git(*args):
        return subprocess.check_output(["git", "-C", str(root), *args], text=True).strip()

    assert git("rev-parse", "HEAD") == MERGED_T29
    tracked = git("ls-files", "engine", "bindings").splitlines()
    paths = {}
    for path in tracked:
        assert e.sha(prior / path) == e.sha(root / path), path
        paths[path] = path

    archive = e.load(e.OUT / "artifact-archive-v1.json")
    assert archive["both_full_public_preflights_before_archive"]
    for row in archive["artifacts"]:
        original, saved = row["original"], row["archive"]
        assert e.sha(prior / original) == e.sha(prior / saved) == row["sha256"]
        paths[original] = original

    site = ".venv-pypy/lib/pypy3.11/site-packages/"
    for name in ("goal2rust", "goal2rust_engine", "goal2rust_engine-0.1.0.dist-info"):
        for path in sorted((prior / site / name).rglob("*")):
            if path.is_file() and "__pycache__" not in path.parts and path.suffix != ".pyc":
                relative = path.relative_to(prior).as_posix()
                paths[relative] = "pypy/" + relative.removeprefix(site)
    paths[str(profile.relative_to(prior))] = "profile-after-v1.json"

    target = root / ".cache/T30-baseline"
    target.mkdir(mode=0o700)
    hashes, source_map = {}, {}
    for source, relative in sorted(paths.items()):
        dest = target / relative
        dest.parent.mkdir(parents=True, exist_ok=True)
        with (prior / source).open("rb") as src, dest.open("xb") as dst:
            shutil.copyfileobj(src, dst)
        shutil.copystat(prior / source, dest)
        expected = e.sha(prior / source)
        assert e.sha(dest) == expected
        saved = dest.relative_to(root).as_posix()
        hashes[saved] = expected
        source_map[source] = saved

    snapshot = dict(
        revision=MERGED_T29,
        tested_revision=TESTED_T29,
        oracle=e.PIN,
        preserved_before_build=True,
        prior_freeze_sha256=e.sha(freeze_path),
        prior_ledger_sha256=e.sha(ledger_path),
        prior_fidelity_audit_sha256=e.sha(audit_path),
        prior_evidence_count=len(ledger["evidence_sha256"]),
        prior_source_count=len(ledger["source_sha256"]),
        source_map=source_map,
        source_and_binary_sha256=hashes,
    )
    with (target / "baseline-snapshot-v1.json").open("x") as stream:
        json.dump(snapshot, stream, indent=2, sort_keys=True)
        stream.write("\n")
    print(f"Preserved {len(hashes)} verified T29 files, including both native binaries and the full profile.")


if __name__ == "__main__":
    main()
