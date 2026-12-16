"""Opt-in attestation for T30 lifecycle and ALL75 child processes."""

import os

if os.environ.get('GOAL2RUST_T30_ATTEST'):
    from tools.campaign_attestation import install

    install(
        freeze=os.environ['GOAL2RUST_T30_FREEZE'],
        folder=os.environ['GOAL2RUST_T30_ATTEST'],
        stage=os.environ['GOAL2RUST_T30_STAGE'],
        arm=os.environ['GOAL2RUST_T30_ARM'],
    )
