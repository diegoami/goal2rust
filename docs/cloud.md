# Working in a cloud session

[designed: owner, 2026-12-06] A Claude Code on the web session has none of the git-ignored state
(`.cache/`, venvs) of a local checkout, and no Rust, PyPy, maturin or rclone. `tools/cloud_setup.sh`,
run by the session-start hook (`.claude/hooks/session-start.sh`, cloud sessions only), rebuilds
what it can and pulls the rest from the owner's private Drive. Elsewhere run it by hand and
`source .cache/cloud.env`. Its log is `.cache/cloud-setup.log`.

## Secrets of the cloud environment

- `GH_TOKEN`: a fine-grained token for `diegoami/goal2rust` (contents, issues, pull requests).
- `GOAL2_RCLONE_TOKEN`: the whole JSON after `token = ` of the `goal2drive` remote in a configured
  machine's `~/.config/rclone/rclone.conf`, refresh token included; the same secret as goal2's.
  Without it nothing private is pulled.

The setup creates the remote `goal2drive:` rooted at the folder
`1Hinad39nvcEG7ehxO38Rv8-BSUSzrTLd` (override with `GOAL2RUST_DRIVE_FOLDER`). goal2's
`artifacts.json` still names the older folder `12fgdr…`, which lists as empty (2026-12-06).

## What the setup does

1. Installs `uv`, CPython 3.12, PyPy 3.11, Rust (rustup) and rclone; creates `.venv` (with the pinned
   maturin) and `.venv-pypy`.
2. Clones goal2-archaeology (public) into `.cache/goal2-archaeology` at the oracle commit pinned in
   `docs/cloud-bundle.json`.
3. Pulls the **handoff bundle** named in `docs/cloud-bundle.json` from `goal2drive:goal2rust/`,
   checks its SHA-256, and unpacks it over the checkout without overwriting tracked files: the
   `.cache` inputs and baselines of T07 and T28..T30, the untracked campaign receipts under
   `out/`, and the two savestate images ALL75 reads (`.cache/goal2-archaeology/.cache/dl`).
4. Re-checks the sealed T30 capture inputs against `out/T30/capture-inputs-v1.json`.

The bundle holds original-game bytes (savestates, T07 state), so it lives on Drive only and is
never committed or released: this repository is public (CLAUDE.md rule 9). It holds no `GOAL.DAT`
or `GOAL.EXE`; `tools/make_handoff_bundle.sh` refuses to write one that does.

## Continuing a task in the cloud

The session starts on its own `claude/…` branch from `main`. To continue T30, bring in its branch
before the setup's last check passes: `git fetch origin t30-offside-candidate && git merge --ff-only
origin/t30-offside-candidate` (the session's branch has no commits of its own yet), and rerun
`tools/cloud_setup.sh`. Never `git stash`, never force-push (CLAUDE.md rule 2).

## Handing over from a local checkout

`tools/make_handoff_bundle.sh OUT.tar.gz` packs the state; `rclone copyto OUT.tar.gz
goal2drive:goal2rust/<name>`; put the new name, SHA-256 and size in `docs/cloud-bundle.json` and
commit it. Only the Drive copy and the manifest change; older bundles stay on Drive.

## Known limits

- The cloud network must reach `downloads.rclone.org`, `sh.rustup.rs`, `static.rust-lang.org`,
  PyPI, `github.com` and Google's Drive API; if one is blocked the setup says which step failed.
- `gh`'s GraphQL commands fail behind the cloud proxy; use `gh api` (REST) or the session's GitHub tools.
- The quiet-host timing rounds of M3 depend on the cloud machine's load, which the owner does not
  control; the existing admission guard decides whether a round may run.
