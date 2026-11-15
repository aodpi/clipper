#[flutter_rust_bridge::frb(sync)]
pub fn show_toast(title: String, subtitle: String, is_error: bool) {
    #[cfg(windows)]
    crate::api::toast::show(&title, &subtitle, is_error);
}
