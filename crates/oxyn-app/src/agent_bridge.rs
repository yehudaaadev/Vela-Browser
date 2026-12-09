use std::{
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use cef::{ImplTask, Task, ThreadId, WrapTask, post_task, rc::Rc, wrap_task};
use oxyn_agent::{
    AgentTabInfo, BrowserBridge, ConfirmDecision, ElementMetadata, SnapshotResult, format_ax_tree,
};
use oxyn_tabs::TabId;
use serde_json::{Value, json};

use crate::{cdp, tabs, window};

const UI_TIMEOUT: Duration = Duration::from_secs(15);
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(120);

type UiClosure = Box<dyn FnOnce() + Send + 'static>;

wrap_task! {
    struct UiClosureTask {
        func: Arc<Mutex<Option<UiClosure>>>,
    }

    impl Task {
        fn execute(&self) {
            if let Ok(mut guard) = self.func.lock()
                && let Some(f) = guard.take()
            {
                f();
            }
        }
    }
}

fn run_on_ui<T: Send + 'static>(
    timeout: Duration,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = mpsc::sync_channel::<T>(1);
    let closure: UiClosure = Box::new(move || {
        let res = f();
        let _ = tx.send(res);
    });
    let mut task = UiClosureTask::new(Arc::new(Mutex::new(Some(closure))));
    if post_task(ThreadId::UI, Some(&mut task)) == 0 {
        return Err("Failed to post task to CEF UI thread".to_string());
    }
    rx.recv_timeout(timeout)
        .map_err(|_| "Timed out waiting for CEF UI thread".to_string())
}

fn cdp_call(tab_id: u32, method: &str, params: Value) -> Result<Value, String> {
    let (tx, rx) = mpsc::sync_channel::<Result<Value, String>>(1);
    let method_owned = method.to_string();
    let tid = TabId(tab_id);

    let dispatch: UiClosure = Box::new(move || {
        let browser = match tabs::require_agent_browser(tid) {
            Ok(b) => b,
            Err(e) => {
                let _ = tx.send(Err(e));
                return;
            }
        };
        cdp::send_command_on_ui(&browser, &method_owned, params, tx);
    });
    let mut task = UiClosureTask::new(Arc::new(Mutex::new(Some(dispatch))));
    if post_task(ThreadId::UI, Some(&mut task)) == 0 {
        return Err("Failed to post CDP task to CEF UI thread".to_string());
    }
    rx.recv_timeout(UI_TIMEOUT)
        .map_err(|_| format!("Timed out waiting for CDP response ({method})"))?
}

pub struct OxynBrowserBridge;

impl BrowserBridge for OxynBrowserBridge {
    fn list_tabs(&self) -> Result<Vec<AgentTabInfo>, String> {
        run_on_ui(UI_TIMEOUT, tabs::list_agent_tabs)
    }

    fn open_tab(&self, url: &str) -> Result<AgentTabInfo, String> {
        let target = url.to_string();
        run_on_ui(UI_TIMEOUT, move || tabs::open_agent_tab(&target))?
    }

    fn close_tab(&self, tab_id: u32) -> Result<(), String> {
        run_on_ui(UI_TIMEOUT, move || tabs::close_agent_tab(TabId(tab_id)))?
    }

    fn switch_tab(&self, tab_id: u32) -> Result<(), String> {
        run_on_ui(UI_TIMEOUT, move || tabs::switch_agent_tab(TabId(tab_id)))?
    }

    fn navigate_tab(&self, tab_id: u32, url: &str) -> Result<AgentTabInfo, String> {
        let target = url.to_string();
        run_on_ui(UI_TIMEOUT, move || {
            tabs::navigate_agent_tab(TabId(tab_id), &target)
        })?
    }

    fn snapshot_tab(&self, tab_id: u32) -> Result<SnapshotResult, String> {
        let ax_tree = cdp_call(tab_id, "Accessibility.getFullAXTree", json!({}))?;
        let (page_url, page_title) =
            run_on_ui(UI_TIMEOUT, move || tabs::get_agent_tab_meta(TabId(tab_id)))??;
        let snap = format_ax_tree(&ax_tree, &page_url, &page_title);
        let elems = snap.elements.clone();
        run_on_ui(UI_TIMEOUT, move || {
            tabs::store_snapshot_elements(TabId(tab_id), elems);
        })?;
        Ok(snap)
    }

