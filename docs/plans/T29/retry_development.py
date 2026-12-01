"""Resume T29 development after the v1 Rust PATH failure, keeping v1 intact."""

from contextlib import ExitStack
import fcntl
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "out/T29"
sys.path.insert(0, str(OUT))

from develop import pure, sha, sources, wait_idle


def read(name):
    return json.loads((OUT / name).read_text())


def verify_v1(wired_sources):
    journal_path = OUT / "development-jobs-v1.jsonl"
    rows = [json.loads(line) for line in journal_path.read_text().splitlines()]
    exits = [(row["name"], row["code"]) for row in rows if row["event"] == "exit"]
    assert exits == [
        ("capture-input-audit-v1", 0),
        ("before-native-v1", 1),
        ("apply-native-v1", 0),
        ("build-cpython-development-v1", 1),
    ], exits
    assert rows[-1]["event"] == "exit" and not (OUT / "development-controller-v1.json").exists()
    assert "rustc, the rust compiler, is not installed or not in PATH" in (
        OUT / "build-cpython-development-v1.log"
    ).read_text()
    negative = (OUT / "before-native-v1.log").read_text()
    assert "AssertionError: None != 1" in negative and "Ran 1 test" in negative

    initial, = [row for row in rows if row["event"] == "controller"]
    wired, = [row for row in rows if row["event"] == "wiring-source-epoch"]
    assert wired["source_sha256"] == wired_sources
    for row in (initial, wired):
        assert row["source_sha256"].keys() == row["preserved_source_map"].keys()
        for source, archive in row["preserved_source_map"].items():
            assert sha(ROOT / archive) == row["source_sha256"][source], source

    audit = read("capture-input-audit-v1.json")
    capture = read("captures-v1.json")
    assert audit["pass_all"] and audit["actual_entry_shards"] == len(capture["private_shards"]) == 8
    assert capture["oracle"] == audit["oracle"] == pure.PIN
    files = {
        **capture["private_shards"],
        capture["private_file"]: capture["sha256"],
        capture["actual_drive_journal"]: audit["drive_journal_sha256"],
        "out/T29/captures-v1.json": audit["capture_receipt_sha256"],
        "out/T29/capture-inputs-v1.json": audit["source_manifest_sha256"],
        "out/T29/capture_input_audit.py": audit["script_sha256"],
    }
    baseline = read("baseline-snapshot-v1.json")["source_and_binary_sha256"]
    assert len(baseline) == audit["accepted_T28_baseline_files"] == 84
    for path, digest in {**files, **baseline}.items():
        assert sha(ROOT / path) == digest, path
    return {
        str(path.relative_to(ROOT)): sha(path)
        for path in [
            journal_path,
            OUT / "capture-input-audit-v1.json",
            OUT / "before-native-v1.log",
            OUT / "build-cpython-development-v1.log",
            OUT / "post-development-jobs-v1.jsonl",
            OUT / "post-development-controller-v1.log",
        ]
    }


def archive_sources(source_hashes):
    archive = ROOT / ".cache/T29-development-controller-sources"
    saved = {}
    for path, digest in source_hashes.items():
        dest = archive / digest
        if not dest.exists():
            with dest.open("xb") as stream:
                stream.write((ROOT / path).read_bytes())
        assert sha(dest) == digest, path
        saved[path] = str(dest.relative_to(ROOT))
    return saved


