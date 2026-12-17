"""T35 step timing: the quiet four-arm timing campaign at the pinned oracle.

    PYTHONHASHSEED=0 python out/T35/timing.py --out-dir DIR --freeze FREEZE.json [--baseline-engine DIR]
        [--oracle D] [--archaeology D] [--attempts 32]

A parameterised copy of out/T30/performance.py (frozen: its paths, freeze and receipts are T30's, and its arms run the
frozen scripts that assert the previous oracle). The rules are the same: three rounds, rotated four arms (saved baseline,
candidate, CPython, PyPy) each on its own physical core, three quiet start observations (1 and 5 minute load below 4, runners
known and idle) before every round, every arm start/end load below 4, continuous load below 8, outputs of all arms equal,
a whole contaminated campaign preserved and repeated, never a substituted sample. An arm is out/T35/run_receipt_arm.py (the frozen
run_receipt.py at the pinned oracle), so each cpu-ARM-rN-vK.json carries the oracle commit and tree digest, and the campaign
report and selection carry them too. `--freeze` is the new combined frozen artifact's freeze: its `oracle` must be this oracle
and every listed file must still hash to its digest at the start and the end. Without a quiet host nothing is measured.
"""
import argparse
import hashlib
import json
import os
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common  # noqa: E402
from tools import oracle_bind  # noqa: E402

ARMS = ('baseline', 'candidate', 'python', 'pypy')
SAME = ['oracle', 'oracle_commit', 'oracle_source_sha256', 'input_state_sha256', 'events', 'events_sha256',
        'result_sha256', 'records_sha256', 'memory_sha256', 'stretches']


def check_freeze(freeze, found):
    data = json.loads(Path(freeze).read_text())
    if data.get('oracle') != found['oracle']:
        raise oracle_bind.OracleRefused(f'the freeze names oracle {data.get("oracle")!r}, not {found["oracle"]!r}')
    for name, digest in data['source_sha256'].items():
        if oracle_bind.sha256_file(common.BASE / name) != digest:
            raise oracle_bind.OracleRefused(f'file differs from the freeze: {name}')
    return data


def arm_command(arm, receipt, args, base=common.BASE):
    interpreter = base / ('.venv-pypy/bin/python' if arm == 'pypy' else '.venv/bin/python')
    backend = 'python' if arm in ('python', 'pypy') else 'rust'
    return [str(interpreter), '-B', str(base / 'out/T35/run_receipt_arm.py'), '--backend', backend, '--mode', 'cpu',
            '--out', str(receipt), '--oracle', str(args.oracle), '--archaeology', str(args.archaeology)]


def arm_env(arm, args):
    env = dict(os.environ, PYTHONHASHSEED='0', GOAL2RUST_BASELINE='1' if arm == 'baseline' else '0', GOAL2RUST_FAST='1')
    env.pop('PYTHONPATH', None)    # the guard puts the pinned oracle first; nothing else may supply original_match
    if arm == 'baseline':
        env['GOAL2RUST_T35_BASELINE_ENGINE'] = str(args.baseline_engine)
    return env


def runner_state():
    sys.path.insert(0, str(common.BASE / 'out/T30'))
    try:
        import cloud_gate
        return cloud_gate.runner_state()
    finally:
        sys.path.pop(0)


