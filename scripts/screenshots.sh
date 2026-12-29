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
# said once, focus kept, the entry page following, axe on it), and over three more, each opened
# in one navigation form, axe/navigation.spec.mjs (ledger #5313: sideways scroll at three widths
# and two text sizes, keyboard order, axe, scripts off, target size, and the forms' screenshots in
# target/screenshots/navigation). Either failing fails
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
# Three more, each opened in one navigation form (ledger #5313), for axe/navigation.spec.mjs.
board_port=$((port + 2)); rail_port=$((port + 3)); place_port=$((port + 4))
target/debug/ikigai-ui-demo "127.0.0.1:$board_port" --config-switch shipped --config board &
board=$!
target/debug/ikigai-ui-demo "127.0.0.1:$rail_port" --config-switch shipped --config rail &
rail=$!
target/debug/ikigai-ui-demo "127.0.0.1:$place_port" --config-switch shipped --config place &
place=$!
# Two with the "choose a demo person" step (ledger #5205), loopback only as it must be: one with
# the hand-written header, one opened in the rail, for the step's checks in navigation.spec.mjs.
person_port=$((port + 5)); person_plain_port=$((port + 6))
target/debug/ikigai-ui-demo "127.0.0.1:$person_port" --person-step --config-switch shipped --config rail &
person=$!
target/debug/ikigai-ui-demo "127.0.0.1:$person_plain_port" --person-step &
person_plain=$!
trap 'kill $demo $layout $board $rail $place $person $person_plain 2>/dev/null || true' EXIT
for p in "$port" "$layout_port" "$board_port" "$rail_port" "$place_port" "$person_port" "$person_plain_port"; do
  for _ in $(seq 1 100); do
    curl -fsS -o /dev/null "http://127.0.0.1:$p/" && break
    sleep 0.2
  done
done

status=0
shots="$PWD/target/screenshots/navigation"
node axe/screenshots.mjs "http://127.0.0.1:$port" "$out" ${check[@]+"${check[@]}"} || status=$?
(cd axe && DEMO_BASE="http://127.0.0.1:$port" node node_modules/@playwright/test/cli.js test -c workspace.config.mjs) || status=1
(cd axe && DEMO_BASE="http://127.0.0.1:$layout_port" node node_modules/@playwright/test/cli.js test -c layout.config.mjs) || status=1
(cd axe && NAV_BOARD="http://127.0.0.1:$board_port" NAV_RAIL="http://127.0.0.1:$rail_port" \
  NAV_PLACE="http://127.0.0.1:$place_port" NAV_PLAIN="http://127.0.0.1:$port" NAV_SHOTS="$shots" \
  NAV_PERSON="http://127.0.0.1:$person_port" NAV_PERSON_PLAIN="http://127.0.0.1:$person_plain_port" \
  node node_modules/@playwright/test/cli.js test -c navigation.config.mjs) || status=1
exit $status
