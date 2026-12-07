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
