# GLib 0.18.5 upstream fix qualification

RustSec RUSTSEC-2024-0429 is an informational unsoundness advisory, not a counted vulnerability. The optimized build may dereference a null pointer because a C variadic call writes through an immutable reference. The application uses GTK3/WebKitGTK and their glib 0.18 dependency chain; replacing only glib with 0.20 would break compatible type identities.

Source: exact official glib 0.18.5 crate archive, checksum from existing Cargo.lock, and the two-line fix from https://github.com/gtk-rs/gtk-rs-core/pull/1343 (merge 05dff0ee696f9bcd8617cd48c4b812d046d440cb). Upstream license retained inside the source archive.

The experiment verifies the original archive checksum, applies the upstream patch without fuzz, compiles optimized tests, adds coverage for all five affected methods, and retains patched source plus checksums and test lockfile. It does not modify the main workspace or suppress the advisory. A passing result is a prerequisite for review and committing the exact patched source; the application must then use a locked local patch and pass its own tests. The original advisory remains documented even if the scanner does not report local path packages.

No app installation, credentials, or releases are involved.
