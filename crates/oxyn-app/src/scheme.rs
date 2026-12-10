use std::{
    cell::Cell,
    sync::Arc,
};

use cef::*;

use crate::tabs;

const OXYN_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'self'";

pub fn register_oxyn_scheme(registrar: Option<&mut SchemeRegistrar>) {
    let Some(reg) = registrar else {
        return;
    };
    let scheme = CefString::from("oxyn");
    let options = (sys::cef_scheme_options_t::CEF_SCHEME_OPTION_STANDARD as i32)
        | (sys::cef_scheme_options_t::CEF_SCHEME_OPTION_SECURE as i32)
        | (sys::cef_scheme_options_t::CEF_SCHEME_OPTION_FETCH_ENABLED as i32);
    reg.add_custom_scheme(Some(&scheme), options as ::std::os::raw::c_int);
}

pub fn register_oxyn_scheme_factory() {
    let scheme = CefString::from("oxyn");
    let mut factory = OxynSchemeHandlerFactory::new();
    register_scheme_handler_factory(Some(&scheme), None, Some(&mut factory));
}

pub fn is_internal_oxyn_url(url: &str) -> bool {
    url.trim_start().to_ascii_lowercase().starts_with("oxyn://")
}

wrap_scheme_handler_factory! {
    struct OxynSchemeHandlerFactory;

    impl SchemeHandlerFactory {
        fn create(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            scheme_name: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let scheme = scheme_name.map(|s| s.to_string()).unwrap_or_default();
            if !scheme.eq_ignore_ascii_case("oxyn") {
                return None;
            }
            let req = request?;
            let url = CefString::from(&req.url()).to_string();
            let referrer = CefString::from(&req.referrer_url()).to_string();
            let is_main = frame.map(|f| f.is_main() != 0).unwrap_or(false);

            // Prevent external web pages from embedding or fetching oxyn:// resources.
            if !referrer.is_empty() && !is_internal_oxyn_url(&referrer) {
                return None;
            }
            if !is_main && !url.to_ascii_lowercase().starts_with("oxyn://api/") {
                return None;
            }

            let (status, mime, body) = route_oxyn_request(&url);
            Some(OxynResourceHandler::new(
                status,
                mime.to_string(),
                Arc::new(body.into_bytes()),
                Cell::new(0),
            ))
        }
    }
}