    fn inspect_element(&self, tab_id: u32, element_id: &str) -> Result<ElementMetadata, String> {
        let elem_id = element_id.to_string();
        let (elem_ref, page_url) = run_on_ui(UI_TIMEOUT, move || {
            tabs::resolve_snapshot_element(TabId(tab_id), &elem_id)
        })??;

        let desc = cdp_call(
            tab_id,
            "DOM.describeNode",
            json!({ "backendNodeId": elem_ref.backend_node_id }),
        )?;
        let doc = cdp_call(
            tab_id,
            "DOM.getDocument",
            json!({ "depth": -1, "pierce": true }),
        )
        .ok();

        let node = desc.get("node").unwrap_or(&Value::Null);
        let tag = node
            .get("nodeName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let attrs = parse_cdp_attributes(node.get("attributes"));
        let inside_form = doc
            .as_ref()
            .and_then(|d| d.get("root"))
            .is_some_and(|root| is_descendant_of_form(root, elem_ref.backend_node_id, false));
        let input_type = attrs.get("type").cloned().unwrap_or_default();
        let can_submit_form = match tag.as_str() {
            "button" => {
                let t = input_type.to_ascii_lowercase();
                t.is_empty() || t == "submit" || inside_form
            }
            "input" => matches!(
                input_type.to_ascii_lowercase().as_str(),
                "submit" | "image" | "button"
            ),
            _ => inside_form || attrs.contains_key("formaction") || attrs.contains_key("onclick"),
        };

        let label = if !elem_ref.name.is_empty() {
            elem_ref.name
        } else {
            attrs
                .get("aria-label")
                .or_else(|| attrs.get("placeholder"))
                .cloned()
                .unwrap_or_default()
        };

        Ok(ElementMetadata {
            tag,
            role: elem_ref.role,
            input_type,
            autocomplete: attrs.get("autocomplete").cloned().unwrap_or_default(),
            name: attrs.get("name").cloned().unwrap_or_default(),
            id: attrs.get("id").cloned().unwrap_or_default(),
            label,
            href: attrs.get("href").cloned().unwrap_or_default(),
            page_url,
            inside_form,
            can_submit_form,
        })
    }

    fn click_element(&self, tab_id: u32, element_id: &str) -> Result<String, String> {
        let elem_id = element_id.to_string();
        let (elem_ref, _) = run_on_ui(UI_TIMEOUT, move || {
            tabs::resolve_snapshot_element(TabId(tab_id), &elem_id)
        })??;

        let _ = cdp_call(
            tab_id,
            "DOM.scrollIntoViewIfNeeded",
            json!({ "backendNodeId": elem_ref.backend_node_id }),
        );

        let box_res = cdp_call(
            tab_id,
            "DOM.getBoxModel",
            json!({ "backendNodeId": elem_ref.backend_node_id }),
        )?;
        let (x, y) = extract_box_center(&box_res)
            .ok_or_else(|| format!("Element '{element_id}' has no visible bounding box"))?;

        cdp_call(
            tab_id,
            "Input.dispatchMouseEvent",
            json!({
                "type": "mousePressed",
                "x": x,
                "y": y,
                "button": "left",
                "clickCount": 1
            }),
        )?;
        cdp_call(
            tab_id,
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseReleased",
                "x": x,
                "y": y,
                "button": "left",
                "clickCount": 1
            }),
        )?;

