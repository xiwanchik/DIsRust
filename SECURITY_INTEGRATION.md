# Combined security candidate — NOT qualified

Source parents:
- f12e1c5bd7aba284c7958422faf54ab55115ab16: isolated installer, account caches, network privacy.
- 3e52e26bf4bf0fa4fad6c302675313d441c74266: modern MLS provider, XML backport.

Both source histories retained. The starting lock combines the XML backport with the existing isolated client's direct ring and zeroize dependencies, but still requires Cargo to resolve the modern MLS graph. Do not treat this intermediate commit as buildable with --locked. The dedicated workflow resolves the candidate once, verifies minimum fixed versions, runs RustSec and publishes only dependency evidence (no binaries). Review the generated lock and commit its exact contents before whole-workspace qualification on Windows, Linux and macOS.

Additional hardening: signed attachment PUTs use a dedicated client with all redirects disabled; local regression test verifies a 307 is returned without following. macOS matrix fail-fast disabled so both architectures report independently. Pin the toolchain for local as well as CI builds. No advisory ignores or releases.

Previously observed: integrated DAVE/voice test step passed on 3e52e26; Windows locked release test step and Linux synthetic install/uninstall step passed on 9cf3169. These results do not qualify this combined commit.

Remaining acceptance: committed lock, all platform tests and packaging, strict RustSec, runtime network and antivirus assessment, real isolated-account DAVE interoperability. Full integration is required before merge to main.

## Resolved lock evidence

CI run https://github.com/xiwanchik/DIsRust/actions/runs/47885205839 completed successfully for 04a74c10f65bccb779145f40281df593f4fa4ff0. All previous vulnerable package versions absent; RustSec scanned 929 packages, no counted vulnerabilities, 13 warnings. Exact lock reconstructed from CI unified diff with every hunk and context checked; SHA-256 verified against runner output: `a8aec2ea64d1a6ee897c62517a9940144fb131aa1f062c16bd4a4709e3a8c1cf`. Lock committed unchanged. Full workspace qualification still pending. The GLib unsoundness advisory remains open; a separate upstream backport experiment is not yet incorporated.

GLib follow-up: exact independently verified 122-file source tree e223bd3839e7e5be396978f59fa0dbc2c3868d30 added as a local patch, with source provenance and the RUSTSEC-2024-0429 advisory explicitly documented in SECURITY_GLIB.md. Isolated optimized tests passed 12/12; integrated tests pending. Cargo.lock source identity changed; fresh locked audit required.


## Current qualification

The committed lock is resolved, and the GLib backport is integrated. The earlier paragraphs describe historical intermediate states, not the current source. See QUALIFICATION.md for verified preceding CI and the unified candidate acceptance criteria. No full combined release qualification or general malware-free guarantee.