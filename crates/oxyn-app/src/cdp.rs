use std::{
    cell::RefCell,
    collections::HashMap,
    sync::mpsc::SyncSender,
    sync::atomic::{AtomicI32, Ordering},
};

use cef::*;
use oxyn_tabs::TabId;
use serde_json::Value;

static NEXT_CDP_ID: AtomicI32 = AtomicI32::new(1);

thread_local! {
    static PENDING_CDP: RefCell<HashMap<i32, SyncSender<Result<Value, String>>>> =
        RefCell::new(HashMap::new());
}

wrap_dev_tools_message_observer! {
    pub struct OxynDevToolsObserver {
        tab_id: TabId,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            let tx_opt = PENDING_CDP.with(|m| m.borrow_mut().remove(&message_id));
            let Some(tx) = tx_opt else {
                return;
            };
            let raw = result.unwrap_or(&[]);
            let parsed: Value = if raw.is_empty() {
                Value::Null
            } else {
                serde_json::from_slice(raw).unwrap_or_else(|_| {
                    Value::String(String::from_utf8_lossy(raw).into_owned())
                })
            };

            if success != 0 {
                let _ = tx.send(Ok(parsed));
            } else {
                let _ = tx.send(Err(format!(
                    "CDP error on tab {}: {}",
                    self.tab_id.0, parsed
                )));
            }
        }
    }
}

pub fn attach_observer(tab_id: TabId, browser: &Browser) -> Option<Registration> {
    let host = browser.host()?;
    let mut observer = OxynDevToolsObserver::new(tab_id);
    host.add_dev_tools_message_observer(Some(&mut observer))
}

/// Sends a CDP command on CEF's UI thread and delivers the asynchronous JSON result via `reply_tx`.
pub fn send_command_on_ui(
    browser: &Browser,
    method: &str,
    params: Value,
    reply_tx: SyncSender<Result<Value, String>>,
) {
    debug_assert_ne!(currently_on(ThreadId::UI), 0);
    let Some(host) = browser.host() else {
        let _ = reply_tx.send(Err("BrowserHost unavailable".to_string()));
        return;
    };

    let msg_id = NEXT_CDP_ID.fetch_add(1, Ordering::Relaxed);
    let payload = serde_json::json!({
        "id": msg_id,
        "method": method,
        "params": params,
    });
    let Ok(bytes) = serde_json::to_vec(&payload) else {
        let _ = reply_tx.send(Err("Failed to serialize CDP payload".to_string()));
        return;
    };

    PENDING_CDP.with(|m| {
        m.borrow_mut().insert(msg_id, reply_tx);
    });

    if host.send_dev_tools_message(Some(&bytes)) == 0 {
        let tx = PENDING_CDP.with(|m| m.borrow_mut().remove(&msg_id));
        if let Some(tx) = tx {
            let _ = tx.send(Err(format!("send_dev_tools_message failed for {method}")));
        }
    }
}