        Ok(format!(
            "Clicked {} ({}: \"{}\") at ({:.0}, {:.0})",
            element_id, elem_ref.role, elem_ref.name, x, y
        ))
    }

    fn type_text(&self, tab_id: u32, element_id: &str, text: &str) -> Result<String, String> {
        let elem_id = element_id.to_string();
        let (elem_ref, _) = run_on_ui(UI_TIMEOUT, move || {
            tabs::resolve_snapshot_element(TabId(tab_id), &elem_id)
        })??;

        let _ = cdp_call(
            tab_id,
            "DOM.scrollIntoViewIfNeeded",
            json!({ "backendNodeId": elem_ref.backend_node_id }),
        );
        cdp_call(
            tab_id,
            "DOM.focus",
            json!({ "backendNodeId": elem_ref.backend_node_id }),
        )?;
        cdp_call(tab_id, "Input.insertText", json!({ "text": text }))?;

        Ok(format!("Typed into {} ({})", element_id, elem_ref.role))
    }

    fn scroll_tab(&self, tab_id: u32, dx: i32, dy: i32) -> Result<(), String> {
        let _ = cdp_call(
            tab_id,
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseWheel",
                "x": 400,
                "y": 300,
                "deltaX": dx,
                "deltaY": dy
            }),
        )?;
        Ok(())
    }

    fn screenshot_tab(&self, tab_id: u32) -> Result<String, String> {
        let res = cdp_call(tab_id, "Page.captureScreenshot", json!({ "format": "png" }))?;
        res.get("data")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| "CDP Page.captureScreenshot returned no image data".to_string())
    }

    fn get_tab_url(&self, tab_id: u32) -> Result<String, String> {
        run_on_ui(UI_TIMEOUT, move || tabs::get_agent_tab_meta(TabId(tab_id)))?
            .map(|(url, _)| url)
    }

    fn confirm_sensitive_action(
        &self,
        title: &str,
        prompt: &str,
        domain: &str,
    ) -> ConfirmDecision {
        let t = title.to_string();
        let p = prompt.to_string();
        let d = domain.to_string();
        run_on_ui(CONFIRM_TIMEOUT, move || {
            window::show_confirm_dialog(&t, &p, &d)
        })
        .unwrap_or(ConfirmDecision::Deny)
    }

    fn on_domain_approved(&self, domain: &str) {
        let d = domain.to_string();
        let _ = run_on_ui(UI_TIMEOUT, move || {
            tabs::persist_agent_allowed_domain(&d);
        });
    }
}

fn is_descendant_of_form(node: &Value, target_backend_id: i64, in_form: bool) -> bool {
    let now_in_form = in_form
        || node
            .get("nodeName")
            .and_then(Value::as_str)
            .is_some_and(|n| n.eq_ignore_ascii_case("FORM"));
    if node.get("backendNodeId").and_then(Value::as_i64) == Some(target_backend_id) {
        return in_form;
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            if is_descendant_of_form(child, target_backend_id, now_in_form) {
                return true;
            }
        }
    }
    if let Some(content_doc) = node.get("contentDocument")
        && is_descendant_of_form(content_doc, target_backend_id, now_in_form)
    {
        return true;
    }
    false
}

fn parse_cdp_attributes(attrs: Option<&Value>) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let Some(arr) = attrs.and_then(Value::as_array) else {
        return map;
    };
    let mut iter = arr.iter();
    while let (Some(k), Some(v)) = (iter.next(), iter.next()) {
        if let (Some(ks), Some(vs)) = (k.as_str(), v.as_str()) {
            map.insert(ks.to_ascii_lowercase(), vs.to_string());
        }
    }
    map
}

fn extract_box_center(box_res: &Value) -> Option<(f64, f64)> {
    let quad = box_res
        .get("model")?
        .get("content")
        .or_else(|| box_res.get("model")?.get("border"))?
        .as_array()?;
    if quad.len() < 8 {
        return None;
    }
    let xs = [
        quad[0].as_f64()?,
        quad[2].as_f64()?,
        quad[4].as_f64()?,
        quad[6].as_f64()?,
    ];
    let ys = [
        quad[1].as_f64()?,
        quad[3].as_f64()?,
        quad[5].as_f64()?,
        quad[7].as_f64()?,
    ];
    let cx = xs.iter().sum::<f64>() / 4.0;
    let cy = ys.iter().sum::<f64>() / 4.0;
    Some((cx, cy))
}
