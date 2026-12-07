// The same regression exercised against the application's actual GTK dependency.
#![cfg(target_os = "linux")]
use gtk::glib::{prelude::*, Variant};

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