def retry(journal):
    pure.verify()
    bound_sources = sources()
    prior_evidence = verify_v1(bound_sources)
    controller = Path(__file__).resolve().relative_to(ROOT)
    source_hashes = {**bound_sources, str(controller): sha(ROOT / controller)}
    saved = archive_sources(source_hashes)
    journal(dict(event="controller", pid=os.getpid(), source_sha256=source_hashes,
                 preserved_source_map=saved, v1_evidence_sha256=prior_evidence))

    venv = ROOT / ".venv"
    cp = str(venv / "bin/python")
    pp = str(ROOT / ".venv-pypy/bin/python")
    maturin = str(venv / "bin/maturin")
    rust_path = os.pathsep.join([str(Path.home() / ".cargo/bin"), os.environ["PATH"]])
    for tool in ("cargo", "rustc"):
        assert shutil.which(tool, path=rust_path), tool
    env = dict(os.environ, PATH=rust_path, VIRTUAL_ENV=str(venv), PYTHONHASHSEED="0",
               PYTHONPATH=os.pathsep.join([str(ROOT / "engine/python"), str(pure.ORACLE / "runtime")]))
    jobs = []

    def verify_unchanged():
        assert sources() == bound_sources
        for path, digest in {**prior_evidence, str(controller): source_hashes[str(controller)]}.items():
            assert sha(ROOT / path) == digest, path

    def run(name, command, **extra_env):
        wait_idle()
        verify_unchanged()
        with (OUT / (name + ".log")).open("x") as log:
            child = subprocess.Popen(command, cwd=ROOT, env=dict(env, **extra_env), stdout=log,
                                     stderr=subprocess.STDOUT, start_new_session=True)
            journal(dict(event="start", name=name, pid=child.pid, command=command))
            print("START", name, child.pid, flush=True)
            code = child.wait()
        row = dict(name=name, pid=child.pid, code=code)
        journal(dict(event="exit", **row))
        print("EXIT", name, code, flush=True)
        assert code == 0, (name, code)
        jobs.append(row)
        verify_unchanged()

    receipt = OUT / "development-controller-v2.json"
    wheels = ROOT / ".cache/T29-development-pypy-wheels-v2"
    assert not receipt.exists() and not wheels.exists() and not (OUT / "development-probe-v1.json").exists()
    run("build-cpython-development-v2", [maturin, "develop", "--release", "--locked",
                                        "--manifest-path", "engine/Cargo.toml"])
    run("near-zone-development-v2", [cp, "-B", "-m", "unittest", "discover", "-s", "engine/tests",
                                    "-p", "test_near_zone.py", "-v"])
    run("development-probe-v2", [cp, "-B", "out/T29/development_probe.py"])
    public = ["-B", "-m", "unittest", "discover", "-s", "engine/tests", "-v"]
    run("public-cpython-development-v2", [cp, *public])
    run("rust-development-v2", ["cargo", "test", "--locked", "--manifest-path", "engine/Cargo.toml"])
    run("build-pypy-development-v2", [maturin, "build", "--release", "--locked", "--manifest-path",
                                     "engine/Cargo.toml", "--interpreter", pp, "--out", str(wheels)])
    wheel, = sorted(wheels.glob("*.whl"))
    run("install-pypy-development-v2", [pp, "-m", "pip", "install", "--no-index", "--no-deps",
                                       "--force-reinstall", str(wheel)])
    run("public-pypy-development-v2", [pp, *public], PYTHONPATH=str(pure.ORACLE / "runtime"))
    for label in ("cpython", "pypy"):
        summary = (OUT / f"public-{label}-development-v2.log").read_text()
        assert "Ran 110 tests" in summary and summary.rstrip().endswith("OK"), label
    report = dict(pass_all=True, development_only=True, accepted_canonical_evidence=False,
                  controller_pid=os.getpid(), processes=jobs, final_source_sha256=source_hashes,
                  preserved_source_map=saved, v1_evidence_sha256=prior_evidence,
                  source_unchanged_after_wiring=True)
    with receipt.open("x") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")


def main():
    with ExitStack() as stack:
        for name in ("capture", "development", "post-development"):
            lock = stack.enter_context((ROOT / f".cache/T29-{name}.lock").open("r"))
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        stream = stack.enter_context((OUT / "development-jobs-v2.jsonl").open("x"))

        def journal(row):
            stream.write(json.dumps(dict(time=time.time(), **row), sort_keys=True) + "\n")
            stream.flush()

        retry(journal)


if __name__ == "__main__":
    main()
