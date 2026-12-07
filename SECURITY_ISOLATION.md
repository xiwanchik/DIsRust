# DIsRust isolation

This branch is based on f92ab84023687ed2f7b22afca57e9d1c73761eb2. Do not install builds from intermediate commits.

Goal: no automatic reuse, alteration or deletion of original RustCord's credentials, data, installation files or instance IPC. No automatic import of upstream credentials. Existing DIsRust test builds using upstream namespaces are intentionally not migrated. A new login is required.

First changes: independent OS credential service and configuration/cache roots; remove the global Windows taskkill-by-image fallback. Other platform/packaging identifiers must be updated before qualification.

Security scope: user-level isolation, not a sandbox against malicious software running as the same OS user. Discord tokens still carry account authority. Full release remains blocked by crypto advisories and runtime qualification.

Additional privacy hardening: Unix account disk caches now use ring AES-256-GCM, with an independent 256-bit random key stored in DIsRust's OS keyring. No plaintext fallback; unavailable/corrupt keyring disables persistence. Changed cache format rejects old plaintext/legacy files. Synthetic tests cover tampering, malformed keys, wrong key and roundtrip. Actual desktop keyring integration and multi-instance runtime checks still required. Message/snapshot caching is retained on platforms with usable keyrings; Windows continues DPAPI. Login and captcha origin checks require HTTPS port 443 and no userinfo. Login error diagnostics no longer include the arbitrary server error message. No protocol or DAVE changes here.

Installer and packaging qualification: executable, uninstaller, shortcut, registry, desktop, bundle and IPC identities changed; upstream RustCord executable directory explicitly rejected by Windows setup. Linux synthetic-home tests exercise install/uninstall without touching original files. Windows CI tests refusal of a synthetic upstream install. These tests are not evidence of complete real-world isolation until executed successfully. CI action references pinned, release jobs removed pending qualification, compiler pinned. Original repository package names and protocol identifiers intentionally remain where required for Cargo and Discord compatibility.
