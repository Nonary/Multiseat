# Multiseat

Multiseat lets a paired player choose between the console and a separate Windows desktop. This repository contains the Amaterasu host plugin and the Tsuki client plugin. Both are Rust libraries that a compatible host and client link into their builds.

| Component | Role |
| --- | --- |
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

* **Amaterasu** links `vibeshine-multiuser` and uses the [registration](crates/multiuser/src/registration.rs) and [worker callbacks](crates/multiuser/src/linked.rs). The host supplies the protected account store and authorizes launches.
* **Tsuki** links `moonlight-multiseat` and registers `moonlight_multiseat::MODULE` with its launch registry. The module ID is `core.multiseat` and its contract is `multiseat/1`.

Building these libraries does not change an installed application. The Windows scripts require a compatible packaged host with the web console and display helpers alongside it. Check that the host supports simultaneous desktops before enabling independent sessions. A single-session RDP configuration can disconnect the console player.

See the [host notices](crates/multiuser/NOTICES.txt) and the [XInput license](crates/multiuser/session-xinput/LICENSE) for third-party credits.
