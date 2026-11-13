/// Shows the always-on-top notification in the top-right corner of the
/// screen the user is playing on. Returns immediately.
#[flutter_rust_bridge::frb(sync)]
pub fn show_toast(title: String, subtitle: String, is_error: bool) {
    #[cfg(windows)]
    crate::api::toast::show(&title, &subtitle, is_error);
    #[cfg(not(windows))]
    let _ = (title, subtitle, is_error);
}
