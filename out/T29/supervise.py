"""Run the frozen T29 fidelity gates, including the F3 attestation producers."""

import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import evidence as e
from host_gate import idle, wait_idle

B, O = e.BASE, e.OUT
sys.path.insert(0, str(B))
CP = str(B / ".venv/bin/python")
PP = str(B / ".venv-pypy/bin/python")
ORACLE_PATH = str(e.ORACLE / "runtime")
CP_PATH = os.pathsep.join([str(B / "engine/python"), ORACLE_PATH, str(B)])
NEW_EXPECTATIONS = e.load(O / "canonical-expectations.json")


class Campaign:
    def __init__(self, journal):
        self.journal = journal
        self.frozen = e.hashes()
        self.env = dict(os.environ, PYTHONHASHSEED="0", PYTHONDONTWRITEBYTECODE="1",
                        PYTHONPATH=CP_PATH)
        self.env["PATH"] = str(Path.home() / ".cargo/bin") + os.pathsep + self.env["PATH"]

    def drain(self, queue, limit):
        running = {}
        completed = []
        failures = []
        next_progress = time.monotonic() + 30
        try:
            while queue or running:
                if queue and not failures and len(running) < limit and idle():
                    name, command, extra = queue.pop(0)
                    assert e.hashes() == self.frozen
                    log = (O / f"{name}.log").open("x")
                    try:
                        child = subprocess.Popen(command, cwd=B, env=dict(self.env, **extra),
                                                 stdout=log, stderr=subprocess.STDOUT,
                                                 start_new_session=True)
                    except BaseException:
                        log.close()
                        raise
                    running[name] = child, log
                    self.journal(dict(event="start", name=name, pid=child.pid, command=command))
                    print("START", name, child.pid, flush=True)
                for name, (child, log) in list(running.items()):
                    code = child.poll()
                    if code is None:
                        continue
                    log.close()
                    del running[name]
                    self.journal(dict(event="exit", name=name, pid=child.pid, code=code))
                    print("EXIT", name, code, flush=True)
                    if code:
                        failures.append((name, code))
                    else:
                        completed.append(name)
                family = O / "family-ALL-rust-v1.jsonl"
                if family.exists() and not failures:
                    self.capture_prefixes(family)
                if failures and not running:
                    raise AssertionError(("Rejected stage; preserve the frozen attempt", failures))
                now = time.monotonic()
                if now >= next_progress:
                    print("ACTIVE", ",".join(running), "PENDING", len(queue), flush=True)
                    next_progress = now + 30
                if running or queue:
                    time.sleep(2)
        finally:
            for name, (child, log) in running.items():
                code = child.wait()
                log.close()
                self.journal(dict(event="exit", name=name, pid=child.pid, code=code))
        assert e.hashes() == self.frozen
        for name in completed:
            if name in {"public-cpython-v1", "public-pypy-v1", "rust-unit-v1"}:
                summary = (O / f"{name}.log").read_text()
                if name.startswith("public-"):
                    assert f"Ran {NEW_EXPECTATIONS['public_tests']} tests" in summary
                    assert summary.rstrip().endswith(("OK", "OK (skipped=1)"))
                else:
                    assert "11 passed; 0 failed" in summary
                e.write(O / f"{name}.status.json", {"exit_code": 0}, self.frozen)

    def capture_prefixes(self, family):
        lines = family.read_bytes().splitlines(keepends=True)
        for count in (10, 20, 30, 60):
            report = O / f"compare-progress-{count}-v1.json"
            if len(lines) >= count and lines[count - 1].endswith(b"\n") and not report.exists():
                for script in ("progress_snapshot.py", "compare_progress.py"):
                    subprocess.run([CP, "-B", str(O / script), str(count)], cwd=B,
                                   env=self.env, check=True)

    def prior_jobs(self):
        local = {"gc_parity.py", "observer_matrix.py", "run_legacy.py",
                 "prior_scoped_write_errors.py"}
        test_command = ["-B", "-m", "unittest", "discover", "-s", "engine/tests", "-v"]
        for name, script, *args in e.load(O / "prior-gates.json"):
            if name == "public-cpython-v1":
                yield name, [CP, *test_command], {}
            elif name == "public-pypy-v1":
                yield name, [PP, *test_command], {"PYTHONPATH": ORACLE_PATH + os.pathsep + str(B)}
            elif name == "rust-unit-v1":
                yield name, ["cargo", "test", "--locked", "--manifest-path", "engine/Cargo.toml"], {}
            else:
                if "--out" in args:
                    args[-1] = str(O / args[-1])
                command = [CP, "-u", "-B"]
                command += [str(O / script)] if script in local else [str(O / "run_prior.py"), script]
                yield name, [*command, *args], {}

    def fidelity(self):
        jobs = list(self.prior_jobs())
        assert len(jobs) == 102
        for suite in ("normal", "body", "output", "returns"):
            name = f"near-zone-{suite}-v1"
            args = [CP, "-u", "-B", str(O / "near_zone_differential.py"), "--suite", suite,
                    "--out", str(O / (name + ".json"))]
            jobs.append((name, args, {}))
        jobs.append(("near-zone-live-v1", [CP, "-u", "-B", str(O / "live_observers.py"),
                                          "--out", str(O / "near-zone-live-v1.json")], {}))
        self.drain(jobs, 3)
        subprocess.run([CP, "-B", str(O / "verify_proofs.py")], cwd=B, env=self.env, check=True)
        self.drain([("taps-rust-v1", [
            CP, "-B", str(O / "run_prior.py"), "run_receipt.py", "--backend", "rust", "--mode",
            "taps", "--out", str(O / "taps-rust-v1.json"),
        ], {})], 1)
        self.compare_drive()
        quiet = 0
        while quiet < 3:
            loads = os.getloadavg()
            quiet = quiet + 1 if max(loads[:2]) < 4 and idle() else 0
            print("WAIT FOR QUIET HOST", loads, quiet, "/3", flush=True)
            if quiet < 3:
                time.sleep(10)

        folders = {}
        jobs = []
        for stage in ("family-ALL", "check"):
            stage_dir = O / f"attest-{stage}-v1"
            stage_dir.mkdir()
            folders[stage] = stage_dir
            hook = B / "docs/plans/T29/attestation"
            env = dict(GOAL2RUST_T29_STAGE=stage, GOAL2RUST_T29_ARM="candidate",
                       GOAL2RUST_T29_ATTEST=str(stage_dir),
                       GOAL2RUST_T29_FREEZE=str(O / "freeze-v1.json"),
                       PYTHONPATH=os.pathsep.join([str(hook), str(B), CP_PATH]))
            family = stage == "family-ALL"
            cmd = [CP, "-u", "-B", str(O / ("run_family.py" if family else "run_check.py")),
                   "--out", str(O / ("family-ALL-rust-v1.jsonl" if family else "check-v1.json"))]
            if family:
                cmd.extend(["--attest", str(stage_dir)])
            jobs.append((f"{stage}-v1", cmd, env))
        jobs.append(("profile-after-v1", [CP, "-u", "-B", str(O / "run_prior.py"),
                                          "profile_machine.py", "--out", str(O / "profile-after-v1.json")], {}))
        self.drain(jobs, 3)
        self.verify_attestations(folders)
        subprocess.run([CP, "-B", str(O / "finish_family.py")], cwd=B, env=self.env, check=True)
        self.verify_comparisons()

    def compare_drive(self):
        plain, rust = [e.load(O / f"taps-{backend}-v1.json") for backend in ("python", "rust")]
        for key in ("oracle", "input_state_sha256", "events", "events_sha256", "result_sha256",
                    "records_sha256", "memory_sha256", "stretches", "taps"):
            assert plain[key] == rust[key], key
        assert plain["arm"] == "plain" and rust["arm"] == "candidate"
        assert len(rust["native_calls"]) == NEW_EXPECTATIONS["native_bodies"]
        assert rust["native_calls"][NEW_EXPECTATIONS["native_address"]] > 0
        assert all(rust["bridge_fast_calls"][t] > 0 for t in ("u8", "u16", "write"))

    def verify_attestations(self, folders):
        from tools.campaign_attestation import verify_receipts
        historical = e.load(e.PRIOR / "post-exit-audit-v2.json")["attested_native_bodies"]
        address = NEW_EXPECTATIONS["native_address"]
        for stage, count in (("check", NEW_EXPECTATIONS["lifecycle_machines"]),
                             ("family-ALL", NEW_EXPECTATIONS["all75_machines"])):
            result = verify_receipts(folders[stage], O / "freeze-v1.json", stage, "candidate",
                                     "cpython", count, NEW_EXPECTATIONS["native_bodies"], address)
            reached = {name for name, calls in result["native_calls"].items() if calls > 0}
            assert reached == set(historical[stage]) | {address}
            e.write(O / f"attest-{stage}-verified-v1.json", result, self.frozen)
        check = e.load(O / "check-v1.json")
        assert check["state"] and check["exit_code"] == 0
        assert set(check["checks"]) == {"engine", "interactive", "goals", "knockout"}
        assert all(row["pass"] for row in check["checks"].values())

    def verify_comparisons(self):
        all75 = O / "family-ALL-rust-v1.jsonl"
        lines = all75.read_bytes().splitlines(keepends=True)
        f40 = e.load(O / "F40-selection-v1.json")
        assert f40["source_sha256"] == e.sha(all75) and len(f40["lines"]) == 40
        selected = [lines[row["line"] - 1] for row in f40["lines"]]
        assert b"".join(selected) == (O / "family-F40-rust-v1.jsonl").read_bytes()
        for family in ("ALL", "F40"):
            assert e.load(O / f"compare-{family}-v1.status.json")["exit_code"] == 0
        for count in (10, 20, 30, 60):
            raw = O / f"family-progress-{count}-v1.jsonl"
            comparison = e.load(O / f"compare-progress-{count}-v1.json")
            assert raw.read_bytes() == b"".join(lines[:count])
            assert comparison["expected"] == count and comparison["pass_all"]
            assert comparison["candidate_sha256"] == e.sha(raw)
        profile = e.load(O / "profile-after-v1.json")
        assert profile["equal_to_fresh_state_v2"] and profile["total_guest_entries"] == 3103685
        assert len(profile["routines"]) == 422 and len(profile["native_calls"]) == 88
        assert profile["native_calls"][NEW_EXPECTATIONS["native_address"]] > 0


def main():
    e.verify()
    freeze = O / "freeze-v1.json"
    assert e.load(freeze)["revision"] == e.git("rev-parse", "HEAD")
    lock_path = B / ".cache/T29-supervisor.lock"
    with lock_path.open("a+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        with (O / "jobs-v1.jsonl").open("x") as stream:
            lock.seek(0)
            lock.truncate()
            lock.write(str(os.getpid()))
            lock.flush()

            def journal(row):
                stream.write(json.dumps(dict(time=time.time(), **row), sort_keys=True) + "\n")
                stream.flush()

            journal(dict(event="controller", pid=os.getpid(), freeze_sha256=e.sha(freeze)))
            campaign = Campaign(journal)
            campaign.fidelity()
            e.write(O / "fidelity-v1.json", {
                "pass_all": True, "freeze_sha256": e.sha(freeze), "revision": e.git("rev-parse", "HEAD"),
                "controller_pid": os.getpid(), "fidelity_processes": 111,
            }, campaign.frozen)


if __name__ == "__main__":
    main()
