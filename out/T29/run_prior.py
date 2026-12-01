"""Run an accepted T28 proof with T29 evidence and the combined artifact."""

import runpy
import sys
from pathlib import Path

import evidence

script = Path(sys.argv.pop(1))
assert script == Path(script.name) and script.suffix == ".py"
prior = evidence.BASE / "out/T28"
sys.path.insert(0, str(prior))
runpy.run_path(str(prior / script), run_name="__main__")
