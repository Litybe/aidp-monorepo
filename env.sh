AIDP_DEVTOOLS="${AIDP_DEVTOOLS:-D:\DevTools}"
AIDP_DEVTOOLS_POSIX="$(printf '%s' "$AIDP_DEVTOOLS" | sed -E 's#\\#/#g; s#^([A-Za-z]):#/\L\1#')"
export RUSTUP_HOME="${RUSTUP_HOME:-$AIDP_DEVTOOLS\\rust\\rustup}" CARGO_HOME="${CARGO_HOME:-$AIDP_DEVTOOLS\\rust\\cargo}" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-D:\\AIDP\\target}" AIDP_GATEWAY_DIR="${AIDP_GATEWAY_DIR:-D:\\AIDP\\gateway}"
export PATH="$AIDP_DEVTOOLS_POSIX/rust/cargo/bin:$AIDP_DEVTOOLS_POSIX/winlibs/mingw64/bin:$PATH"
