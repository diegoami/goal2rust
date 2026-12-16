#!/bin/bash
# [designed: owner, 2026-12-06] SessionStart, Claude Code on the web only: run tools/cloud_setup.sh
# (docs/cloud.md). It never fails the session.
set -uo pipefail
[ "${CLAUDE_CODE_REMOTE:-}" = "true" ] || exit 0
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
mkdir -p .cache
log=.cache/cloud-setup.log
if tools/cloud_setup.sh >"$log" 2>&1; then echo "Setup: done (log: $log)."; else echo "Setup: failed; see $log."; fi
[ -n "${CLAUDE_ENV_FILE:-}" ] && [ -f .cache/cloud.env ] && grep '^export' .cache/cloud.env >>"$CLAUDE_ENV_FILE"
echo "Branch: $(git branch --show-current 2>/dev/null). Drive remote: $(rclone listremotes 2>/dev/null | grep -qx goal2drive: && echo configured || echo 'missing (GOAL2_RCLONE_TOKEN)'). Setup summary: tail -25 $log"
exit 0
