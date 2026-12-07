<div align="center">

<img src="docs/branding/disrust-banner.svg" alt="DIsRust — Native desktop client. Security hardening. Bounded resources. Isolated networking." width="100%">

**A native Rust desktop client for Discord, developed from RustCord.**

[Development](#development) · [What's different](#whats-different) · [Network research](#network-research) · [Try the demo](#try-the-demo) · [License](#license)

[![Development](https://img.shields.io/badge/status-in%20development-ef9b65?style=flat-square)](https://github.com/xiwanchik/DIsRust/pulls)
[![Rust](https://img.shields.io/badge/Rust-native-ef9b65?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-egui-38414e?style=flat-square)](https://github.com/emilk/egui)
[![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial-38414e?style=flat-square)](LICENSE)

</div>

## A different direction

DIsRust starts with the native client architecture of [RustCord](https://github.com/VRonGitHub/RustCord), then develops its own security, resource management and network recovery work. The goal is a responsive desktop application with predictable resource use, explicit trust boundaries and fewer unnecessary background services.

The desktop interface is native rather than Electron-based. System webviews are still used where web content is necessary, including login. Chat, media, voice and theme support originate in RustCord; they are not features rewritten from scratch by DIsRust.

> [!IMPORTANT]
> **Development preview, not a production release.** This integrated development candidate contains the security, installation, performance and media work through PR #15. The experimental network recovery implementation remains in a separate branch (PR #16). There is no qualified public DIsRust release. Passing CI alone does not establish safety for real accounts.

> [!WARNING]
> DIsRust is unofficial and is not affiliated with or endorsed by Discord. Third-party clients may violate Discord's terms and put an account at risk. Use the offline demo for initial testing. No claim is made that the client is malware-free, vulnerability-free or safe for every account.

## What's different

The work is organized around three engineering priorities. Security and resource-management work is integrated in this candidate; connectivity research is separate.

| Priority | DIsRust development work |
| --- | --- |
| **Trust & privacy** | Remove upstream automatic-update and badge-registry network paths; disable sensitive logging features by default; constrain credential-bearing redirects and gateway destinations; separate installation and data directories; protect local session data. |
| **Performance** | Eliminate a diagnostic allocation leak; bound image, audio and theme caches; cancel stale decode tasks; reduce idle typing updates; prevent unrelated media players from sharing playback state. |
| **Connectivity** | Research application-scoped network recovery with direct-first connections, TLS validation, bounded resources and no system-wide packet modification in the native experimental transport. |

Each change is developed in a reviewable branch and checked independently where possible. Performance measurements belong to their exact test environment and commit; upstream marketing benchmarks are not DIsRust measurements.

## Development

**Integration candidate:** security and performance through PR #15. **Separate ongoing research:** [network recovery development branch](https://github.com/xiwanchik/DIsRust/tree/feature/discord-network-recovery) · [PR #16](https://github.com/xiwanchik/DIsRust/pull/16).

| Workstream | Review |
| --- | --- |
| Core security and update hardening | [PR #1](https://github.com/xiwanchik/DIsRust/pull/1) |
| Installation isolation and local data protection | [PR #4](https://github.com/xiwanchik/DIsRust/pull/4) |
| Dependency and network security integration | [PR #6](https://github.com/xiwanchik/DIsRust/pull/6) |
| Media and resource management | [PR #7](https://github.com/xiwanchik/DIsRust/pull/7) · [PR #8](https://github.com/xiwanchik/DIsRust/pull/8) · [PR #9](https://github.com/xiwanchik/DIsRust/pull/9) · [PR #10](https://github.com/xiwanchik/DIsRust/pull/10) · [PR #11](https://github.com/xiwanchik/DIsRust/pull/11) · [PR #12](https://github.com/xiwanchik/DIsRust/pull/12) |
| Session, theme and audio budgets | [PR #13](https://github.com/xiwanchik/DIsRust/pull/13) · [PR #14](https://github.com/xiwanchik/DIsRust/pull/14) · [PR #15](https://github.com/xiwanchik/DIsRust/pull/15) |
| Application-scoped network recovery | [PR #16](https://github.com/xiwanchik/DIsRust/pull/16) |

<details>
<summary><b>Verification snapshot — 8 December 2026</b></summary>

- Windows/Linux synthetic TCP ownership checks: [PASS](https://github.com/xiwanchik/DIsRust/actions/runs/47921820970).
- Separate WebView2 proxy contexts on Windows: [PASS](https://github.com/xiwanchik/DIsRust/actions/runs/47925219517), no cross-routing in the controlled test.
- Driverless TLS transport laboratory: [PASS](https://github.com/xiwanchik/DIsRust/actions/runs/47931952669), seven unit tests per platform and six Linux TLS cases.
- Gateway and REST integration: [Linux PASS](https://github.com/xiwanchik/DIsRust/actions/runs/47932787374) for the development candidate. Latest Windows qualification was in progress and macOS was queued when this snapshot was written.

Passing a laboratory test does not establish live Discord compatibility or successful recovery on a restricted network.

</details>

Follow [Actions](https://github.com/xiwanchik/DIsRust/actions) for live results and [Pull requests](https://github.com/xiwanchik/DIsRust/pulls) for the changes themselves.

## Network research

The intended recovery architecture is deliberately different from a global network filter.

```text
DIsRust
   |
   +-- Native Gateway / REST --> direct connection (preferred)
   |                                |
   |                         eligible network failure
   |                                |
   |                         experimental owned transport
   |
   +-- Login WebView ----------> separate context (lab verified)

Other applications -----------> their normal network path
```

The experimental TCP transport is built in Rust using existing dependencies, without elevation, TLS interception or system proxy changes. Direct connection is preferred and recovery is opt-in. The application cannot launch the global WinDivert pilot from its UI.

Gateway and REST have experimental implementations in the development branch. Login integration, CDN coverage, voice UDP recovery and real restricted-network qualification remain incomplete. The WebView2 isolation result is from a synthetic routing test, not a production login. No guarantee is made that all forms of blocking can be bypassed.

Technical notes: [transport](https://github.com/xiwanchik/DIsRust/blob/feature/discord-network-recovery/security/network-transport/README.md) · [process isolation](https://github.com/xiwanchik/DIsRust/blob/feature/discord-network-recovery/security/network-isolation/README.md) · [optional recovery research](https://github.com/xiwanchik/DIsRust/blob/feature/discord-network-recovery/security/network-recovery/README.md).

## Try the demo

There is no production installer yet. For developers who want to inspect the current development code without signing into Discord, the demo uses simulated account data.

On Windows, install [Rustup](https://rustup.rs/), [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the Desktop development with C++ workload, and Git. The integration candidate pins its Rust toolchain.

```powershell
git clone --branch candidate/main-integration https://github.com/xiwanchik/DIsRust.git
cd DIsRust
cargo run --locked --release -p rustcord --bin disrust -- --demo
```

The Cargo package retains its historical name `rustcord` for workspace compatibility; the development executable is named `disrust`. Demo mode avoids account sign-in, but it is not an assurance of zero network access.

For other operating systems and build requirements, consult the [development workflows](https://github.com/xiwanchik/DIsRust/tree/feature/discord-network-recovery/.github/workflows). Windows is the main qualification target; Linux and macOS are also under development.

## Code map

| Path | Responsibility |
| --- | --- |
| [`apps/rustcord`](apps/rustcord) | Native desktop interface, account state, media and demo |
| [`crates/discord`](crates/discord) | Discord REST, Gateway, protocol models and request pacing |
| [`crates/voice`](crates/voice) | Voice, audio processing and media transport |
| [`crates/rencord`](crates/rencord) | Native plugin system and theme translation |
| [`apps/setup`](apps/setup) | Windows installation and removal |
| [`security/`](https://github.com/xiwanchik/DIsRust/tree/feature/discord-network-recovery/security) | Development-only security and networking research |

## Contributing

Report ordinary problems through [DIsRust Issues](https://github.com/xiwanchik/DIsRust/issues). Include the exact commit, platform and reproduction steps; never attach account tokens, session files or private message logs. For security reports, use [private vulnerability reporting](https://github.com/xiwanchik/DIsRust/security/advisories/new) if available.

## License

DIsRust is a derivative of [RustCord by VRonGitHub](https://github.com/VRonGitHub/RustCord), developed under the original [PolyForm Noncommercial License 1.0.0](LICENSE). Commercial use is not permitted under that license. Original attribution and notices remain intact.

Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)

The voice crate retains its MIT OR Apache-2.0 terms; other third-party code and assets retain their respective licenses. See [Third-party notices](THIRD_PARTY_NOTICES.md) and [Voice notices](crates/voice/NOTICE.md). Discord's trademarks and artwork belong to their respective owners.

<div align="center">

<sub>DIsRust · Native desktop development · Independently maintained RustCord fork</sub>

</div>
