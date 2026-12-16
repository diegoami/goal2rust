"""Runner admission for the T30 controllers; wraps the sealed host_gate.py, which stays unchanged.

Default (Ryder): exactly host_gate's shared IT13 runner admission.
GOAL2RUST_ADMISSION=cloud (cloud session): the host has no self-hosted runner and the proxy refuses
the runner-list request, so the runner part is vacuously idle and a start is admitted on local load
alone (1- and 5-minute load average below 4). Every runner_state records its mode, so the receipts
show which admission applied. Read-only; never stops or reconfigures anything.
"""
import os
import time

import host_gate


def cloud():
    return os.environ.get("GOAL2RUST_ADMISSION") == "cloud"


def runner_state():
    if cloud():
        return dict(time=time.time(), known=True, busy=False, runners=[],
                    mode="cloud-no-self-hosted-runner")
    return host_gate.runner_state()


def idle():
    if cloud():
        return max(os.getloadavg()[:2]) < 4
    return host_gate.idle()


def wait_idle():
    while not idle():
        print("WAIT FOR IDLE RUNNERS", flush=True)
        time.sleep(10)
