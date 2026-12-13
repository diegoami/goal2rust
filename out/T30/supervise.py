"""Run the frozen T30 fidelity gates, including the lifecycle and ALL75 producers."""

import fcntl
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

import evidence as e
from cloud_gate import idle

B, O = e.BASE, e.OUT
sys.path.insert(0, str(B))
CP = str(B / ".venv/bin/python")
PP = str(B / ".venv-pypy/bin/python")
ORACLE_PATH = str(e.ORACLE / "runtime")
CP_PATH = os.pathsep.join([str(B / "engine/python"), ORACLE_PATH, str(B)])
NEW = e.load(O / "canonical-expectations.json")


class Campaign:
    def __init__(self, journal, done=(), milestones=()):
        self.journal = journal
        self.done = set(done)
        self.milestones = set(milestones)
        self.frozen = e.hashes()
        self.env = dict(os.environ, PYTHONHASHSEED="0", PYTHONDONTWRITEBYTECODE="1",
                        PYTHONPATH=CP_PATH)
        self.env["PATH"] = str(Path.home() / ".cargo/bin") + os.pathsep + self.env["PATH"]

    def preserve(self, paths):
        """Move partial output of an interrupted stage aside whole; never delete or overwrite."""
        found = [p for p in paths if p.exists()]
        if not found:
            return
        n = 1
        while (O / f"interrupted-{n}").exists():
            n += 1
        dest = O / f"interrupted-{n}"
        dest.mkdir()
        for path in found:
            shutil.move(str(path), str(dest / path.name))
        self.journal(dict(event="preserved-partial", dest=dest.name, files=[p.name for p in found]))
        print("PRESERVED PARTIAL", dest.name, [p.name for p in found], flush=True)

    def once(self, name, step):
        if name in self.milestones:
            print("SKIP COMPLETED STEP", name, flush=True)
            return
        step()
        self.journal(dict(event="milestone", name=name))
        self.milestones.add(name)

    def drain(self, queue, limit):
        running = {}
        completed = []
        failures = []
        next_progress = time.monotonic() + 30
        try:
            while queue or running:
                if queue and not failures and len(running) < limit and idle():
                    name, command, extra = queue.pop(0)
                    if name in self.done:
                        print("SKIP COMPLETED", name, flush=True)
                        completed.append(name)
                        continue
                    out = [Path(command[command.index("--out") + 1])] if "--out" in command else []
                    self.preserve([O / f"{name}.log", *out])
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
                    assert f"Ran {NEW['public_tests']} tests" in summary
                    assert summary.rstrip().endswith(("OK", "OK (skipped=1)"))
                else:
                    assert f"{NEW['rust_unit_tests']} passed; 0 failed" in summary
                if not (O / f"{name}.status.json").exists():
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
        local29 = {"gc_parity.py", "observer_matrix.py", "run_legacy.py",
                   "prior_scoped_write_errors.py", "near_zone_differential.py", "live_observers.py"}
        test_command = ["-B", "-m", "unittest", "discover", "-s", "engine/tests", "-v"]
        for name, prior, script, *args in e.load(O / "prior-gates.json"):
            if name == "public-cpython-v1":
                yield name, [CP, *test_command], {}
            elif name == "public-pypy-v1":
                yield name, [CP, "-B", str(O / "public_by_module.py"), "--python", PP,
                             "--expect", str(NEW["public_tests"])], \
                    {"PYTHONPATH": ORACLE_PATH + os.pathsep + str(B)}
            elif name == "rust-unit-v1":
                yield name, ["cargo", "test", "--locked", "--manifest-path", "engine/Cargo.toml"], {}
            else:
                if "--out" in args:
                    args[-1] = str(O / args[-1])
                command = [CP, "-u", "-B"]
                if prior == "out/T29":
                    command += [str(O / "prior29.py"), script]
                else:
                    command += [str(O / "run_prior.py"), prior, script]
                yield name, [*command, *args], {}

    def fidelity(self):
        jobs = list(self.prior_jobs())
        assert len(jobs) == 107
        # Attempt 16 failed in a stage that ran 11 hours after the cheap, never-run
        # ones. The drive, lifecycle, ALL75, profile and attestation tail now runs
        # first (about an hour); the long prior proofs and verify-proofs follow.
        # Every stage and assertion is unchanged; only the order differs.
        taps_python = [job for job in jobs if job[0] == "taps-python-v1"]
        assert len(taps_python) == 1
        long_jobs = [job for job in jobs if job[0] != "taps-python-v1"]
        new_jobs = []
        for suite in ("normal", "body", "output", "returns"):
            name = f"offside-candidate-{suite}-v1"
            args = [CP, "-u", "-B", str(O / "offside_candidate_differential.py"), "--suite", suite,
                    "--out", str(O / (name + ".json"))]
            new_jobs.append((name, args, {}))
        new_jobs.append(("offside-candidate-live-v1", [CP, "-u", "-B", str(O / "live_observers.py"),
                                                  "--out", str(O / "offside-candidate-live-v1.json")], {}))
        self.drain([*taps_python, ("taps-rust-v1", [
            CP, "-B", str(O / "run_prior.py"), "out/T28", "run_receipt.py", "--backend", "rust",
            "--mode", "taps", "--out", str(O / "taps-rust-v1.json"),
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
            if f"{stage}-v1" not in self.done:
                self.preserve([stage_dir])
            stage_dir.mkdir(exist_ok=True)
            folders[stage] = stage_dir
            hook = B / "docs/plans/T30/attestation"
            env = dict(GOAL2RUST_T30_STAGE=stage, GOAL2RUST_T30_ARM="candidate",
                       GOAL2RUST_T30_ATTEST=str(stage_dir),
                       GOAL2RUST_T30_FREEZE=str(O / "freeze-v1.json"),
                       PYTHONPATH=os.pathsep.join([str(hook), str(B), CP_PATH]))
            family = stage == "family-ALL"
            cmd = [CP, "-u", "-B", str(O / ("run_family.py" if family else "run_check.py")),
                   "--out", str(O / ("family-ALL-rust-v1.jsonl" if family else "check-v1.json"))]
            if family:
                cmd.extend(["--attest", str(stage_dir)])
            jobs.append((f"{stage}-v1", cmd, env))
        jobs.append(("profile-after-v1", [CP, "-u", "-B", str(O / "run_prior.py"),
                                          "out/T28", "profile_machine.py",
                                          "--out", str(O / "profile-after-v1.json")], {}))
        self.drain(jobs, 1)
        self.once("verify-attestations", lambda: self.verify_attestations(folders))
        self.once("finish-family", lambda: subprocess.run(
            [CP, "-B", str(O / "finish_family.py")], cwd=B, env=self.env, check=True))
        self.verify_comparisons()
        # The new proofs and their verifier run before the eleven hours of inherited proofs.
        self.drain(new_jobs, 1)
        self.once("verify-new-proofs", lambda: subprocess.run(
            [CP, "-B", str(O / "verify_proofs.py"), "--new-only"], cwd=B, env=self.env, check=True))
        self.drain(long_jobs, 1)
        self.once("verify-proofs", lambda: subprocess.run(
            [CP, "-B", str(O / "verify_proofs.py")], cwd=B, env=self.env, check=True))

    def compare_drive(self):
        plain, rust = [e.load(O / f"taps-{backend}-v1.json") for backend in ("python", "rust")]
        for key in ("oracle", "input_state_sha256", "events", "events_sha256", "result_sha256",
                    "records_sha256", "memory_sha256", "stretches", "taps"):
            assert plain[key] == rust[key], key
        assert plain["arm"] == "plain" and rust["arm"] == "candidate"
        assert len(rust["native_calls"]) == NEW["native_bodies"]
        assert all(rust["native_calls"][address] > 0 for address in NEW["native_addresses"])
        assert all(rust["bridge_fast_calls"][t] > 0 for t in ("u8", "u16", "write"))

    def verify_attestations(self, folders):
        from tools.campaign_attestation import verify_receipts
        address = NEW["native_address"]
        # T30 adds two native bodies (the 0791:30EA closure root and 0791:333F), so
        # the reached set is the T29 historical set plus both inventory bodies.
        new_bodies = set(e.load(O / "inventory-v1.json")["bodies"])
        assert new_bodies == set(NEW["native_addresses"]) and address in new_bodies
        for stage, count in (("check", NEW["lifecycle_machines"]),
                             ("family-ALL", NEW["all75_machines"])):
            historical = {name for name, calls in
                          e.load(e.PRIOR / f"attest-{stage}-verified-v1.json")["native_calls"].items()
                          if calls > 0}
            result = verify_receipts(folders[stage], O / "freeze-v1.json", stage, "candidate",
                                     "cpython", count, NEW["native_bodies"], address)
            reached = {name for name, calls in result["native_calls"].items() if calls > 0}
            assert reached == historical | new_bodies, (stage, sorted(reached ^ (historical | new_bodies)))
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
        assert profile["equal_to_fresh_state_v2"] and profile["total_guest_entries"] == NEW["profile_total_guest_entries"]
        assert len(profile["routines"]) == NEW["profile_routines"]
        assert len(profile["native_calls"]) == NEW["profile_native_calls"]
        # The migration claim, per body: each new body's native count is exactly its Python entry count
        # in the saved T29 profile, and nothing else moved.
        saved = e.load(e.PRIOR / "profile-after-v1.json")
        moved = {address: saved["routines"][address]["python_entries"] for address in NEW["native_addresses"]}
        assert moved == NEW["moved_entries"] and all(address not in saved["native_calls"] for address in moved)
        assert profile["native_calls"] == {**saved["native_calls"], **moved}
        assert profile["python_guest_entries"] == saved["python_guest_entries"] - sum(moved.values())


def main():
    resume = "--resume" in sys.argv[1:]
    e.verify()
    freeze = O / "freeze-v1.json"
    assert e.load(freeze)["revision"] == e.git("rev-parse", "HEAD")
    lock_path = B / ".cache/T30-supervisor.lock"
    with lock_path.open("a+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        journal_path = O / "jobs-v1.jsonl"
        done, milestones = set(), set()
        if resume:
            rows = [json.loads(line) for line in journal_path.read_text().splitlines()]
            controllers = [row for row in rows if row["event"] == "controller"]
            # A journal of another freeze (or a spliced one) must never carry exits or milestones across.
            assert controllers and rows[0] is controllers[0] and not controllers[0]["resumed"], \
                "the journal does not start with the original controller row"
            assert all(row["freeze_sha256"] == e.sha(freeze) for row in controllers), \
                "the journal belongs to another freeze: file it, do not resume it"
            assert all(row["resumed"] for row in controllers[1:]), "a second original controller row"
            for row in rows:
                assert not (row["event"] == "exit" and row["code"]), \
                    "a stage failed: the attempt is rejected, not resumable; preserve it whole"
                if row["event"] == "exit":
                    done.add(row["name"])
                elif row["event"] == "milestone":
                    milestones.add(row["name"])
        with journal_path.open("a" if resume else "x") as stream:
            lock.seek(0)
            lock.truncate()
            lock.write(str(os.getpid()))
            lock.flush()

            def journal(row):
                stream.write(json.dumps(dict(time=time.time(), **row), sort_keys=True) + "\n")
                stream.flush()

            journal(dict(event="controller", pid=os.getpid(), freeze_sha256=e.sha(freeze),
                         resumed=resume, admission=os.environ.get("GOAL2RUST_ADMISSION", "default")))
            campaign = Campaign(journal, done, milestones)
            campaign.fidelity()
            e.write(O / "fidelity-v1.json", {
                "pass_all": True, "freeze_sha256": e.sha(freeze), "revision": e.git("rev-parse", "HEAD"),
                "controller_pid": os.getpid(), "fidelity_processes": 116,
            }, campaign.frozen)


if __name__ == "__main__":
    main()
