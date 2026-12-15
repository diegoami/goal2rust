"""Run a retained T29 campaign script with T30 evidence bindings taking precedence.

Receipt paths the script writes as literal out/T29 strings land in out/T30;
reads of T29's own plan, inventory and captures stay on out/T29.
"""
import runpy
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here))
sys.path.insert(1, str(here.parent / 'T29'))
import prior_admission

prior_admission.install()    # before the prior script imports its own host_gate (cloud sessions only)
import evidence

original_write = evidence.write

def write(path, report, before):
    return original_write(str(path).replace('out/T29/', 'out/T30/'), report, before)

evidence.write = write
script = sys.argv.pop(1)
path = Path(script)
assert script == path.name and path.suffix == '.py'
runpy.run_path(str(here.parent / 'T29' / script), run_name='__main__')
