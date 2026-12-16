fn main() {
    // `download-tdlib` yoqilgan bo'lsa TDLib 1.8.61 avtomatik yuklab olinadi va link qilinadi.
    #[cfg(any(feature = "download-tdlib", feature = "local-tdlib"))]
    tdlib_rs::build::build(None);
}
