#!/usr/bin/env bash
# [designed: owner, 2026-12-06] Pack the non-git state a cloud session needs to continue T29/T30-style
# campaigns, from a local checkout (docs/cloud.md). It writes a tarball and prints its SHA-256; it
# uploads nothing. Run from the checkout that holds the state:
#
#   tools/make_handoff_bundle.sh OUT.tar.gz
#   rclone copyto OUT.tar.gz goal2drive:goal2rust/$(basename OUT.tar.gz)
#   then set name, sha256 and size in docs/cloud-bundle.json and commit it.
#
# Contents: the .cache inputs and baselines of T07, T28..T30 (sources, artifacts, wheels, raws), every
# untracked file outside git's ignores (the campaign receipts), and the archaeology image cache
# (.cache/goal2-archaeology/.cache/dl, savestates: original-game bytes, so Drive only, never git).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
out=${1:?usage: tools/make_handoff_bundle.sh OUT.tar.gz}
out=$(realpath -m "$out")
stage=$(mktemp -d); trap 'rm -rf "$stage"' EXIT
list="$stage/members.txt"
{
  for p in .cache/T07-state-v2-v1.json .cache/T07-tables .cache/T28-merged-binding-audit-v1.json \
           .cache/T29-artifacts .cache/T29-baseline .cache/T29-raw .cache/T29-*-sources \
           .cache/T29-*-pypy-wheels-* .cache/T30-artifacts .cache/T30-baseline .cache/T30-raw \
           .cache/T30-*-sources .cache/T30-*-pypy-wheels-*; do
    [ -e "$p" ] && echo "$p"
  done
  git ls-files -o --exclude-standard
} | sort -u > "$list"
dl=.cache/goal2-archaeology/.cache/dl
if [ -d "$dl" ]; then
  mkdir -p "$stage/root/.cache/goal2-archaeology/.cache"
  cp -rL "$dl" "$stage/root/.cache/goal2-archaeology/.cache/dl"
fi
tar -czf "$out" -T "$list" ${dl:+-C "$stage/root" .cache}
if tar -tzf "$out" | grep -qiE '\.(dat|exe|g2core|g2save|ucstate)$'; then
  rm -f "$out"; echo "refusing: the bundle holds GOAL.DAT/.EXE or core files; review before sending" >&2; exit 1
fi
echo "$(sha256sum "$out" | cut -d' ' -f1)  $(stat -c %s "$out") bytes  $(tar -tzf "$out" | wc -l) entries  $out"