def campaign(out_dir, version, cores, found, *, command, environment, loadavg=os.getloadavg, runners=runner_state,
             sleep=time.sleep, spawn=subprocess.Popen, quiet_needed=3, poll=5):
    """One whole campaign (three rounds); returns its report. The caller writes it and decides on acceptance."""
    out_dir = Path(out_dir)
    observations, starts, exits, monitor, quality = [], [], [], [], []

    def journal(row):
        with (out_dir / f'timing-jobs-{version}.jsonl').open('a') as stream:
            stream.write(json.dumps(row) + '\n')

    for index in range(3):
        quiet = 0
        while quiet < quiet_needed:
            loads, host = loadavg(), runners()
            quiet = quiet + 1 if max(loads[:2]) < 4 and host['known'] and not host['busy'] else 0
            observations.append(dict(round=index + 1, time=time.time(), load=loads, quiet=quiet, runners=host))
            print('WAIT TIMING QUIET', version, index + 1, loads, quiet, '/', quiet_needed, flush=True)
            if quiet < quiet_needed:
                sleep(10)
        assignment = dict(baseline=cores[index % 2], candidate=cores[1 - index % 2], python=cores[2 + index % 2],
                          pypy=cores[3 - index % 2])
        order = ['baseline', 'candidate', 'python', 'pypy'] if index % 2 == 0 else ['candidate', 'baseline', 'pypy', 'python']
        stop, seen, jobs = threading.Event(), [], []

        def watch():
            while not stop.is_set():
                seen.append(runners())
                stop.wait(poll)

        watcher = threading.Thread(target=watch)
        watcher.start()
        try:
            for arm in order:
                receipt = out_dir / f'cpu-{arm}-r{index + 1}-{version}.json'
                log = (out_dir / f'cpu-{arm}-r{index + 1}-{version}.log').open('x')
                child = spawn(command(arm, receipt, assignment[arm]), cwd=common.BASE, env=environment(arm),
                              stdout=log, stderr=subprocess.STDOUT)
                row = dict(round=index + 1, arm=arm, pid=child.pid, core=assignment[arm], time=time.time())
                starts.append(row)
                journal(dict(event='start', **row))
                jobs.append((arm, child, log))
            while any(child.poll() is None for _, child, _ in jobs):
                monitor.append(dict(round=index + 1, time=time.time(), load=loadavg(),
                                    active=[a for a, c, _ in jobs if c.poll() is None]))
                sleep(poll)
        finally:
            try:
                for arm, child, log in jobs:
                    code = child.wait()
                    log.close()
                    row = dict(round=index + 1, arm=arm, pid=child.pid, code=code, time=time.time())
                    exits.append(row)
                    journal(dict(event='exit', **row))
            finally:
                stop.set()
                watcher.join()
        if len(jobs) != 4 or any(r['code'] != 0 for r in exits if r['round'] == index + 1):
            raise AssertionError((version, index, 'failed timing arm'))
        rows = {arm: json.loads((out_dir / f'cpu-{arm}-r{index + 1}-{version}.json').read_text()) for arm in order}
        for key in SAME:
            if not all(r.get(key) == rows['candidate'].get(key) for r in rows.values()):
                raise AssertionError((version, index, key))
        for r in rows.values():
            if r['oracle_commit'] != found['commit'] or r['oracle_source_sha256'] != found['source_sha256']:
                raise oracle_bind.OracleRefused(f'a round-{index + 1} receipt does not name the pinned oracle')
        quality.append(dict(
            round=index + 1,
            all_arm_ends_quiet=all(max(r['load_before'][:2]) < 4 and max(r['load_after'][:2]) < 4 for r in rows.values()),
            continuous_total_load_below8=all(max(r['load'][:2]) < 8 for r in monitor if r['round'] == index + 1),
            runner_observations=seen,
            all_runner_observations_idle=bool(seen) and all(r['known'] and not r['busy'] for r in seen)))
        print('ROUND', version, index + 1, {a: r['drive_cpu_s'] for a, r in rows.items()},
              {k: v for k, v in quality[-1].items() if k != 'runner_observations'}, flush=True)
    samples, ratios = [], []
    for rnd in range(1, 4):
        rows = {a: json.loads((out_dir / f'cpu-{a}-r{rnd}-{version}.json').read_text()) for a in ARMS}
        c = {a: r['drive_cpu_s'] for a, r in rows.items()}
        ratios.append(c['candidate'] / c['baseline'])
        samples.append(dict(round=rnd, cpu_s=c, candidate_to_baseline=ratios[-1], baseline_to_pypy=c['baseline'] / c['pypy'],
                            candidate_to_pypy=c['candidate'] / c['pypy'], cpython_to_candidate=c['python'] / c['candidate']))
    return dict(
        outputs_equal=True, measurement_complete=True,
        quiet_complete=all(r['all_arm_ends_quiet'] and r['continuous_total_load_below8'] and r['all_runner_observations_idle']
                           for r in quality),
        quiet_quality=quality, continuous_load=monitor, quiet_observations=observations, starts=starts, exits=exits,
        rounds=samples, ratios=ratios, median_ratio=statistics.median(ratios),
        median_baseline_to_pypy=statistics.median(r['baseline_to_pypy'] for r in samples),
        median_candidate_to_pypy=statistics.median(r['candidate_to_pypy'] for r in samples),
        median_cpython_to_candidate=statistics.median(r['cpython_to_candidate'] for r in samples),
        all_rounds_improve=all(x < 1 for x in ratios), incremental_port_no_magnitude_minimum=True)


