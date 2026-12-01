#!/usr/bin/env bash
# Runs the Swift package's tests on macOS, then on an iOS simulator.
# Run build-apple.sh first.
set -euo pipefail
cd "$(dirname "$0")/../../../bindings/apple"
swift test
device=$(xcrun simctl list devices available -j |
  jq -r '[.devices[][] | select(.name | startswith("iPhone"))][0].udid')
log=$(mktemp)
xcodebuild test -scheme Animateqr -destination "platform=iOS Simulator,id=$device" >"$log" 2>&1 ||
  { tail -40 "$log"; exit 1; }
# fail if the simulator ran no tests at all, not just if one failed
grep -E "^Test Case .*(passed|failed)|Executed [0-9]+ test" "$log" | sort -u
grep -qE "Executed [1-9][0-9]* tests?, with 0 failures" "$log"
