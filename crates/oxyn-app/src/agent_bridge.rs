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

    fn wait_for_load(&self, tab_id: u32, timeout_ms: u64) -> Result<AgentTabInfo, String> {
        let state = run_on_ui(UI_TIMEOUT, move || {
            tabs::register_agent_load_waiter(TabId(tab_id))
        })??;
        match state {
            Ok(info) => Ok(info),
            Err(rx) => {
                rx.recv_timeout(Duration::from_millis(timeout_ms))
                    .map_err(|_| format!("Timed out waiting for tab {tab_id} to finish loading"))?;
                run_on_ui(UI_TIMEOUT, move || tabs::get_agent_tab_info(TabId(tab_id)))?
            }
        }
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
        let (elem_ref, before_url) = run_on_ui(UI_TIMEOUT, move || {
            tabs::resolve_snapshot_element(TabId(tab_id), &elem_id)
        })??;
        let before_title = run_on_ui(UI_TIMEOUT, move || tabs::get_agent_tab_meta(TabId(tab_id)))
            .ok()
            .and_then(Result::ok)
            .map(|(_, t)| t)
            .unwrap_or_default();

        let _ = cdp_call(
            tab_id,
            "DOM.scrollIntoViewIfNeeded",
            json!({ "backendNodeId": elem_ref.backend_node_id }),
        );
        std::thread::sleep(Duration::from_millis(40));

        let box_res = cdp_call(
            tab_id,
            "DOM.getBoxModel",
            json!({ "backendNodeId": elem_ref.backend_node_id }),
        )?;
        let metrics_res = cdp_call(tab_id, "Page.getLayoutMetrics", json!({})).ok();
        let viewport = metrics_res.as_ref().and_then(extract_viewport_size);
        let (x, y) = extract_validated_box_center(&box_res, viewport, element_id)?;

        // Verify the target center point is not covered by another element.
        let hit_res = cdp_call(
            tab_id,
            "DOM.getNodeForLocation",
            json!({
                "x": x.round() as i64,
                "y": y.round() as i64,
                "includeUserAgentShadowDOM": true,
                "ignorePointerEventsNone": true
            }),
        );
        if let Ok(hit) = hit_res
            && let Some(hit_backend_id) = hit.get("backendNodeId").and_then(Value::as_i64)
            && hit_backend_id != elem_ref.backend_node_id
        {
            let doc = cdp_call(
                tab_id,
                "DOM.getDocument",
                json!({ "depth": -1, "pierce": true }),
            )
            .ok();
            let covered = doc
                .as_ref()
                .and_then(|d| d.get("root"))
                .is_none_or(|root| {
                    !is_node_or_descendant(root, elem_ref.backend_node_id, hit_backend_id)
                });
            if covered {
                return Err(format!(
                    "Refusing to click '{element_id}': center ({x:.0}, {y:.0}) is covered by another element (hit backendNodeId={hit_backend_id}, target={})",
                    elem_ref.backend_node_id
                ));
            }
        }

        let _ = cdp_call(
            tab_id,
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseMoved",
                "x": x,
                "y": y
            }),
        );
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

        let mut after_url = before_url.clone();
        let mut after_title = before_title.clone();
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(50));
            if let Ok(Ok((u, t))) =
                run_on_ui(UI_TIMEOUT, move || tabs::get_agent_tab_meta(TabId(tab_id)))
            {
                after_url = u;
                after_title = t;
                if after_url != before_url || after_title != before_title {
                    break;
                }
            }
        }

        let outcome = if after_url != before_url {
            format!("navigated from {before_url} to {after_url}")
        } else if after_title != before_title {
            format!("page title changed to \"{after_title}\"")
        } else {
            "no observable navigation or URL change".to_string()
        };

        Ok(format!(
            "Clicked {} ({}: \"{}\") at ({:.0}, {:.0}); {}",
            element_id, elem_ref.role, elem_ref.name, x, y, outcome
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

fn extract_viewport_size(metrics: &Value) -> Option<(f64, f64)> {
    let vp = metrics
        .get("cssVisualViewport")
        .or_else(|| metrics.get("visualViewport"))
        .or_else(|| metrics.get("cssLayoutViewport"))
        .or_else(|| metrics.get("layoutViewport"))?;
    let w = vp.get("clientWidth").and_then(Value::as_f64)?;
    let h = vp.get("clientHeight").and_then(Value::as_f64)?;
    if w > 0.0 && h > 0.0 {
        Some((w, h))
    } else {
        None
    }
}

fn extract_validated_box_center(
    box_res: &Value,
    viewport: Option<(f64, f64)>,
    element_id: &str,
) -> Result<(f64, f64), String> {
    let model = box_res
        .get("model")
        .ok_or_else(|| format!("Element '{element_id}' has no layout box model"))?;
    let quad = model
        .get("border")
        .or_else(|| model.get("content"))
        .and_then(Value::as_array)
        .filter(|q| q.len() >= 8)
        .ok_or_else(|| format!("Element '{element_id}' has no visible bounding box"))?;

    let xs = [
        quad[0].as_f64().unwrap_or(f64::NAN),
        quad[2].as_f64().unwrap_or(f64::NAN),
        quad[4].as_f64().unwrap_or(f64::NAN),
        quad[6].as_f64().unwrap_or(f64::NAN),
    ];
    let ys = [
        quad[1].as_f64().unwrap_or(f64::NAN),
        quad[3].as_f64().unwrap_or(f64::NAN),
        quad[5].as_f64().unwrap_or(f64::NAN),
        quad[7].as_f64().unwrap_or(f64::NAN),
    ];
    if xs.iter().chain(ys.iter()).any(|v| !v.is_finite()) {
        return Err(format!(
            "Element '{element_id}' has non-finite bounding box coordinates"
        ));
    }

    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let width = max_x - min_x;
    let height = max_y - min_y;
    if width < 1.0 || height < 1.0 {
        return Err(format!(
            "Refusing to click '{element_id}': bounding box is zero-sized ({width:.1}x{height:.1})"
        ));
    }

    let cx = (min_x + max_x) / 2.0;
    let cy = (min_y + max_y) / 2.0;
    if cx < 0.0 || cy < 0.0 {
        return Err(format!(
            "Refusing to click '{element_id}': center ({cx:.0}, {cy:.0}) is off-screen"
        ));
    }
    if let Some((vw, vh)) = viewport
        && (cx >= vw || cy >= vh)
    {
        return Err(format!(
            "Refusing to click '{element_id}': center ({cx:.0}, {cy:.0}) is outside viewport ({vw:.0}x{vh:.0})"
        ));
    }

    Ok((cx, cy))
}

fn is_node_or_descendant(node: &Value, ancestor_backend_id: i64, target_backend_id: i64) -> bool {
    fn contains_id(node: &Value, target_id: i64) -> bool {
        if node.get("backendNodeId").and_then(Value::as_i64) == Some(target_id) {
            return true;
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                if contains_id(child, target_id) {
                    return true;
                }
            }
        }
        if let Some(content_doc) = node.get("contentDocument")
            && contains_id(content_doc, target_id)
        {
            return true;
        }
        if let Some(shadows) = node.get("shadowRoots").and_then(Value::as_array) {
            for s in shadows {
                if contains_id(s, target_id) {
                    return true;
                }
            }
        }
        false
    }

    if node.get("backendNodeId").and_then(Value::as_i64) == Some(ancestor_backend_id) {
        return contains_id(node, target_backend_id);
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            if is_node_or_descendant(child, ancestor_backend_id, target_backend_id) {
                return true;
            }
        }
    }
    if let Some(content_doc) = node.get("contentDocument")
        && is_node_or_descendant(content_doc, ancestor_backend_id, target_backend_id)
    {
        return true;
    }
    if let Some(shadows) = node.get("shadowRoots").and_then(Value::as_array) {
        for s in shadows {
            if is_node_or_descendant(s, ancestor_backend_id, target_backend_id) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_sized_and_offscreen_boxes_and_accepts_visible_box() {
        let zero = json!({ "model": { "border": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] } });
        assert!(extract_validated_box_center(&zero, Some((1280.0, 720.0)), "e1").is_err());

        let offscreen =
            json!({ "model": { "border": [10.0, 900.0, 110.0, 900.0, 110.0, 930.0, 10.0, 930.0] } });
        assert!(extract_validated_box_center(&offscreen, Some((1280.0, 720.0)), "e2").is_err());

        let negative =
            json!({ "model": { "border": [-50.0, 10.0, -10.0, 10.0, -10.0, 30.0, -50.0, 30.0] } });
        assert!(extract_validated_box_center(&negative, Some((1280.0, 720.0)), "e3").is_err());

        let visible =
            json!({ "model": { "border": [100.0, 200.0, 200.0, 200.0, 200.0, 240.0, 100.0, 240.0] } });
        assert_eq!(
            extract_validated_box_center(&visible, Some((1280.0, 720.0)), "e4").unwrap(),
            (150.0, 220.0)
        );
    }

    #[test]
    fn detects_covered_vs_descendant_hit_nodes() {
        let doc = json!({
            "backendNodeId": 1,
            "children": [
                {
                    "backendNodeId": 10,
                    "children": [
                        { "backendNodeId": 11 }
                    ]
                },
                { "backendNodeId": 99 }
            ]
        });
        assert!(is_node_or_descendant(&doc, 10, 10));
        assert!(is_node_or_descendant(&doc, 10, 11));
        assert!(!is_node_or_descendant(&doc, 10, 99));
    }

    #[test]
    fn full_page_overlay_blocking_a_button_click_is_not_a_descendant_hit() {
        // Hostile layout: a fixed full-page overlay div sits above the real button.
        // A hit-test at the button center returns the overlay node, which is a
        // sibling (not a descendant) of the button, so the click must be refused.
        let doc = json!({
            "backendNodeId": 1,
            "children": [
                {
                    "backendNodeId": 5,
                    "nodeName": "BUTTON"
                },
                {
                    "backendNodeId": 7,
                    "nodeName": "DIV"
                }
            ]
        });
        let hit_backend_id = 7;
        let target_backend_id = 5;
        let covered = !is_node_or_descendant(&doc, target_backend_id, hit_backend_id);
        assert!(
            covered,
            "overlay hit must not be treated as the target element"
        );

        // A hit on a control inside the target is allowed.
        let doc2 = json!({
            "backendNodeId": 1,
            "children": [
                {
                    "backendNodeId": 5,
                    "children": [{ "backendNodeId": 51 }]
                }
            ]
        });
        assert!(is_node_or_descendant(&doc2, 5, 51));
    }

    #[test]
    fn rejects_non_finite_and_viewport_edge_boxes() {
        let nan = json!({ "model": { "border": [f64::NAN, 0.0, 10.0, f64::INFINITY, 10.0, 20.0, 0.0, 20.0] } });
        assert!(extract_validated_box_center(&nan, Some((1280.0, 720.0)), "e1").is_err());

        // Center exactly on the viewport edge is out of bounds.
        let edge = json!({ "model": { "border": [1280.0, 100.0, 1300.0, 100.0, 1300.0, 120.0, 1280.0, 120.0] } });
        assert!(extract_validated_box_center(&edge, Some((1280.0, 720.0)), "e2").is_err());

        // No viewport metrics: fall back to negative/zero checks only.
        let no_vp = json!({ "model": { "border": [100.0, 100.0, 200.0, 100.0, 200.0, 200.0, 100.0, 200.0] } });
        assert_eq!(extract_validated_box_center(&no_vp, None, "e3").unwrap(), (150.0, 150.0));
    }
}
