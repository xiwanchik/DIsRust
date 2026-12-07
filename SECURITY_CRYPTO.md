# Cryptography remediation and qualification

## Status

Two crypto advisories remain open. No RustSec exceptions. Do not release until dependency remediation and interoperability qualification are complete.

### RUSTSEC-2026-0620 (curve25519-dalek 4.1.3)

Source: https://rustsec.org/advisories/RUSTSEC-2026-0620 and https://github.com/dalek-cryptography/curve25519-dalek/issues/934.

The affected backend in 4.1.3 is enabled by nightly builds with runtime AVX-512 dispatch on compatible CPUs. The official workaround for this version is stable compilation or forcing the serial backend. Stable Rust 1.100.1 was observed in the previous successful Windows run. This candidate pins that exact toolchain in the workspace and CI and guards the voice release build against nightly or bootstrap feature activation. This does not upgrade the vulnerable crate, does not waive its audit finding, and does not establish that all custom builds are protected. Keep normal stable SIMD performance rather than force every CPU to serial.

The permanent resolution requires replacing the old ed25519-dalek 2.2.0 and x25519-dalek 2.0.1 dependency chain or migrating to a maintained alternative that no longer includes curve25519-dalek 4.x. The fixed version is >=5.1.0.

### RUSTSEC-2026-0387 (crypto-bigint 0.5.5)

Source: https://rustsec.org/advisories/RUSTSEC-2026-0387 and https://github.com/RustCrypto/crypto-bigint/pull/1365. RustSec recommends >=0.7.9 (0.7.6–0.7.8 yanked). The current elliptic-curve 0.13.8 consumers constrain crypto-bigint to 0.5.x. The advisory describes secret-dependent timing in several operations; stable compilation does NOT address it.

DAVE protocol v1 explicitly selects MLS_128_DHKEMP256_AES128GCM_SHA256_P256 in the vendored davey session. P-256 is also used directly by davey signing_key_pair.rs and indirectly by openmls_basic_credential, openmls_rust_crypto and hpke-rs-rust-crypto. Merely upgrading OpenMLS from 0.8 to 0.9 does not solve this: its current published RustCrypto provider still depends on p256 0.13 and ed25519-dalek 2.x. Do not change the DAVE ciphersuite or implement ad hoc cryptography.

### Permanent migration candidate

The upstream OpenMLS libcrux provider development source implements P-256 ECDSA and DHKEM-P256 and lists the required DAVE suite. Source: https://github.com/openmls/openmls/blob/main/libcrux_crypto/src/crypto.rs. The latest inspected released libcrux provider 0.4.0 does not have the same dependency set; do not assume the development branch functionality is released. Evaluate a compatible published provider with the exact ciphersuite first, and check its HPKE and signature formats. Alternatively migrate the RustCrypto provider and signer to the maintained elliptic-curve / dalek families, preserving the existing MLS interface and the vendored HPKE security backport. The direct P-256 signing helper and test-only RustCrypto providers must be migrated too, otherwise the old graph remains.

Acceptance:
- exact pinned dependency resolution, no vulnerable package versions in Cargo.lock, no advisory suppression;
- published and reviewed crypto implementation, no custom arithmetic;
- unchanged DAVE cipher suite, DER signature encoding, key encodings, wire format;
- existing MLS and DAVE roundtrip tests, add interoperability tests against the previous provider on synthetic identities and known vectors, then real isolated voice/video calls with a test account;
- Windows, Linux and macOS compile/test results; performance comparison before release.

## Validation

This commit only enforces the stable-toolchain workaround. New CI results and the permanent provider migration are pending.
