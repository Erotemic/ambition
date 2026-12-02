//! The embedded views of the shared Ambition asset library.

#[cfg(feature = "static_content")]
include!(concat!(env!("OUT_DIR"), "/embedded_library.rs"));

#[cfg(all(test, feature = "static_content"))]
mod tests {
    use super::{EMBEDDED, SERVED};
    use ambition_asset_manager::content_library::ContentLibrary;

    #[test]
    fn installed_views_keep_asset_paths_and_share_metadata() {
        ContentLibrary::from_embedded(&EMBEDDED).expect("native library");
        ContentLibrary::from_embedded(&SERVED).expect("served library");
        assert_eq!(EMBEDDED.files.len(), SERVED.files.len());
        let mut shared = 0;
        let mut native_only = 0;
        for (embedded, served) in EMBEDDED.files.iter().zip(SERVED.files) {
            assert_eq!(embedded.path, served.path);
            assert_eq!(embedded.address, served.address);
            assert_eq!(embedded.png_digest, served.png_digest);
            if let Some(bytes) = served.bytes {
                assert!(
                    std::ptr::eq(embedded.bytes.unwrap(), bytes),
                    "{}",
                    served.path
                );
                shared += 1;
            } else if embedded.bytes.is_some() {
                native_only += 1;
            }
        }
        assert!(shared > 0);
        assert!(native_only > 0);
    }
}
