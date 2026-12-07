# Combined security candidate — NOT qualified

Source parents:
- f12e1c5bd7aba284c7958422faf54ab55115ab16: isolated installer, account caches, network privacy.
- 3e52e26bf4bf0fa4fad6c302675313d441c74266: modern MLS provider, XML backport.

Both source histories retained. The starting lock combines the XML backport with the existing isolated client's direct ring and zeroize dependencies, but still requires Cargo to resolve the modern MLS graph. Do not treat this intermediate commit as buildable with --locked. The dedicated workflow resolves the candidate once, verifies minimum fixed versions, runs RustSec and publishes only dependency evidence (no binaries). Review the generated lock and commit its exact contents before whole-workspace qualification on Windows, Linux and macOS.

Additional hardening: signed attachment PUTs use a dedicated client with all redirects disabled; local regression test verifies a 307 is returned without following. macOS matrix fail-fast disabled so both architectures report independently. Pin the toolchain for local as well as CI builds. No advisory ignores or releases.

Previously observed: integrated DAVE/voice test step passed on 3e52e26; Windows locked release test step and Linux synthetic install/uninstall step passed on 9cf3169. These results do not qualify this combined commit.

Remaining acceptance: committed lock, all platform tests and packaging, strict RustSec, runtime network and antivirus assessment, real isolated-account DAVE interoperability. Full integration is required before merge to main.
