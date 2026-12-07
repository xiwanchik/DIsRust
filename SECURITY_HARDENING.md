# DIsRust security baseline

Upstream base: `253a96d7ff70c590029349dac22277ea350fc596` (RustCord 0.4.46).

## Stage 1: reduce exposure

- Remove external registry transport and URL configuration; no badge lookup or heartbeat can reach the original registry.
- Remove executable update transport and execution; manual releases link points to this fork. Setup records automatic updates as off.
- MessageLogger disabled for fresh configurations. Existing explicit plugin settings are preserved.
- Developer hooks unavailable in release builds, even if the historical feature is selected; debug builds still retain development behavior.
- Locked dependencies for Windows installer builds. No upstream registry secret in CI.

## Validation status

Source inspection only at commit creation. Compilation, tests, cargo audit/deny, vendored dependency review, installer provenance and isolated runtime/network inspection remain required. Do not treat this branch as safe for a real Discord account. No binary has been produced or certified.

Upstream license and required notices remain unchanged. This fork is noncommercial.

## Stage 2: credential boundaries and qualification

- Parse and validate the final gateway URL before connection; reject non-TLS, userinfo, nonstandard ports, fragments and non-Discord hosts.
- Refuse all redirects on the authenticated REST client; anonymous CDN/theme transport is separate.
- Remove AlwaysTrust from the built-in plugin registry so an old configuration cannot activate the global link-warning bypass. Existing explicit per-domain trust remains.
- Windows qualification workflow builds and tests the pinned branch, packages a candidate (not a public release), and runs a separate RustSec audit. No credentials or upstream release publication.
- Windows CI and runtime results remain pending. A passing build is not a security certification.

## Stage 3: dependency remediation

Baseline CI on `6000b9e4bcd6a3e5d77c86bfa08296b8766b1fea`: Windows release workspace tests 470 passed, 8 ignored, zero failed; packaging/hash check succeeded. Linux 440 passed, 6 ignored, zero failed. macOS Intel built, ARM and test jobs cancelled. RustSec scanned 869 package records and reported 8 vulnerabilities and 13 warnings. [Windows run](https://github.com/xiwanchik/DIsRust/actions/runs/47854646882), [Linux run](https://github.com/xiwanchik/DIsRust/actions/runs/47854646919), [macOS run](https://github.com/xiwanchik/DIsRust/actions/runs/47854647030).

### Compatible updates (qualification pending)

| Package | Old | New | Reason |
|---|---|---|---|
| cookie | 0.18.2 | 0.18.3 | RUSTSEC-2026-0594 |
| serde_json | 1.0.154 | 1.0.157 | RUSTSEC-2026-0649, RUSTSEC-2026-0650 |
| url | 2.5.8 | 2.5.9 | RUSTSEC-2026-0592 |
| form_urlencoded | 1.2.2 | 1.2.3 | required by url 2.5.9 |
| pin-project-lite | 0.2.17 | 0.2.19 | replace yanked release |

Lockfile version and checksum changes verified against the official crates.io index records. No other dependency intentionally changed. Cargo --locked build/test and renewed RustSec scan are required to validate the resolution; no claim of passing yet.

### Remaining release blockers

- RUSTSEC-2026-0387: crypto-bigint 0.5.5 via elliptic-curve 0.13.8 (ECDSA/k256/p256/p384), with patched version >=0.7.6. Cannot replace across incompatible versions without migrating consumers.
- RUSTSEC-2026-0620: curve25519-dalek 4.1.3 via ed25519-dalek 2.2.0 and x25519-dalek 2.0.1, used by OpenMLS and HPKE. Patched >=5.1.0. Latest examined davey/OpenMLS releases do not by themselves resolve the whole chain. Do not disable DAVE encryption or suppress the advisory.
- RUSTSEC-2026-0194 and RUSTSEC-2026-0195: quick-xml 0.30.0 via zbus_xml 4.0.0, used by zbus-lockstep 0.4.4 and its macros. Patched >=0.41.0. The independent quick-xml 0.41.0 entry is already patched. Need target-specific dependency tree and migration of the old chain.

No advisory ignores or warning suppressions added. Until all blockers are assessed and resolved, do not release or use with a real account.

### XML remediation candidate (experimental)

Backport zbus_xml 4.0.0 from z-galaxy/zbus commit 25876f399b068749c337374505c35e92dc9e5872 to quick-xml 0.41.0. Preserve the AT-SPI public types and accessibility functionality; retain upstream tests and add regression tests. Remove the old quick-xml entry rather than suppress advisories. This branch is isolated from the ongoing qualification of the preceding candidate. Acceptance: cargo --locked dependency resolution, all XML tests and Linux application tests pass, no quick-xml 0.30 in dependency graph, and both XML advisories absent from the renewed audit. No qualification results yet.

XML candidate 08c6bc3: targeted build resolved and compiled with --locked; 3/4 tests passed. Roundtrip failed because an absent direction was serialized as an empty attribute. Follow-up omits absent optional attributes and retains the original regression. Full audit is now attempted even when targeted tests fail. New result pending; no waiver.
