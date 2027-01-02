# Multiseat

Multiseat lets a paired player choose between the console and a separate desktop. This workspace contains the Windows host and Tsuki client plugins. The pinned Streaming SDK provides the Linux host plugin and the shared session broker.

| Component | Role |
| --- | --- |
| [Linux host](sdk/host-runtime/crates/linux-seat/) | Starts private KWin desktops, manages per-pairing Steam profiles and delivers MangoHud settings through the private Proton hook. |
| [Windows host](crates/multiuser/) | Registers seat capabilities, starts a session worker, and routes controller input and feedback for each seat. |
| [Tsuki client](client/multiseat/src/lib.rs) | Provides the launch choices and selects a launch or resume route from the paired host's advertised capabilities. |
| [Launch SDK](client/launch-sdk/) | Defines the client module contract. The application and plugin must use the same copy of this crate. |
| [Windows support files](packaging/windows/) | Provides launcher scripts and the managed seat controller for a compatible Amaterasu distribution. |

## Build

Use a current stable Rust toolchain with Rust 2024 support. Clone with submodules to get the pinned [Streaming SDK](https://github.com/Nonary/Streaming-SDK).

```sh
git clone --recurse-submodules https://github.com/Nonary/Multiseat.git
cd Multiseat
cargo build --locked --release -p moonlight-multiseat
cargo test --locked --workspace
```

For an existing checkout, run `git submodule update --init --recursive` first. The cross-platform tests exercise launch policy and host logic. The Windows backend is compiled on Windows.

### Linux host

Use the [Linux provider from the pinned SDK](sdk/host-runtime/crates/linux-seat/README.md) with its matching host runtime and [Proton hook](sdk/host-runtime/proton/vibeshine_limiter.py). The root workspace tests alone do not exercise this separate Cargo workspace. On Linux, with Python 3 and the provider’s native build dependencies installed, run:

```sh
./scripts/check-linux-seat.sh
```

This checks the provider, per-seat limiter delivery, paired worker recovery, scoped Quit and the Linux worker contract. It does not start Steam or modify a running host. Hardware-dependent tests are opt-in. To build the worker for packaging:

```sh
cargo build --locked --release --manifest-path sdk/host-runtime/Cargo.toml \
    -p streaming-host-runtime --features multiuser --example linux_seat_worker
```

The worker alone does not update Amaterasu’s broker. Use the same SDK revision for both. The provider guide covers Steam connectivity, per-peer port groups and private application tests.

### Windows host

In an x64 Visual Studio developer prompt with a Windows SDK and Rust installed, run the following commands from the repository root.

```powershell
cargo build --locked --release -p vibeshine-multiuser
cargo build --locked --release -p vibeshine-multiuser --example seat_pacing
cargo test --locked --workspace
```

The optional pacing DLL is built under `target/release/examples`. See the [host guide](crates/multiuser/README.md) for controller modes, account setup, session requirements and hardware checks.

For the optional [private XInput libraries](crates/multiuser/session-xinput/README.md), use Python 3 with the x64 MinGW-w64 UCRT compiler on the path.

```sh
python crates/multiuser/session-xinput/build.py target/release/session-xinput
```

The optional managed display component has [separate build instructions and license terms](packaging/windows/ManagedDisplay/README.md).

## Integration

* **Windows hosts using this workspace** link `vibeshine-multiuser` and use the [registration](crates/multiuser/src/registration.rs) and [worker callbacks](crates/multiuser/src/linked.rs). The host supplies the protected account store and authorizes launches.
* **Tsuki** links `moonlight-multiseat` and registers `moonlight_multiseat::MODULE` with its launch registry. The module ID is `core.multiseat` and its contract is `multiseat/1`.

Building these libraries does not change an installed application. The Windows scripts require a compatible packaged host with the web console and display helpers alongside it. Check that the host supports simultaneous desktops before enabling independent sessions. A single-session RDP configuration can disconnect the console player.

See the [host notices](crates/multiuser/NOTICES.txt) and the [XInput license](crates/multiuser/session-xinput/LICENSE) for third-party credits.
