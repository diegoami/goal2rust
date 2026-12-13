"""Cloud-session admission shim (tracked source; inert unless GOAL2RUST_ADMISSION=cloud).

Installed byte-for-byte, with its .pth, into the site-packages of every campaign interpreter by
tools/cloud_setup.sh; evidence.campaign_sources() refuses to run unless each installed copy equals this
file and binds the installed bytes into the freeze.

The sealed/prior host_gate.py polls the shared IT13 runner list, which the cloud proxy refuses, so
its wait_idle() never returns. Under GOAL2RUST_ADMISSION=cloud this installs a host_gate module with
the same cloud admission as out/T30/cloud_gate.py: no self-hosted runner, and a start is admitted
when the 1- and 5-minute load average is below 4. It changes only when a stage may start.
"""
import os
import sys
import time
import types

if os.environ.get("GOAL2RUST_ADMISSION") == "cloud" and "host_gate" not in sys.modules:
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
    gate.CLOUD_SHIM = True
    sys.modules["host_gate"] = gate
