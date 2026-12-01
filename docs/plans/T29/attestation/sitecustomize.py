"""Opt-in attestation for T29 lifecycle and ALL75 child processes."""

import os

if os.environ.get('GOAL2RUST_T29_ATTEST'):
    from tools.campaign_attestation import install

    install(
        freeze=os.environ['GOAL2RUST_T29_FREEZE'],
        folder=os.environ['GOAL2RUST_T29_ATTEST'],
        stage=os.environ['GOAL2RUST_T29_STAGE'],
        arm=os.environ['GOAL2RUST_T29_ARM'],
    )
