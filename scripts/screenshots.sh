#!/usr/bin/env bash
# Regenerate the README's HTML screenshots (ledger #3528): `scripts/screenshots.sh`.
# `scripts/screenshots.sh --check` writes them to target/screenshots instead and fails, naming
# each one, if docs/screenshots/ is stale (axe/screenshots.mjs says how staleness is judged).
#
# It builds and starts the demo door (fixtures only) on a free loopback port, installs the
# pinned Playwright from axe/package-lock.json if it is not there, and shoots light and dark.
# Then, over the same door, it runs the workspace page's browser checks (axe/workspace.spec.mjs,
# ledger #3967: 320 CSS px, the tab list's keys, a "Panes" link into a hidden tab) and its
# rearrange checks (axe/rearrange.spec.mjs, ledger #3952: the "Pane" menu, drag and drop, tab
# order, with the drop target's screenshots in target/screenshots/rearrange): they need the
# demo's real `/workspace/{iri}` route and its edit Sink, and this is the job that serves them
# (with structure.spec.mjs, ledger #3953, panes.spec.mjs, ledger #3956: the pane keys, and
# preferences.spec.mjs, ledger #5203: a change by keyboard said once, focus kept, the stored
# value shown, which needs the demo's `/preference` route), and over a second door with
# ui-config switching on, axe/layout.spec.mjs (ledger #5204: the layout chooser by keyboard,
# said once, focus kept, the entry page following, axe on it). Either failing fails
# the script; the screenshots are written first either way.
set -euo pipefail
cd "$(dirname "$0")/.."

out=docs/screenshots
check=()
if [[ "${1:-}" == "--check" ]]; then
  out=target/screenshots
  check=(--check docs/screenshots)
fi

[[ -d axe/node_modules/playwright ]] || (cd axe && npm ci --no-audit --no-fund)
(cd axe && npx playwright install chromium >/dev/null)

cargo build -p ikigai-ui-demo
port=$((20000 + RANDOM % 20000))
target/debug/ikigai-ui-demo "127.0.0.1:$port" &
demo=$!
# A second door with ui-config switching on (ledger #5204), for axe/layout.spec.mjs.
layout_port=$((port + 1))
target/debug/ikigai-ui-demo "127.0.0.1:$layout_port" --config-switch shipped &
layout=$!
trap 'kill $demo $layout 2>/dev/null || true' EXIT
for p in "$port" "$layout_port"; do
  for _ in $(seq 1 100); do
    curl -fsS -o /dev/null "http://127.0.0.1:$p/" && break
    sleep 0.2
  done
done

status=0
node axe/screenshots.mjs "http://127.0.0.1:$port" "$out" ${check[@]+"${check[@]}"} || status=$?
(cd axe && DEMO_BASE="http://127.0.0.1:$port" node node_modules/@playwright/test/cli.js test -c workspace.config.mjs) || status=1
(cd axe && DEMO_BASE="http://127.0.0.1:$layout_port" node node_modules/@playwright/test/cli.js test -c layout.config.mjs) || status=1
exit $status
