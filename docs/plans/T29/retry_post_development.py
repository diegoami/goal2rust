"""Run the prepared proof gates after the versioned T29 development retry."""

from contextlib import ExitStack
import fcntl
import json
import os
from pathlib import Path
import subprocess
import time

from post_development import B, O, P, TEMPLATES, archive, hashes, pure, sha, stopped, wait_idle


def main():
    pure.verify()
    with ExitStack() as stack:
        for name in ("capture", "development", "post-development"):
            lock = stack.enter_context((B / f".cache/T29-{name}.lock").open("r"))
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        run_proofs(stack)


def run_proofs(stack):
    dependency = O / "development-controller-v2.json"
    development = json.loads(dependency.read_text())
    pid = development["controller_pid"]
    assert stopped(pid, "retry_development.py")
    assert development["pass_all"] and development["source_unchanged_after_wiring"]
    for path, digest in development["final_source_sha256"].items():
        assert sha(B / path) == digest, path

    v1_journal = O / "post-development-jobs-v1.jsonl"
    initial, = [json.loads(line) for line in v1_journal.read_text().splitlines()]
    assert initial["event"] == "controller"
    assert not (O / "post-development-v1.json").exists()
    for path, digest in initial["template_sha256"].items():
        assert sha(B / path) == sha(B / initial["preserved_source_map"][path]) == digest, path

    receipt = O / "post-development-v2.json"
    live_path = O / "live-development-v1.json"
    plan_path = O / "proof-plan-v1.json"
    assert all(not path.exists() for path in (receipt, live_path, plan_path, *(O / name for name in TEMPLATES))
               ), "Proof outputs must be fresh"
    stream = stack.enter_context((O / "post-development-jobs-v2.jsonl").open("x"))

    def journal(row):
        stream.write(json.dumps(dict(time=time.time(), **row), sort_keys=True) + "\n")
        stream.flush()

    for name in TEMPLATES:
        with (O / name).open("xb") as target:
            target.write((P / name).read_bytes())
    controller = Path(__file__).resolve().relative_to(B)
    before = {**hashes(), str(controller): sha(B / controller), str(dependency.relative_to(B)): sha(dependency)}
    saved = archive(before)
    journal(dict(event="source-epoch", pid=os.getpid(), source_sha256=before,
                 preserved_source_map=saved, development_controller_stopped=pid))

    def verify_unchanged():
        assert {**hashes(), str(controller): sha(B / controller),
                str(dependency.relative_to(B)): sha(dependency)} == before

    cp = str(B / ".venv/bin/python")
    env = dict(os.environ, PYTHONHASHSEED="0", PYTHONPATH=os.pathsep.join(
        [str(B / "engine/python"), str(pure.ORACLE / "runtime")]))
    jobs = []
    for name, args in (
        ("live-development-v2", ["out/T29/live_observers.py", "--development", "--out", str(live_path)]),
        ("plan-proofs-v2", ["out/T29/plan_proofs.py", "--out", str(plan_path)]),
    ):
        wait_idle()
        verify_unchanged()
        with (O / f"{name}.log").open("x") as log:
            child = subprocess.Popen([cp, "-u", "-B", *args], cwd=B, env=env, stdout=log,
                                     stderr=subprocess.STDOUT, start_new_session=True)
            journal(dict(event="start", name=name, pid=child.pid))
            print("START", name, child.pid, flush=True)
            code = child.wait()
        row = dict(name=name, pid=child.pid, code=code)
        journal(dict(event="exit", **row))
        print("EXIT", name, code, flush=True)
        assert code == 0, (name, code)
        jobs.append(row)
        verify_unchanged()

    live = json.loads(live_path.read_text())
    assert live["pass_all"] and live["comparisons"] == 800 and len(live["scenarios"]) == 5
    assert all(row["comparisons"] == row["effect_witnesses"] == 160 and row["hits"]
               and all(row["hits"].values()) for row in live["scenarios"].values())
    plan = json.loads(plan_path.read_text())
    assert plan["distinct_error_selectors"] == len(plan["preseal_reached_errors"]) > 0
    assert len(plan["branch_outcomes"]) == 8
    report = dict(pass_all=True, development_only=True, accepted_canonical_evidence=False,
                  controller_pid=os.getpid(), development_controller_stopped=pid, jobs=jobs,
                  source_sha256=before, preserved_source_map=saved, source_unchanged=True,
                  live_comparisons=800, distinct_error_selectors=plan["distinct_error_selectors"],
                  branch_outcomes=plan["branch_outcomes"])
    with receipt.open("x") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")


if __name__ == "__main__":
    main()