wrap_resource_handler! {
    struct OxynResourceHandler {
        status: i32,
        mime: String,
        body: Arc<Vec<u8>>,
        offset: Cell<usize>,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut ::std::os::raw::c_int>,
            _callback: Option<&mut Callback>,
        ) -> ::std::os::raw::c_int {
            if let Some(h) = handle_request {
                *h = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            if let Some(resp) = response {
                resp.set_status(self.status);
                let mime = CefString::from(self.mime.as_str());
                resp.set_mime_type(Some(&mime));
                let csp_name = CefString::from("Content-Security-Policy");
                let csp_val = CefString::from(OXYN_CSP);
                resp.set_header_by_name(Some(&csp_name), Some(&csp_val), 1);
                let nosniff_name = CefString::from("X-Content-Type-Options");
                let nosniff_val = CefString::from("nosniff");
                resp.set_header_by_name(Some(&nosniff_name), Some(&nosniff_val), 1);
            }
            if let Some(len) = response_length {
                *len = self.body.len() as i64;
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: ::std::os::raw::c_int,
            bytes_read: Option<&mut ::std::os::raw::c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> ::std::os::raw::c_int {
            let cur = self.offset.get();
            if cur >= self.body.len() || bytes_to_read <= 0 || data_out.is_null() {
                if let Some(br) = bytes_read {
                    *br = 0;
                }
                return 0;
            }
            let avail = self.body.len() - cur;
            let to_copy = avail.min(bytes_to_read as usize);
            unsafe {
                std::ptr::copy_nonoverlapping(self.body.as_ptr().add(cur), data_out, to_copy);
            }
            self.offset.set(cur + to_copy);
            if let Some(br) = bytes_read {
                *br = to_copy as ::std::os::raw::c_int;
            }
            1
        }
    }
}

fn route_oxyn_request(raw_url: &str) -> (i32, &'static str, String) {
    let trimmed = raw_url.trim();
    let without_scheme = trimmed
        .strip_prefix("oxyn://")
        .or_else(|| trimmed.strip_prefix("OXYN://"))
        .unwrap_or("");
    let path = without_scheme
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');

    let is_dark = tabs::with_state(|s| s.config.theme.is_dark());
    let sandbox_active = tabs::is_sandbox_active();
    let agent_on = tabs::with_state(|s| s.agent_handle.is_some());

    match path {
        "" | "newtab" => (200, "text/html", render_newtab_html(is_dark, sandbox_active, agent_on)),
        "about" => (200, "text/html", render_about_html(is_dark, sandbox_active)),
        "bookmarks" => (
            200,
            "text/html",
            render_placeholder_html(
                is_dark,
                "Bookmarks",
                "Local bookmarks and Netscape HTML import will appear here.",
            ),
        ),
        "history" => (
            200,
            "text/html",
            render_placeholder_html(
                is_dark,
                "History",
                "Local browsing history and range clearing will appear here.",
            ),
        ),
        "downloads" => (
            200,
            "text/html",
            render_placeholder_html(
                is_dark,
                "Downloads",
                "Active and completed downloads will appear here.",
            ),
        ),
        "settings" => (
            200,
            "text/html",
            render_placeholder_html(
                is_dark,
                "Settings",
                "Use the Settings dialog from the menu, or edit settings directly here once wired.",
            ),
        ),
        _ => (
            404,
            "text/html",
            render_placeholder_html(is_dark, "Not Found", "Unknown internal Oxyn page."),
        ),
    }
}

fn base_css(is_dark: bool) -> &'static str {
    if is_dark {
        "body{font-family:'Segoe UI',sans-serif;background:#111418;color:#e6edf3;margin:0;padding:32px;line-height:1.5}\
         .card{max-width:680px;margin:24px auto;padding:24px;border:1px solid #2b313a;border-radius:10px;background:#181c22}\
         h1{margin:0 0 10px;font-size:22px}p{margin:8px 0;color:#9da7b3}\
         code{background:#22272f;padding:2px 6px;border-radius:4px;color:#e6edf3}\
         .pill{display:inline-block;padding:2px 8px;border-radius:99px;font-size:12px;border:1px solid #2b313a;margin-right:6px}\
         a{color:#58a6ff;text-decoration:none}a:hover{text-decoration:underline}"
    } else {
        "body{font-family:'Segoe UI',sans-serif;background:#f6f8fa;color:#1f2328;margin:0;padding:32px;line-height:1.5}\
         .card{max-width:680px;margin:24px auto;padding:24px;border:1px solid #d0d7de;border-radius:10px;background:#ffffff}\
         h1{margin:0 0 10px;font-size:22px}p{margin:8px 0;color:#59636e}\
         code{background:#eff1f3;padding:2px 6px;border-radius:4px;color:#1f2328}\
         .pill{display:inline-block;padding:2px 8px;border-radius:99px;font-size:12px;border:1px solid #d0d7de;margin-right:6px}\
         a{color:#0969da;text-decoration:none}a:hover{text-decoration:underline}"
    }
}

fn render_newtab_html(is_dark: bool, sandbox_active: bool, agent_on: bool) -> String {
    let sbx = if sandbox_active { "Sandbox: ACTIVE" } else { "Sandbox: OFF" };
    let agent = if agent_on { "Agent: ON" } else { "Agent: OFF" };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>New Tab - Oxyn</title><style>{}</style></head>\
         <body><div class=\"card\"><h1>Oxyn</h1>\
         <p>Ad-free, memory-efficient, agent-ready desktop browser.</p>\
         <p><span class=\"pill\">{}</span><span class=\"pill\">{}</span></p>\
         <p>Shortcuts: <code>Ctrl+T</code> new tab, <code>Ctrl+W</code> close tab, <code>Ctrl+L</code> address bar, <code>Ctrl+Shift+K</code> kill AI.</p>\
         <p><a href=\"oxyn://bookmarks\">Bookmarks</a> · <a href=\"oxyn://history\">History</a> · <a href=\"oxyn://downloads\">Downloads</a> · <a href=\"oxyn://about\">About</a></p>\
         </div></body></html>",
        base_css(is_dark),
        sbx,
        agent
    )
}

fn render_about_html(is_dark: bool, sandbox_active: bool) -> String {
    let oxyn_ver = env!("CARGO_PKG_VERSION");
    let cef_ver = format!(
        "{}.{}.{}",
        cef::sys::CEF_VERSION_MAJOR,
        cef::sys::CEF_VERSION_MINOR,
        cef::sys::CEF_VERSION_PATCH
    );
    let chrome_ver = format!(
        "{}.{}.{}.{}",
        cef::sys::CHROME_VERSION_MAJOR,
        cef::sys::CHROME_VERSION_MINOR,
        cef::sys::CHROME_VERSION_BUILD,
        cef::sys::CHROME_VERSION_PATCH
    );
    let sbx = if sandbox_active { "ACTIVE" } else { "OFF" };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>About Oxyn</title><style>{}</style></head>\
         <body><div class=\"card\"><h1>About Oxyn</h1>\
         <p>Oxyn version: <code>{}</code> (experimental / pre-release)</p>\
         <p>CEF version: <code>{}</code></p>\
         <p>Chromium version: <code>{}</code></p>\
         <p>Windows CEF Sandbox: <code>{}</code></p>\
         <p>License: MPL-2.0</p>\
         </div></body></html>",
        base_css(is_dark),
        oxyn_ver,
        cef_ver,
        chrome_ver,
        sbx
    )
}

fn render_placeholder_html(is_dark: bool, title: &str, message: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title} - Oxyn</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{title}</h1><p>{message}</p>\
         <p><a href=\"oxyn://newtab\">Back to New Tab</a></p></div></body></html>",
        title = title,
        css = base_css(is_dark),
        message = message
    )
}
