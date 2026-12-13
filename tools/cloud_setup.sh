#!/usr/bin/env bash
# [designed: owner, 2026-12-06] Prepare a fresh checkout, a cloud session included, to continue the
# T29/T30-style native-path campaigns (docs/cloud.md). Safe to run again; each step skips what is
# already in place. Modelled on goal2's tools/cloud_setup.sh.
#
#   GOAL2_RCLONE_TOKEN='{"access_token":...}' tools/cloud_setup.sh
#
# GOAL2_RCLONE_TOKEN is the `token = {...}` value of the goal2drive remote in a configured machine's
# ~/.config/rclone/rclone.conf (the same secret goal2 uses), kept as a secret, never committed.
# Without it the private handoff bundle is not pulled and the steps that need it are skipped.
# Afterwards: source .cache/cloud.env
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
say() { printf '== %s\n' "$*"; }
RCLONE_VERSION=v1.75.2
# The owner's private Drive folder (GOAL.DAT, GOAL.EXE, savestates, and goal2rust/ for the bundle).
# goal2's artifacts.json still names the older folder 12fgdr..., which lists as empty (2026-12-06).
DRIVE_FOLDER=${GOAL2RUST_DRIVE_FOLDER:-1Hinad39nvcEG7ehxO38Rv8-BSUSzrTLd}
ARCHAEOLOGY_REPO=https://github.com/diegoami/goal2-archaeology
mkdir -p .cache "$HOME/.local/bin"
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
root=$([ "$(id -u)" = 0 ] && echo yes || echo no)

say "system tools"
if command -v apt-get >/dev/null && [ "$root" = yes ]; then
  apt-get update -qq >/dev/null 2>&1
  apt-get install -y -qq --no-install-recommends build-essential pkg-config curl unzip git ca-certificates \
    >/dev/null 2>&1 || echo "apt-get install failed for some tools"
else
  echo "skipped (not root or no apt-get): need a C compiler, curl, unzip, git"
fi

say "uv, CPython 3.12 and PyPy 3.11"
command -v uv >/dev/null || python3 -m pip install -q uv 2>/dev/null \
  || python3 -m pip install -q --break-system-packages uv || echo "could not install uv"
if command -v uv >/dev/null; then
  uv python install -q 3.12 || echo "could not install CPython 3.12"
  uv python install -q pypy@3.11 || echo "could not install PyPy 3.11"
fi

say "Rust toolchain"
if ! command -v cargo >/dev/null; then
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null 2>&1 \
    || echo "could not install Rust: the engine will not build"
fi
cargo --version 2>/dev/null || true

say "venvs: .venv (CPython 3.12 + maturin) and .venv-pypy (PyPy 3.11)"
if command -v uv >/dev/null; then
  [ -x .venv/bin/python ] || uv venv -q --seed --python 3.12 .venv
  .venv/bin/pip install -q -r requirements-build.txt || echo "could not install maturin"
  [ -x .venv-pypy/bin/python ] || uv venv -q --seed --python pypy@3.11 .venv-pypy
  .venv/bin/python --version; .venv-pypy/bin/python --version
fi

