"""Run an accepted prior proof with this campaign's evidence module imported first."""
import runpy
import sys
from pathlib import Path

import prior_admission

prior_admission.install()    # before the prior script imports its own host_gate (cloud sessions only)
import evidence

prior = Path(sys.argv.pop(1))
assert prior.is_dir() and prior.name.startswith("T")
script = Path(sys.argv.pop(1))
assert script == Path(script.name) and script.suffix == ".py"
sys.path.insert(0, str(prior))
runpy.run_path(str(prior / script), run_name="__main__")
