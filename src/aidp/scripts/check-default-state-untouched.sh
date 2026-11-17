#!/usr/bin/env bash
# Runs the whole workspace suite with HOME on a fresh directory and fails when it created the default state database.
set -euo pipefail
home="$(mktemp -d)"
trap 'rm -rf "$home"' EXIT
unset RUST_BACKTRACE AIDP_GATEWAY_DIR AIDP_ALLOW_DEFAULT_STATE
HOME="$home" USERPROFILE="$home" cargo test --workspace --no-fail-fast "$@" || true
if [ -e "$home/.aidp/gateway/state.db" ]; then
  echo "the suite created the default state database" >&2
  exit 1
fi
echo "default state location untouched"
