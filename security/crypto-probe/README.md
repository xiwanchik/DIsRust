# Crypto migration probe

This is an isolated workspace; it does not modify the main application's dependency graph. It evaluates published versions p256 0.14.0, ed25519-dalek 3.0.0, hpke-rs 0.8.1 and its RustCrypto backend 0.8.0, crypto-bigint 0.7.12 and curve25519-dalek 5.1.0.

Checks: RFC 6979 A.2.5 P-256 deterministic signature and DER encoding, RFC 8032 7.1 Ed25519, RFC 9180 A.3.1 P-256 HPKE key derivation/decryption/exporter, fresh key and sender/receiver roundtrips, rejection of tampered signatures and ciphertext. All key material in known-answer tests is public RFC test data. No Discord account or network is used by tests.

Reference: https://www.rfc-editor.org/rfc/rfc6979#appendix-A.2.5
https://www.rfc-editor.org/rfc/rfc8032#section-7.1
https://www.rfc-editor.org/rfc/rfc9180#appendix-A.3.1

The candidate versions were checked against the official crates.io index. The old HPKE SHAKE advisories 0207 and 0208 are patched from libcrux-sha3 0.0.10; new hpke-rs pins 0.0.12. A full RustSec scan still must verify the entire new graph, including all other advisories.

CI generates a candidate lockfile once, runs --locked tests and a strict audit, and retains the lockfile. On successful qualification, review and commit the exact generated lockfile before reuse. This is a feasibility probe, NOT a completed OpenMLS migration. Integrate the upstream OpenMLS credential/provider adapters only after these checks; keep DAVE cipher suite and real interoperability tests.

No advisory ignores. No production release. The main workspace remains unchanged.
