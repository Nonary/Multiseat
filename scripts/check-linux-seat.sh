#!/bin/sh
# Test the same provider, broker and Proton hook that a Linux host builds.
set -eu
cd "$(dirname "$0")/.."
manifest=sdk/host-runtime/Cargo.toml
if [ ! -f "$manifest" ]; then
    echo 'Missing Streaming SDK. Run git submodule update --init --recursive first.' >&2
    exit 1
fi
if [ "$(uname -s)" != Linux ]; then
    echo 'The private desktop worker requires Linux.' >&2
    exit 1
fi
cargo test --locked --manifest-path "$manifest" -p streaming-host-linux-seat --lib
cargo test --locked --manifest-path "$manifest" -p streaming-host-core --lib -- \
    private_steam_hook private_limiter desktop_lifecycle desktop_retained_worker desktop_worker_reserves
contract=$(cargo run --quiet --locked --manifest-path "$manifest" \
    -p streaming-host-runtime --features multiuser --example linux_seat_worker -- --contract)
if [ "$contract" != STREAMING_LINUX_SEAT_WORKER_V1 ]; then
    echo 'Unexpected Linux seat worker contract' >&2
    exit 1
fi
printf '%s\n' "$contract"
