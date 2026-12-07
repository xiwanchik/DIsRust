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
