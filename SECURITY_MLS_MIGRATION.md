# Experimental OpenMLS migration

Source adapters: https://github.com/openmls/openmls/tree/47dbedecad0c1fd8eb5368d582250ebfcc1e1ce6 (MIT, original license retained in both directories). Preserve OpenMLS 0.8.1 and its trait ABI, DAVE v1 ciphersuite and raw key/DER formats. Update P-256 0.14.0, Ed25519 3.0.0 and HPKE 0.8.1 / RustCrypto backend 0.8.0, using published primitives, not new arithmetic. Keep the old HPKE source and license for provenance, but remove its active patch. Existing voice MLS, media and transport tests are not changed.

The isolated probe bc3c26e passed 5 RFC/roundtrip tests and RustSec reported no vulnerabilities, one unmaintained warning. That does NOT qualify this integrated workspace. This candidate starts from XML branch 1804b65, not the in-flight installation-isolation branch. It intentionally retains the old root lock until CI resolves a candidate graph; no production build may use an uncommitted resolution.

Acceptance: resolve with minimal changes to existing lock, review the generated lock, require zero known vulnerabilities, ensure old crypto-bigint and dalek are absent, pass existing DAVE and voice tests and qualify actual interoperability on all platforms. No exception to audit; no release.
