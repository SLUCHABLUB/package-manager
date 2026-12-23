#!/bin/sh

set -euo pipefail

RUSTUP_HOME="${RUSTUP_HOME:-"$HOME/.rustup"}"

if [ ! -e "$RUSTUP_HOME" ]; then
    # We can provide a method for downloading it off the internet,
    # but I personally do not have a need for it.
    echo "Could not find rustup, you must prepare the cargo fixture yourself" >&2
    exit 1
fi

rustup default | {
    read -r toolchain _

    echo "$RUSTUP_HOME/toolchains/$toolchain"
}
