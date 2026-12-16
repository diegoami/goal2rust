"""Cloud admission for the retained prior-epoch scripts (rereview finding 2).

The prior scripts (T20-T29) import their own host_gate.py, whose wait_idle() polls the shared IT13
runner list; the cloud proxy refuses that request, so under a cloud session the wait never returns.
run_prior.py and prior29.py, the two launchers of retained prior scripts, call install() before the
prior script runs: under GOAL2RUST_ADMISSION=cloud it registers a host_gate module with the same cloud
admission as cloud_gate.py (no self-hosted runner; a start is admitted when the 1- and 5-minute load
average is below 4). It changes only when a stage may start.

Nothing is installed at interpreter start and no other process is affected: the sealed capture, the
T30 scripts (which use cloud_gate) and any process that does not call install() import the sealed
host_gate.py unchanged, including capture.py's IT13 runner check.
"""
import os
import sys
import time
import types


def install():
    """Register the cloud host_gate for a prior script; True if registered, False outside a cloud session."""
    if os.environ.get("GOAL2RUST_ADMISSION") != "cloud":
        return False
    assert "host_gate" not in sys.modules, "host_gate was imported before the cloud admission"
    gate = types.ModuleType("host_gate")

    def runner_state():
        return dict(time=time.time(), known=True, busy=False, runners=[],
                    mode="cloud-no-self-hosted-runner")

    def idle():
        return max(os.getloadavg()[:2]) < 4

    def wait_idle():
        while not idle():
            print("WAIT FOR IDLE RUNNERS", flush=True)
            time.sleep(10)

    gate.runner_state, gate.idle, gate.wait_idle = runner_state, idle, wait_idle
    gate.CLOUD_PRIOR_ADMISSION = True
    sys.modules["host_gate"] = gate
    return True