def physical_cores():
    cores, seen = [], set()
    for cpu in sorted(os.sched_getaffinity(0)):
        p = Path(f'/sys/devices/system/cpu/cpu{cpu}/topology')
        key = ((p / 'physical_package_id').read_text().strip(), (p / 'core_id').read_text().strip())
        if key not in seen:
            seen.add(key)
            cores.append(cpu)
    return cores


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--freeze', type=Path, required=True)
    parser.add_argument('--baseline-engine', type=Path, required=True,
                        help='the saved baseline engine copy (a directory holding python/goal2rust)')
    parser.add_argument('--attempts', type=int, default=32)
    common.add_options(parser)
    args = parser.parse_args(argv)
    if os.environ.get('PYTHONHASHSEED') != '0':
        parser.error('PYTHONHASHSEED=0 is required')
    step = common.begin('timing', args)
    if step is None:
        return common.REFUSED
    found, out = step.found, args.out_dir
    try:
        freeze = check_freeze(args.freeze, found)
        cores = physical_cores()
        if len(cores) < 4:
            raise oracle_bind.OracleRefused(f'{len(cores)} physical cores allowed, four needed')
        campaigns = []
        for attempt in range(1, args.attempts + 1):
            version = f'v{attempt}'
            path = out / f'performance-{version}.json'
            if path.exists():
                report = json.loads(path.read_text())
                if not (report['measurement_complete'] and oracle_bind.receipt_matches(path, found)):
                    raise oracle_bind.OracleRefused(f'{path.name} is not a complete campaign at this oracle')
                print('PRESERVED COMPLETE CAMPAIGN', version, 'accepted', report['quiet_complete'])
            else:
                if list(out.glob(f'cpu-*-r*-{version}.json')) or (out / f'timing-jobs-{version}.jsonl').exists():
                    raise AssertionError('partial attempt: preserve and audit before selecting a fresh version')
                report = campaign(out, version, cores[:4], found,
                                  command=lambda arm, receipt, core: ['taskset', '-c', str(core)] + arm_command(arm, receipt, args),
                                  environment=lambda arm: arm_env(arm, args))
                report.update(attempt=attempt, selected_physical_cores=cores[:4], freeze_sha256=oracle_bind.sha256_file(args.freeze))
                check_freeze(args.freeze, found)
                oracle_bind.write_receipt(path, report, found)
            campaigns.append(dict(version=version, accepted=report['quiet_complete'], sha256=oracle_bind.sha256_file(path)))
            if report['quiet_complete']:
                oracle_bind.write_receipt(out / 'performance-selection-v1.json', dict(
                    pass_all=True, selected_version=version, campaigns=campaigns,
                    every_campaign_three_complete_four_arm_rounds=True, no_selective_replacement=True), found)
                print('SELECTED QUIET CAMPAIGN', version, report['median_ratio'])
                break
            print('REJECTED LOADED WHOLE CAMPAIGN', version, 'all samples retained; repeat all 3 rounds')
        else:
            raise AssertionError('campaign budget exhausted; all receipts preserved; owner review of host required')
        common.end(step, 'campaign', selected=version, freeze_files=len(freeze['source_sha256']))
    except oracle_bind.OracleRefused as error:
        return oracle_bind.refuse_exit(error)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
