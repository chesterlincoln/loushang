use crate::launcher::Result;
use gtk::{gdk, glib::Propagation, prelude::*};
use webkit2gtk::{
    DownloadExt, NavigationPolicyDecision, NavigationPolicyDecisionExt, PermissionRequestExt,
    PolicyDecisionExt, PolicyDecisionType, URIRequestExt, WebContext, WebContextExt, WebView,
    WebViewExt,
};

pub(super) fn show(link: &str) -> Result<()> {
    gtk::init().map_err(|_| "桌面窗口无法启动，请检查 GTK 和显示服务")?;
    let context = WebContext::new_ephemeral();
    context.set_sandbox_enabled(true);
    context.connect_download_started(|_, d| d.cancel());
    let page = WebView::with_context(&context);
    let initial = link.to_owned();
    let home = link.split('#').next().unwrap_or_default().to_owned();
    page.connect_decide_policy(move |_, policy, kind| {
        match kind {
            PolicyDecisionType::Response => return false,
            PolicyDecisionType::NavigationAction => {
                let dest = policy
                    .downcast_ref::<NavigationPolicyDecision>()
                    .and_then(|p| p.navigation_action())
                    .and_then(|a| a.request())
                    .and_then(|r| r.uri());
                if dest.as_deref().is_some_and(|s| s == initial || s == home) {
                    return false;
                }
            }
            _ => {}
        }
        policy.ignore();
        true
    });
    page.connect_context_menu(|_, _, _, _| true);
    page.connect_permission_request(|_, req| {
        req.deny();
        true
    });
    page.connect_key_press_event(|page, key| {
        use gdk::keys::constants as keys;
        if key.state().contains(gdk::ModifierType::CONTROL_MASK) {
            let level = match key.keyval() {
                keys::plus | keys::equal => page.zoom_level() + 0.1,
                keys::minus => page.zoom_level() - 0.1,
                keys::_0 => 1.0,
                keys::q => {
                    gtk::main_quit();
                    return Propagation::Stop;
                }
                _ => return Propagation::Proceed,
            };
            page.set_zoom_level(level.clamp(0.7, 1.8));
            return Propagation::Stop;
        }
        Propagation::Proceed
    });
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Loushang · Coding");
    window.set_default_size(1160, 800);
    window.set_size_request(360, 390);
    window.add(&page);
    window.connect_destroy(|_| gtk::main_quit());
    page.load_uri(link);
    window.show_all();
    gtk::main();
    Ok(())
}
