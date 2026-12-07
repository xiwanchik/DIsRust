# Unified candidate qualification — NOT a release

Production source: 80f611cf4e30137b01a2f82893b7720bd4b30f05 (includes stacked PRs #7–11, and all prior integrated security changes). This branch changes only CI, evidence collection and documentation. No production source, dependency or lock changes.

## Verified earlier evidence (not transferable to new binaries)

- PR #7 8a45054ba853597dff9d6f94b346c4d73de3e7c4: Linux build/test/package/install isolation PASS, run 47891615078; Windows locked release tests, packaging, refusal of upstream install and checksum PASS, run 47891614883. Windows logs contain 481 passing tests, 8 ignored (including all workspace and doc test results); 0 failed. RustSec: 0 counted vulnerabilities, 12 warnings.
- PR #8 5347415ccd6b6d5a019439d0c1defc728d631ba3: full Linux CI PASS, run 47892879430, all four cache tests pass.
- PRs #9 and #10: Linux build/package and GLib regression PASS, complete test results pending when recorded.
- PR #11: CI pending when recorded.
- Runtime 680c67365b1088011b485a2fa17087d4c753ce1b: install, original-client preservation, exact payload hashes PASS; Defender reported no matching detections for the scanned candidate; unsigned binaries. Demo exited 1, uninstall checks not reached. Run 47892720885. Evidence ZIP SHA256 f19862c8213be291a17ba21b72433ecd6dc3a00083573a253ed3af4d7d25f55e.
- Optimized comparison run 47896153294, and separate runtime diagnosis run 47896315253: pending. Do not equate earlier test artifacts with new qualification binaries.

## Acceptance

All platform CI must qualify this exact pushed commit. Windows runtime is now in the same job as release tests and packaging: verify installer hash, then install and inspect that actual artifact; capture bounded synthetic demo logs and independently check uninstall. Artifact remains UNQUALIFIED even if packaging succeeds. No automatic release. Linux verifies locked build, packaging, isolation, GLib and full selected tests; macOS both architectures, tests and smoke test. Locked dependency and backport provenance checks re-run. Performance comparison is separate, and real GPU, real isolated-account DAVE/voice interoperability, code signing and the residual advisory warning review remain open.

Do not merge to main solely because a build or audit is green. Record actual completed run IDs and exact binary hashes before considering release.

## User-observed Windows smoke test (2026-12-07)

User tested the supplied Windows candidate archive from run 47897538926 / artifact 16097340537 (source 1650be65; no on-device hash supplied). Screenshot confirms rendered synthetic Rust Lounge demo, then the duplicate video URL bug in #links. Task Manager screenshot: DIsRust (6), memory 73.5 MB (displayed), CPU 0.1%, disk 0 MB/s, network 0.1 Mbit/s, GPU 0.2%. Single snapshot; exact settling time, machine specification, memory counter semantics and workload not established. Not a controlled benchmark, full runtime qualification, or malware guarantee. Linux and macOS CI for 1650be65 completed successfully; Windows build/tests/package passed but runner GUI runtime failed. Real Windows demo launch observed, duplicate-video regression still requires retest.