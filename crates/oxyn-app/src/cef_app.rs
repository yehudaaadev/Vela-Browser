use cef::*;
use windows_sys::Win32::Foundation::HWND;

use crate::{
    tabs::{self, TabId},
    window,
};

wrap_app! {
    pub struct OxynApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(cmd) = command_line else {
                return;
            };
            let enable_switch = CefString::from("enable-direct-composition");
            let disable_switch = CefString::from("disable-direct-composition");
            if cmd.has_switch(Some(&enable_switch)) == 0
                && cmd.has_switch(Some(&disable_switch)) == 0
            {
                // Avoid Windows DirectComposition GPU process breakpoint crashes (0x80000003)
                // on certain display/virtual-adapter stacks while keeping D3D11 hardware GPU.
                cmd.append_switch(Some(&disable_switch));
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(OxynBrowserProcessHandler::new())
        }
    }
}

wrap_browser_process_handler! {
    struct OxynBrowserProcessHandler;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            window::create_main_window();
            tabs::open_new_tab(None);
        }
    }
}

wrap_client! {
    struct OxynClient {
        tab_id: TabId,
    }

    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(OxynDisplayHandler::new(self.tab_id))
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(OxynLifeSpanHandler::new(self.tab_id))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(OxynLoadHandler::new(self.tab_id))
        }
    }
}

wrap_display_handler! {
    struct OxynDisplayHandler {
        tab_id: TabId,
    }

    impl DisplayHandler {
        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let is_main = frame.is_some_and(|f| f.is_main() != 0);
            if !is_main {
                return;
            }
            let url = url.map(CefString::to_string).unwrap_or_default();
            tabs::update_tab_address(self.tab_id, url);
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let title = title.map(CefString::to_string).unwrap_or_default();
            tabs::update_tab_title(self.tab_id, title);
        }
    }
}

wrap_load_handler! {
    struct OxynLoadHandler {
        tab_id: TabId,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            can_go_back: ::std::os::raw::c_int,
            can_go_forward: ::std::os::raw::c_int,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            tabs::update_tab_loading(
                self.tab_id,
                is_loading != 0,
                can_go_back != 0,
                can_go_forward != 0,
            );
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let code = sys::cef_errorcode_t::from(error_code);
            if code == sys::cef_errorcode_t::ERR_ABORTED {
                return;
            }

            let Some(frame) = frame else {
                return;
            };

            let error_text = error_text.map(CefString::to_string).unwrap_or_default();
            let failed_url = failed_url.map(CefString::to_string).unwrap_or_default();
            let html = format!(
                "<html><body style='font-family:Segoe UI,sans-serif;background:#14171c;color:#e6edf3;padding:32px;'>\
                <h2>Failed to load page</h2>\
                <p><b>URL:</b> {}</p>\
                <p><b>Error:</b> {} ({})</p>\
                </body></html>",
                escape_html(&failed_url),
                escape_html(&error_text),
                code as i32
            );
            let encoded = CefString::from(&base64_encode(Some(html.as_bytes())));
            let uri = CefString::from(&uriencode(Some(&encoded), 0)).to_string();
            let data_url = CefString::from(format!("data:text/html;base64,{uri}").as_str());
            frame.load_url(Some(&data_url));
        }
    }
}

wrap_task! {
    struct OpenTabTask {
        url: String,
    }

    impl Task {
        fn execute(&self) {
            tabs::open_new_tab(Some(&self.url));
        }
    }
}

wrap_life_span_handler! {
    struct OxynLifeSpanHandler {
        tab_id: TabId,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let Some(browser) = browser.cloned() else {
                return;
            };
            let child_hwnd: HWND = browser
                .host()
                .map(|h| h.window_handle().0.cast())
                .unwrap_or(std::ptr::null_mut());
            tabs::attach_browser(self.tab_id, browser, child_hwnd);
        }

        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let url = target_url.map(CefString::to_string).unwrap_or_default();
            if !url.is_empty() {
                // on_before_popup runs on the CEF IO thread; marshal UI state mutation to the UI thread.
                let mut task = OpenTabTask::new(url);
                post_task(ThreadId::UI, Some(&mut task));
            }
            // Cancel the standalone popup window because we opened a tab instead.
            1
        }

        fn do_close(&self, browser: Option<&mut Browser>) -> ::std::os::raw::c_int {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            tabs::handle_do_close(self.tab_id, browser)
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            tabs::remove_tab_record(self.tab_id);
        }
    }
}

pub fn create_browser_for_tab(tab_id: TabId, parent_hwnd: HWND, bounds: &Rect, url: &str) {
    let parent_handle = sys::HWND(parent_hwnd.cast());
    let window_info = WindowInfo {
        runtime_style: RuntimeStyle::ALLOY,
        ..Default::default()
    }
    .set_as_child(parent_handle, bounds);

    let settings = BrowserSettings::default();
    let mut client = OxynClient::new(tab_id);
    let cef_url = CefString::from(url);

    browser_host_create_browser(
        Some(&window_info),
        Some(&mut client),
        Some(&cef_url),
        Some(&settings),
        None,
        None,
    );
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}
