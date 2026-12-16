"""Run the public engine tests under one interpreter, one test module per process.

Used for PyPy in the cloud, where one process over the whole suite grows to the container's 14 GB
memory cap (the kernel kills it) while every module passes alone. Nothing is skipped or loosened:
each module's complete unittest output is copied into the log, and the final summary the gates read
is written only when every module's process passed, no module ran zero tests, and the module totals
sum to exactly the expected count. Any other outcome writes FAILED and exits non-zero.
"""
import argparse
from pathlib import Path
import re
import subprocess
import sys
import time

TAIL = re.compile(r"^Ran (\d+) tests? in [\d.]+s\n\n(OK(?: \(skipped=(\d+)\))?|FAILED[^\n]*)\s*$", re.M)


def summarise(code, output):
    """(tests, skipped, ok) from one module's unittest output; ok requires exit 0 and an OK tail."""
    found = TAIL.findall(output)
    if len(found) != 1:
        return 0, 0, False
    count, verdict, skipped = found[0]
    return int(count), int(skipped or 0), code == 0 and verdict.startswith("OK") and int(count) > 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--python", required=True)
    parser.add_argument("--expect", required=True, type=int)
    parser.add_argument("--tests", default="engine/tests")
    args = parser.parse_args()
    base = Path(__file__).resolve().parents[2]
    modules = sorted((base / args.tests).glob("test_*.py"))
    assert modules, "no test modules found"
    started = time.time()
    total = skipped = 0
    failed = []
    print(f"PER-MODULE RUN: {len(modules)} modules, one {Path(args.python).parent.parent.name} "
          f"process each, expecting {args.expect} tests", flush=True)
    for module in modules:
        child = subprocess.run(
            [args.python, "-B", "-m", "unittest", "discover", "-s", args.tests, "-p", module.name, "-v"],
            cwd=base, capture_output=True, text=True)
        output = child.stdout + child.stderr
        sys.stdout.write(f"##### {module.name}\n{output}\n")
        count, skips, ok = summarise(child.returncode, output)
        print(f"##### {module.name}: {count} tests, exit {child.returncode}, {'ok' if ok else 'NOT OK'}",
              flush=True)
        total += count
        skipped += skips
        if not ok:
            failed.append(module.name)
    elapsed = time.time() - started
    if failed or total != args.expect:
        print(f"FAILED per-module run: failed={failed} total={total} expected={args.expect}", flush=True)
        sys.exit(1)
    print("----------------------------------------------------------------------")
    print(f"Ran {total} tests in {elapsed:.3f}s\n")
    print("OK" + (f" (skipped={skipped})" if skipped else ""), flush=True)


if __name__ == "__main__":
    main()