say "cloud admission shim (tracked in tools/cloud_admission; bound by the freeze)"
for venv in .venv .venv-pypy; do
  for site in "$venv"/lib/*/site-packages; do
    [ -d "$site" ] || continue
    cp tools/cloud_admission/goal2rust_cloud_admission.py tools/cloud_admission/goal2rust_cloud_admission.pth "$site"/ \
      && echo "installed the admission shim into $site"
  done
done

say "rclone"
if ! command -v rclone >/dev/null && [ "$root" = yes ] && command -v apt-get >/dev/null; then
  apt-get install -y -qq rclone >/dev/null 2>&1 || true
fi
if ! command -v rclone >/dev/null; then
  tmp=$(mktemp -d); zip="rclone-$RCLONE_VERSION-linux-amd64.zip"
  curl -sSfL "https://downloads.rclone.org/$RCLONE_VERSION/$zip" -o "$tmp/$zip" \
    && curl -sSfL "https://downloads.rclone.org/$RCLONE_VERSION/SHA256SUMS" -o "$tmp/SHA256SUMS" \
    && (cd "$tmp" && grep " $zip\$" SHA256SUMS | sha256sum -c --quiet -) \
    && unzip -q "$tmp/$zip" -d "$tmp" \
    && cp "$tmp/rclone-$RCLONE_VERSION-linux-amd64/rclone" "$HOME/.local/bin/" \
    || echo "could not install rclone"
  rm -rf "$tmp"
fi
rclone version 2>/dev/null | head -1

say "Drive remote goal2drive (root: the owner's private folder)"
token_ok() {  # the whole JSON value of rclone.conf's `token = {...}`, refresh_token included
  printf '%s' "$1" | python3 -c "import json,sys; t=json.load(sys.stdin); sys.exit(0 if t.get('refresh_token') else 1)" 2>/dev/null
}
if [ -z "${GOAL2_RCLONE_TOKEN:-}" ]; then
  rclone listremotes 2>/dev/null | grep -qx 'goal2drive:' || echo "GOAL2_RCLONE_TOKEN is not set: no remote, no bundle (docs/cloud.md)"
elif ! token_ok "$GOAL2_RCLONE_TOKEN"; then
  echo "GOAL2_RCLONE_TOKEN is not the whole token (the JSON after 'token = ', refresh_token included). No remote created."
  rclone config delete goal2drive >/dev/null 2>&1 || true
else
  # Recreated every time, so a corrected secret replaces a bad one.
  rclone config create goal2drive drive scope=drive root_folder_id="$DRIVE_FOLDER" token="$GOAL2_RCLONE_TOKEN" \
    ${RCLONE_DRIVE_CLIENT_ID:+client_id="$RCLONE_DRIVE_CLIENT_ID"} \
    ${RCLONE_DRIVE_CLIENT_SECRET:+client_secret="$RCLONE_DRIVE_CLIENT_SECRET"} --non-interactive >/dev/null \
    || echo "could not create the goal2drive remote"
fi
have_drive=no
rclone listremotes 2>/dev/null | grep -qx 'goal2drive:' && have_drive=yes
[ "$have_drive" = yes ] && { rclone lsf goal2drive: --max-depth 1 >/dev/null 2>&1 \
  || { echo "goal2drive: cannot list the folder; the token may be expired (rclone config reconnect on a configured machine)"; have_drive=no; }; }

say "goal2-archaeology at the pinned oracle commit (public; the proofs' semantics and harness)"
pin=$(python3 - <<'PY' 2>/dev/null
import json
print(json.load(open("docs/cloud-bundle.json"))["oracle"])
PY
)
if [ -z "$pin" ]; then
  echo "docs/cloud-bundle.json has no oracle pin; archaeology not cloned"
elif [ -e .cache/goal2-archaeology/.git ]; then
  echo "already present: $(git -C .cache/goal2-archaeology rev-parse --short HEAD)"
else
  # A full clone: the pinned commit must be reachable. A symlinked sibling is replaced by a clone.
  rm -f .cache/goal2-archaeology
  git clone -q "$ARCHAEOLOGY_REPO" .cache/goal2-archaeology \
    && git -C .cache/goal2-archaeology checkout -q "$pin" \
    && echo "archaeology at $(git -C .cache/goal2-archaeology rev-parse --short HEAD)" \
    || echo "could not clone archaeology at $pin"
fi

say "handoff bundle from Drive (the non-git inputs and receipts of T29/T30; docs/cloud.md)"
name=$(python3 -c "import json;print(json.load(open('docs/cloud-bundle.json'))['name'])" 2>/dev/null)
want=$(python3 -c "import json;print(json.load(open('docs/cloud-bundle.json'))['sha256'])" 2>/dev/null)
marker=".cache/handoff-extracted-$want"
if [ -z "$name" ] || [ -z "$want" ]; then
  echo "docs/cloud-bundle.json is incomplete; no bundle"
elif [ -e "$marker" ]; then
  echo "already extracted: $name"
elif [ "$have_drive" != yes ]; then
  echo "no Drive access: bundle $name not pulled"
else
  rclone copyto "goal2drive:goal2rust/$name" ".cache/$name" --progress=false \
    || echo "pulling $name failed"
  if [ -f ".cache/$name" ] && [ "$(sha256sum ".cache/$name" | cut -d' ' -f1)" = "$want" ]; then
    # Existing files are kept (tar -k): the checked-out branch's tracked files win.
    # --skip-old-files keeps existing files and still reports real failures (-k fails on every existing file).
    if tar --skip-old-files -xzf ".cache/$name" -C .; then
      : > "$marker"; echo "extracted $name"
    else
      echo "extraction of $name FAILED: no marker written, the next run retries" >&2
    fi
  else
    echo "bundle missing or its SHA-256 is not $want: not extracted"
  fi
fi

say "sealed capture inputs (T30)"
python3 - <<'PY' 2>&1 || true
import hashlib, json, os, sys
path = "out/T30/capture-inputs-v1.json"
if not os.path.exists(path):
    print("not on this branch (out/T30/capture-inputs-v1.json): git merge --ff-only origin/t30-offside-candidate"); sys.exit()
s = json.load(open(path))["source_sha256"]
bad = [p for p, h in s.items() if not os.path.exists(p) or hashlib.sha256(open(p, "rb").read()).hexdigest() != h]
print(f"{len(s) - len(bad)}/{len(s)} verified" + (f"; missing or different: {bad[:5]}" if bad else ""))
PY

cat > .cache/cloud.env <<EOF
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PWD/.venv/bin:\$PATH"
export PYTHONHASHSEED=0
EOF
say "done; source .cache/cloud.env"
