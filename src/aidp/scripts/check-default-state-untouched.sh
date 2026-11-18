#!/usr/bin/env bash
# Runs the whole workspace suite with HOME on a fresh directory and with AIDP_GATEWAY_DIR and AIDP_VAULT
# exported as sentinel paths that do not exist (the situation of a developer with them set permanently).
# Fails when the suite created either sentinel or the default state database.
# The Windows equivalent: cargo test -p aidp-testkit --test sentinel_state -- --ignored
set -euo pipefail
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
home="$scratch/home"
sentinel_state="$scratch/sentinel-state"
sentinel_vault="$scratch/sentinel-vault"
mkdir -p "$home"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
unset RUST_BACKTRACE AIDP_ALLOW_DEFAULT_STATE AIDP_GATEWAY_DIR_ACK
HOME="$home" USERPROFILE="$home" AIDP_GATEWAY_DIR="$sentinel_state" AIDP_VAULT="$sentinel_vault" \
  cargo test --workspace --no-fail-fast "$@" || true
status=0
if [ -e "$sentinel_state" ]; then
  echo "the suite created the inherited AIDP_GATEWAY_DIR: $(ls -A "$sentinel_state" | tr '\n' ' ')" >&2
  status=1
fi
if [ -e "$sentinel_vault" ]; then
  echo "the suite created the inherited AIDP_VAULT" >&2
  status=1
fi
if [ -e "$home/.aidp/gateway/state.db" ]; then
  echo "the suite created the default state database" >&2
  status=1
fi
if [ "$status" -eq 0 ]; then
  echo "default and inherited state locations untouched"
fi
exit "$status"
