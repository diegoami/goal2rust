"""Build and preflight both final interpreters before archiving and freezing T30."""

from contextlib import ExitStack
import fcntl
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

import evidence as e
from cloud_gate import wait_idle

B, O = e.BASE, e.OUT
CP = str(B / ".venv/bin/python")
PP = str(B / ".venv-pypy/bin/python")


def prepare(journal):
    e.verify()
    before = e.campaign_sources()
    assert not e.git("status", "--porcelain", "--untracked-files=no")
    plan = e.load(O / "proof-plan-v2.json")
    assert plan["distinct_error_selectors"] == plan["error_execution_rows"] == 67
    assert plan["error_comparisons"] == 67 * 160 and len(plan["branch_outcomes"]) == 17
    assert plan["test_source_sha256"] == e.sha(B / "engine/tests/test_offside_candidate.py")
    assert plan["branch_probe_sha256"] == e.sha(O / "offside_candidate_probe.py")
    assert "loop-enter:no" in plan["branch_outcomes"] and "identity-gate:no-flag" in plan["branch_outcomes"]
    for name in ["development-controller-v2.json", "post-development-controller-v2.json"]:
        report = e.load(O / name)
        assert report["pass_all"] and report["development_only"]
    for path, want in {**e.prior_bindings(), **e.development_bindings()}.items():
        assert e.sha(B / path) == want, path
    jobs = e.load(O / "prior-gates.json")
    assert len(jobs) == len({row[0] for row in jobs}) == 107
    for _, prior, script, *args in jobs:
        assert script == "tests" or (B / prior / script).is_file()
    assert not (O / "freeze-v1.json").exists()
    journal(dict(event="controller", pid=os.getpid(), source_sha256=before))

    env = dict(os.environ, PYTHONHASHSEED="0", PYTHONDONTWRITEBYTECODE="1")
    env["PATH"] = str(Path.home() / ".cargo/bin") + os.pathsep + env["PATH"]

    def run(name, args, **extra):
        wait_idle()
        assert e.campaign_sources() == before
        with (O / f"{name}.log").open("x") as log:
            child = subprocess.Popen(args, cwd=B, env=dict(env, **extra), stdout=log,
                                     stderr=subprocess.STDOUT, start_new_session=True)
            journal(dict(event="start", name=name, pid=child.pid, command=args))
            print("START", name, child.pid, flush=True)
            code = child.wait()
        journal(dict(event="exit", name=name, pid=child.pid, code=code))
        print("EXIT", name, code, flush=True)
        assert code == 0, (name, code)
        assert e.campaign_sources() == before

    maturin = str(B / ".venv/bin/maturin")
    manifest = ["--manifest-path", "engine/Cargo.toml"]
    wheels = B / ".cache/T30-final-pypy-wheels-v1"
    assert not wheels.exists()
    run("build-cpython-final-v1", [maturin, "develop", "--release", "--locked", *manifest],
        VIRTUAL_ENV=str(B / ".venv"))
    run("build-pypy-final-v1", [maturin, "build", "--release", "--locked", *manifest,
                               "--interpreter", PP, "--out", str(wheels)])
    wheel, = sorted(wheels.glob("*.whl"))
    run("install-pypy-final-v1", [PP, "-m", "pip", "install", "--no-index", "--no-deps",
                                 "--force-reinstall", str(wheel)])

    tests = ["-B", "-m", "unittest", "discover", "-s", "engine/tests", "-v"]
    runtimes = [
        ("cpython", CP, [B / "engine/python", e.ORACLE / "runtime", B]),
        ("pypy", PP, [e.ORACLE / "runtime", B]),
    ]
    preflights = {}
    expected_tests = e.load(O / "canonical-expectations.json")["public_tests"]
    for name, python, paths in runtimes:
        search = os.pathsep.join(map(str, paths))
        stage = f"public-{name}-preflight-v1"
        command = [python, *tests]
        if name == "pypy":  # one process over the whole suite exceeds the cloud memory cap
            command = [CP, "-B", str(O / "public_by_module.py"), "--python", PP,
                       "--expect", str(expected_tests)]
        run(stage, command, PYTHONPATH=search)
        log = O / f"{stage}.log"
        summary = log.read_text()
        assert f"Ran {expected_tests} tests" in summary
        assert summary.rstrip().endswith("OK") or summary.rstrip().endswith("OK (skipped=1)")
        preflights[name] = e.sha(log)

    archive = B / ".cache/T30-artifacts"
    archive.mkdir()
    rows = []
    code = "import goal2rust_engine.goal2rust_engine as native; print(native.__file__)"
    for name, python, paths in runtimes:
        search = os.pathsep.join(map(str, paths))
        origin = Path(subprocess.check_output([python, "-B", "-c", code], cwd=B, text=True,
                                             env=dict(env, PYTHONPATH=search)).strip()).resolve()
        target = archive / name / origin.name
        target.parent.mkdir()
        shutil.copy2(origin, target)
        assert e.sha(target) == e.sha(origin)
        rows.append(dict(interpreter=name, original=str(origin.relative_to(B)),
                         archive=str(target.relative_to(B)), sha256=e.sha(target),
                         public_preflight_sha256=preflights[name]))

    def save(name, value):
        with (O / name).open("x") as stream:
            json.dump(value, stream, indent=2, sort_keys=True)
            stream.write("\n")

    assert e.campaign_sources() == before
    save("artifact-archive-v1.json", dict(artifacts=rows, both_full_public_preflights_before_archive=True))
    save("source-inputs-v1.json", dict(sources=before))
    sources = e.all_bindings()
    save("freeze-v1.json", dict(oracle=e.PIN, revision=e.git("rev-parse", "HEAD"),
                               source_sha256=sources, artifact_archive="out/T30/artifact-archive-v1.json",
                               prior_proof_jobs=107, new_proof_jobs=5, proof_pool_limit=3,
                               public_pypy_mode="one-process-per-test-module"))
    assert e.all_bindings() == sources
    print("FROZEN", len(sources), "bindings", e.sha(O / "freeze-v1.json"), flush=True)


def main():
    with ExitStack() as stack:
        for phase in ["capture", "development", "post-development"]:
            lock = stack.enter_context((B / f".cache/T30-{phase}.lock").open("r"))
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        stream = stack.enter_context((O / "preparation-jobs-v1.jsonl").open("x"))

        def journal(row):
            stream.write(json.dumps(dict(time=time.time(), **row), sort_keys=True) + "\n")
            stream.flush()

        prepare(journal)


if __name__ == "__main__":
    main()
