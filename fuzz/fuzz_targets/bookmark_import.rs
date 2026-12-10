//! Fuzz the Netscape bookmark HTML importer.

#![no_main]
use libfuzzer_sys::fuzz_target;
use oxyn_core::bookmarks::BookmarksStore;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    let mut store = BookmarksStore::default();
    let added = store.import_netscape_html(input);
    // Invariant: only http(s) URLs ever reach the store.
    for b in &store.items {
        assert!(
            b.url.starts_with("http://") || b.url.starts_with("https://"),
            "imported a non-http URL: {}",
            b.url
        );
        let _ = added;
    }
});
