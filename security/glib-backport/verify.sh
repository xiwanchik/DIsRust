#!/bin/sh
# Verify the published source before applying the exact upstream fix.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out="$here/evidence"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
    https://static.crates.io/crates/glib/glib-0.18.5.crate -o "$work/glib-0.18.5.crate"
printf '%s  %s\n' '233daaf6e83ae6a12a52055f568f9d7cf4671dabb78ff9560ab6da230ce00ee5' "$work/glib-0.18.5.crate" | sha256sum -c -
tar -xzf "$work/glib-0.18.5.crate" -C "$work"
cd "$work/glib-0.18.5"
patch --batch --forward --fuzz=0 -p1 < "$here/variant-iter.patch"
# Add targeted test coverage for all affected iterator methods.
mkdir -p tests
cat > tests/disrust_variant_str_iter.rs <<'RS'
use glib::{prelude::*, Variant};

#[test]
fn variant_string_iterator_all_access_paths() {
    let v = Variant::array_from_iter::<String>([
        "alpha".to_string().to_variant(),
        "beta".to_string().to_variant(),
        "gamma".to_string().to_variant(),
    ]);
    assert_eq!(v.array_iter_str().unwrap().next(), Some("alpha"));
    assert_eq!(v.array_iter_str().unwrap().nth(1), Some("beta"));
    assert_eq!(v.array_iter_str().unwrap().last(), Some("gamma"));
    assert_eq!(v.array_iter_str().unwrap().next_back(), Some("gamma"));
    assert_eq!(v.array_iter_str().unwrap().nth_back(1), Some("beta"));
    let mut i = v.array_iter_str().unwrap();
    assert_eq!(i.next(), Some("alpha"));
    assert_eq!(i.next_back(), Some("gamma"));
    assert_eq!(i.next_back(), Some("beta"));
    assert_eq!(i.next(), None);
    assert_eq!(i.next_back(), None);
}
RS
# Store the exact patched source before compiling. No executable publication.
tar -czf "$out/glib-0.18.5-patched.tar.gz" -C "$work" glib-0.18.5
(cd "$out" && sha256sum glib-0.18.5-patched.tar.gz > glib-0.18.5-patched.tar.gz.sha256)
cargo generate-lockfile
cp Cargo.lock "$out/probe-Cargo.lock"
cargo test --locked --release --lib variant_iter::tests
cargo test --locked --release --test disrust_variant_str_iter
