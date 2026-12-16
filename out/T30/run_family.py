"""Run the pinned ALL75 producer with the attested environment from the controller."""

import argparse
import os
import subprocess
import sys

import evidence as common

parser = argparse.ArgumentParser()
parser.add_argument("--out", required=True, type=common.Path)
parser.add_argument("--attest", required=True, type=common.Path)
args = parser.parse_args()
assert args.attest.resolve() == common.Path(os.environ["GOAL2RUST_T30_ATTEST"])
assert os.environ["GOAL2RUST_T30_STAGE"] == "family-ALL"
common.verify()
before = common.hashes()
assert not args.out.exists()
command = [
    sys.executable, "-B", "experiments/E036-match-port/family.py", "--family", "ALL",
    "--engine", "port", "--no-unicorn", "--from-records", "--tables", str(common.TABLES),
    "--workers", "1", "--cache", str(common.ORACLE / ".cache/dl"), "--out", str(args.out.resolve()),
]
code = subprocess.call(command, cwd=common.ORACLE)
common.write(
    args.attest.with_name(args.attest.name + "-invocation.json"),
    dict(command=command, exit_code=code, candidate=str(args.out), attestation=str(args.attest)),
    before,
)
assert code == 0
