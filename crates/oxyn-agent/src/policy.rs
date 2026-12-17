use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use url::Url;

use crate::bridge::ElementMetadata;

pub const DEFAULT_ALLOW_ONCE_TTL_SECS: u64 = 60;

pub const BLOCKED_AGENT_DOWNLOAD_EXTENSIONS: &[&str] = &[
    ".exe", ".msi", ".bat", ".cmd", ".ps1", ".scr", ".dll", ".jar",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionDecision {
    Allow,
    RequireConfirmation(String),
    Deny(String),
}

#[derive(Debug, Clone)]
pub struct DomainPolicy {
    allowed: HashSet<String>,
    denied: HashSet<String>,
    allow_once_ttl: Duration,
    allow_once_grants: HashMap<String, Instant>,
}

impl Default for DomainPolicy {
    fn default() -> Self {
        Self {
            allowed: HashSet::new(),
            denied: HashSet::new(),
            allow_once_ttl: Duration::from_secs(DEFAULT_ALLOW_ONCE_TTL_SECS),
            allow_once_grants: HashMap::new(),
        }
    }
}

/// Returns true if a URL is forbidden for agent interaction.
///
/// Agents are restricted to normal http/https web pages. They must NEVER navigate to,
/// inspect, click, or type into internal `oxyn://` pages, `javascript:`/`data:` pseudo-URLs,
/// or local `file://` resources.
pub fn is_forbidden_agent_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    !lower.starts_with("http://") && !lower.starts_with("https://")
}

impl DomainPolicy {
    pub fn new<I1, I2, S1, S2>(allowed: I1, denied: I2) -> Self
    where
        I1: IntoIterator<Item = S1>,
        I2: IntoIterator<Item = S2>,
        S1: AsRef<str>,
        S2: AsRef<str>,
    {
        let mut policy = Self::default();
        for d in allowed {
            let n = normalize_domain(d.as_ref());
            if !n.is_empty() {
                policy.allowed.insert(n);
            }
        }
        for d in denied {
            let n = normalize_domain(d.as_ref());
            if !n.is_empty() {
                policy.denied.insert(n);
            }
        }
        policy
    }

    pub fn allow_domain(&mut self, domain: &str) {
        let n = normalize_domain(domain);
        if !n.is_empty() {
            self.denied.remove(&n);
            self.allowed.insert(n);
        }
    }

    pub fn deny_domain(&mut self, domain: &str) {
        let n = normalize_domain(domain);
        if !n.is_empty() {
            self.allowed.remove(&n);
            self.denied.insert(n);
        }
    }

    pub fn remove_allowed_domain(&mut self, domain: &str) {
        let n = normalize_domain(domain);
        self.allowed.remove(&n);
    }

    pub fn is_domain_trusted(&self, domain: &str) -> bool {
        let n = normalize_domain(domain);
        !n.is_empty()
            && domain_in_list(&self.allowed, &n)
            // An explicit deny always wins, even when a broader parent is trusted.
            && !domain_in_list(&self.denied, &n)
    }

    pub fn is_domain_denied(&self, domain: &str) -> bool {
        let n = normalize_domain(domain);
        !n.is_empty() && domain_in_list(&self.denied, &n)
    }

    pub fn allowed_domains(&self) -> Vec<String> {
        let mut out: Vec<String> = self.allowed.iter().cloned().collect();
        out.sort();
        out
    }

    pub fn denied_domains(&self) -> Vec<String> {
        let mut out: Vec<String> = self.denied.iter().cloned().collect();
        out.sort();
        out
    }

    pub fn set_allow_once_ttl(&mut self, ttl: Duration) {
        self.allow_once_ttl = ttl;
    }

    pub fn allow_once_ttl(&self) -> Duration {
        self.allow_once_ttl
    }

    /// Records a short-lived, action-scoped "Allow once" grant without touching the persistent allow list.
    pub fn grant_allow_once(&mut self, action_key: impl Into<String>, now: Instant) {
        self.purge_expired_allow_once(now);
        if self.allow_once_ttl.is_zero() {
            return;
        }
        let expires_at = now + self.allow_once_ttl;
        self.allow_once_grants.insert(action_key.into(), expires_at);
    }

    /// Returns true if a non-expired "Allow once" grant exists for this exact action.
    ///
    /// The grant is consumed on success, so one user consent authorizes at most
    /// one action (plus one retry) instead of every identical action within the TTL.
    pub fn take_allow_once(&mut self, action_key: &str, now: Instant) -> bool {
        self.purge_expired_allow_once(now);
        self.allow_once_grants
            .remove(action_key)
            .is_some_and(|exp| now < exp)
    }

    pub fn purge_expired_allow_once(&mut self, now: Instant) {
        self.allow_once_grants.retain(|_, exp| now < *exp);
    }

    pub fn evaluate_navigation(&self, raw_url: &str) -> PermissionDecision {
        let Ok(parsed) = Url::parse(raw_url) else {
            return PermissionDecision::Deny("Invalid URL".to_string());
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return PermissionDecision::Deny(format!(
                "Disallowed URL scheme '{}': agents may only navigate to http/https URLs",
                parsed.scheme()
            ));
        }
        let Some(host) = parsed.host_str() else {
            return PermissionDecision::Deny("URL is missing a host".to_string());
        };
        let domain = normalize_domain(host);
        if self.is_domain_denied(&domain) {
            return PermissionDecision::Deny(format!(
                "Domain '{domain}' is on the user's agent deny list"
            ));
        }
        if self.is_domain_trusted(&domain) {
            return PermissionDecision::Allow;
        }
        PermissionDecision::RequireConfirmation(format!(
            "Allow AI agent to navigate to new domain '{domain}'?\n\nURL: {raw_url}"
        ))
    }

    /// Conservative click policy:
    /// - Any download, form submission, or button/control that can submit a form ALWAYS requires confirmation.
    /// - On an untrusted domain, any click requires confirmation.
    /// - On a user-trusted domain, only simple navigation links (`<a>` with `href`, not inside a form, not sensitive) proceed without prompt.
    pub fn evaluate_click(&self, meta: &ElementMetadata) -> PermissionDecision {
        if is_forbidden_agent_url(&meta.page_url) {
            return PermissionDecision::Deny(format!(
                "Target page '{}' is not an http/https page; agents may not interact with internal pages",
                meta.page_url
            ));
        }
        let domain = extract_domain_from_url(&meta.page_url);
        if self.is_domain_denied(&domain) {
            return PermissionDecision::Deny(format!(
                "Domain '{domain}' is on the user's agent deny list"
            ));
        }

        if let Some(reason) = classify_sensitive_click(
            &meta.tag,
            &meta.role,
            &meta.label,
            &meta.href,
            &meta.page_url,
        ) {
            return PermissionDecision::RequireConfirmation(format!(
                "Sensitive click ({reason}) on '{domain}': {}",
                meta.label
            ));
        }

        if meta.inside_form || meta.can_submit_form {
            return PermissionDecision::RequireConfirmation(format!(
                "Form or button action ('{}' <{}>) on '{domain}'",
                meta.label, meta.tag
            ));
        }

        let is_button_like = matches!(meta.tag.as_str(), "button" | "input" | "select")
            || matches!(meta.role.as_str(), "button" | "menuitem" | "switch" | "checkbox" | "radio");
        if is_button_like {
            return PermissionDecision::RequireConfirmation(format!(
                "Interactive control click ('{}' <{}>) on '{domain}'",
                meta.label, meta.tag
            ));
        }

        if !self.is_domain_trusted(&domain) {
            return PermissionDecision::RequireConfirmation(format!(
                "Click on untrusted domain '{domain}': '{}'",
                meta.label
            ));
        }

        let href_trimmed = meta.href.trim();
        let href_lower = href_trimmed.to_ascii_lowercase();
        if href_lower.starts_with("javascript:") || href_lower.starts_with("data:") {
            return PermissionDecision::RequireConfirmation(format!(
                "Script/data link click ('{}') on '{domain}'",
                meta.label
            ));
        }
        // Any non-http(s) target scheme (file:, oxyn:, about:, blob:, ...) is never a
        // plain navigation the agent may follow on its own.
        if !href_trimmed.is_empty()
            && !href_lower.starts_with("http://")
            && !href_lower.starts_with("https://")
            && !href_trimmed.starts_with("//")
            && !href_trimmed.starts_with('/')
            && !href_trimmed.starts_with('#')
            && !href_trimmed.starts_with('?')
        {
            return PermissionDecision::RequireConfirmation(format!(
                "Non-web link scheme in click ('{}') on '{domain}'",
                meta.label
            ));
        }

        let target_domain = if href_lower.starts_with("http://") || href_lower.starts_with("https://")
        {
            Some(extract_domain_from_url(href_trimmed))
        } else {
            href_trimmed.strip_prefix("//").map(|rest| extract_domain_from_url(&format!("https://{rest}")))
        };
        if let Some(ref td) = target_domain
            && !td.is_empty()
        {
            if self.is_domain_denied(td) {
                return PermissionDecision::Deny(format!(
                    "Link target domain '{td}' is on the user's agent deny list"
                ));
            }
            if td != &domain && !self.is_domain_trusted(td) {
                return PermissionDecision::RequireConfirmation(format!(
                    "Click navigates to untrusted domain '{td}': '{}'",
                    meta.label
                ));
            }
        }

        let is_simple_link =
            (meta.tag == "a" || meta.role == "link") && !href_trimmed.is_empty();
        if is_simple_link {
            PermissionDecision::Allow
        } else {
            PermissionDecision::RequireConfirmation(format!(
                "Non-link click (<{}> '{}') on '{domain}'",
                meta.tag, meta.label
            ))
        }
    }

    /// Conservative text-input policy:
    /// - Password, email, payment, OTP, or address-like fields ALWAYS require confirmation.
    /// - Any text input on a domain not yet trusted ALWAYS requires confirmation.
    /// - Only non-sensitive fields (e.g. search) on user-trusted domains proceed without prompt.
    pub fn evaluate_type(&self, meta: &ElementMetadata) -> PermissionDecision {
        if is_forbidden_agent_url(&meta.page_url) {
            return PermissionDecision::Deny(format!(
                "Target page '{}' is not an http/https page; agents may not interact with internal pages",
                meta.page_url
            ));
        }
        let domain = extract_domain_from_url(&meta.page_url);
        if self.is_domain_denied(&domain) {
            return PermissionDecision::Deny(format!(
                "Domain '{domain}' is on the user's agent deny list"
            ));
        }

        if let Some(reason) = classify_sensitive_input(
            &meta.tag,
            &meta.input_type,
            &meta.autocomplete,
            &meta.name,
            &meta.id,
            &meta.label,
        ) {
            return PermissionDecision::RequireConfirmation(format!(
                "Sensitive field input ({reason}) on '{domain}' (type='{}', label='{}')",
                meta.input_type, meta.label
            ));
        }

        if !self.is_domain_trusted(&domain) {
            return PermissionDecision::RequireConfirmation(format!(
                "Text input on untrusted domain '{domain}' (field='{}')",
                meta.label
            ));
        }

        PermissionDecision::Allow
    }
}

/// Heuristic extra layer for sensitive input fields (password, email, payment, address, OTP).
pub fn classify_sensitive_input(
    tag: &str,
    input_type: &str,
    autocomplete: &str,
    name: &str,
    id: &str,
    label: &str,
) -> Option<&'static str> {
    let t = input_type.trim().to_ascii_lowercase();
    if t == "password" {
        return Some("password field");
    }
    if t == "email" || t == "tel" {
        return Some("email/phone field");
    }

    let ac = autocomplete.trim().to_ascii_lowercase();
    if ac.contains("current-password")
        || ac.contains("new-password")
        || ac.contains("one-time-code")
    {
        return Some("password/OTP field");
    }
    if ac.contains("cc-") {
        return Some("payment card field");
    }
    if ac.contains("email") {
        return Some("email field");
    }
    if ac.contains("street-address")
        || ac.contains("address-line")
        || ac.contains("postal-code")
        || ac.contains("country")
        || ac.contains("tel")
    {
        return Some("address/contact field");
    }

    let combined = format!(
        "{} {} {} {}",
        tag.to_ascii_lowercase(),
        name.to_ascii_lowercase(),
        id.to_ascii_lowercase(),
        label.to_ascii_lowercase()
    );
    for kw in ["password", "passwd", "passcode", "otp", "2fa"] {
        if combined.contains(kw) {
            return Some("password/authentication field");
        }
    }
    for kw in ["email", "e-mail"] {
        if combined.contains(kw) {
            return Some("email field");
        }
    }
    for kw in [
        "credit",
        "cardnumber",
        "card-number",
        "card_number",
        "cvv",
        "cvc",
        "security-code",
        "payment",
        "iban",
        "routing",
    ] {
        if combined.contains(kw) {
            return Some("payment/billing field");
        }
    }
    for kw in [
        "address",
        "street",
        "postal",
        "zipcode",
        "zip_code",
        "billing",
        "shipping",
        "phone",
    ] {
        if combined.contains(kw) {
            return Some("address/contact field");
        }
    }
    None
}

/// Heuristic extra layer for sensitive click targets (downloads, payment, auth).
pub fn classify_sensitive_click(
    tag: &str,
    role: &str,
    text: &str,
    href: &str,
    page_url: &str,
) -> Option<&'static str> {
    let label = text.trim().to_ascii_lowercase();
    let href_lower = href.trim().to_ascii_lowercase();
    let url_lower = page_url.trim().to_ascii_lowercase();

    if href_lower.ends_with(".exe")
        || href_lower.ends_with(".msi")
        || href_lower.ends_with(".bat")
        || href_lower.ends_with(".cmd")
        || href_lower.ends_with(".ps1")
        || href_lower.ends_with(".scr")
        || href_lower.ends_with(".dll")
        || href_lower.ends_with(".jar")
        || href_lower.ends_with(".zip")
        || href_lower.ends_with(".dmg")
        || label.contains("download")
    {
        return Some("file download");
    }

    let is_action = matches!(tag.to_ascii_lowercase().as_str(), "button" | "input" | "a")
        || matches!(role.to_ascii_lowercase().as_str(), "button" | "link");
    if !is_action {
        return None;
    }

    for kw in [
        "pay now",
        "place order",
        "complete purchase",
        "checkout",
        "buy now",
        "confirm payment",
    ] {
        if label.contains(kw) {
            return Some("checkout/payment submission");
        }
    }

    let on_auth_or_pay_page = url_lower.contains("login")
        || url_lower.contains("signin")
        || url_lower.contains("sign-in")
        || url_lower.contains("checkout")
        || url_lower.contains("payment");

    if on_auth_or_pay_page
        && (label.contains("sign in")
            || label.contains("log in")
            || label.contains("login")
            || label.contains("submit")
            || label.contains("continue"))
    {
        return Some("login/checkout form submission");
    }

    None
}

pub fn extract_domain_from_url(raw_url: &str) -> String {
    Url::parse(raw_url)
        .ok()
        .and_then(|u| u.host_str().map(normalize_domain))
        .unwrap_or_default()
}

/// Returns the matched blocked extension if an agent-triggered download targets an
/// executable or installer file type (by suggested filename or URL path).
pub fn is_blocked_agent_download(file_name: &str, url: &str) -> Option<&'static str> {
    let clean_name = file_name
        .trim()
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace())
        .to_ascii_lowercase();
    for ext in BLOCKED_AGENT_DOWNLOAD_EXTENSIONS {
        if clean_name.ends_with(ext) {
            return Some(ext);
        }
    }
    if let Ok(parsed) = Url::parse(url) {
        let path_lower = parsed
            .path()
            .trim_end_matches(|c: char| c == '.' || c.is_whitespace())
            .to_ascii_lowercase();
        for ext in BLOCKED_AGENT_DOWNLOAD_EXTENSIONS {
            if path_lower.ends_with(ext) {
                return Some(ext);
            }
        }
    }
    None
}

pub fn format_download_size(total_bytes: i64) -> String {
    if total_bytes <= 0 {
        return "unknown".to_string();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = total_bytes as f64;
    if b >= GB {
        format!("{:.2} GB ({total_bytes} bytes)", b / GB)
    } else if b >= MB {
        format!("{:.2} MB ({total_bytes} bytes)", b / MB)
    } else if b >= KB {
        format!("{:.1} KB ({total_bytes} bytes)", b / KB)
    } else {
        format!("{total_bytes} bytes")
    }
}

pub fn normalize_domain(domain: &str) -> String {
    domain.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// Matches a normalized host against a domain list, treating entries as covering
/// their subdomains (`example.com` matches `login.example.com`, never `notexample.com`).
fn domain_in_list(list: &HashSet<String>, domain: &str) -> bool {
    list.iter()
        .any(|d| domain == d || domain.ends_with(&format!(".{d}")))
}

/// Sanitizes untrusted page text before it is embedded in a native confirmation dialog.
///
/// A hostile page can put anything in element labels; the dialog must stay a single,
/// bounded, single-spaced string so the label cannot forge dialog chrome or fake
/// instructions to the user.
pub fn sanitize_dialog_text(s: &str) -> String {
    let collapsed: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = collapsed.split_whitespace().collect();
    let joined = words.join(" ");
    joined.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elem(
        tag: &str,
        role: &str,
        label: &str,
        href: &str,
        page_url: &str,
        inside_form: bool,
        can_submit_form: bool,
    ) -> ElementMetadata {
        ElementMetadata {
            tag: tag.into(),
            role: role.into(),
            input_type: String::new(),
            autocomplete: String::new(),
            name: String::new(),
            id: String::new(),
            label: label.into(),
            href: href.into(),
            page_url: page_url.into(),
            inside_form,
            can_submit_form,
        }
    }

    #[test]
    fn domain_policy_enforces_allow_deny_and_schemes() {
        let policy = DomainPolicy::new(["en.wikipedia.org"], ["bank.example.com"]);

        assert_eq!(
            policy.evaluate_navigation("https://en.wikipedia.org/wiki/Rust"),
            PermissionDecision::Allow
        );
        assert!(matches!(
            policy.evaluate_navigation("https://bank.example.com/login"),
            PermissionDecision::Deny(_)
        ));
        assert!(matches!(
            policy.evaluate_navigation("https://newsite.example.org/"),
            PermissionDecision::RequireConfirmation(_)
        ));
        assert!(matches!(
            policy.evaluate_navigation("file:///C:/Windows/win.ini"),
            PermissionDecision::Deny(_)
        ));
        assert!(matches!(
            policy.evaluate_navigation("javascript:alert(1)"),
            PermissionDecision::Deny(_)
        ));
    }

    #[test]
    fn is_forbidden_agent_url_blocks_internal_and_pseudo_schemes() {
        for ok in [
            "https://a.example/x",
            "http://a.example",
            " HTTPS://A.example ",
        ] {
            assert!(!is_forbidden_agent_url(ok), "should allow {ok}");
        }
        for bad in [
            "oxyn://bookmarks",
            "oxyn://settings",
            "javascript:alert(1)",
            "data:text/html,hi",
            "file:///C:/Windows",
        ] {
            assert!(is_forbidden_agent_url(bad), "should forbid {bad}");
        }
        assert!(!is_forbidden_agent_url(""));
    }

    #[test]
    fn click_and_type_refuse_to_act_on_internal_pages() {
        let policy = DomainPolicy::new(["trusted.example"], Vec::<String>::new());
        let internal = elem(
            "button",
            "button",
            "Clear",
            "",
            "oxyn://settings",
            true,
            false,
        );
        assert!(matches!(
            policy.evaluate_click(&internal),
            PermissionDecision::Deny(_)
        ));
        assert!(matches!(
            policy.evaluate_type(&internal),
            PermissionDecision::Deny(_)
        ));
    }

    #[test]
    fn conservative_click_policy_table() {
        let policy = DomainPolicy::new(["trusted.example"], ["blocked.example"]);

        let cases = [
            // Simple link on trusted domain -> Allow
            (
                elem("a", "link", "Read article", "/wiki/Rust", "https://trusted.example/home", false, false),
                true, // expect Allow
            ),
            // Simple link on untrusted domain -> RequireConfirmation
            (
                elem("a", "link", "Read article", "/wiki/Rust", "https://new.example/home", false, false),
                false,
            ),
            // Neutral buttons inside forms on trusted domain -> RequireConfirmation
            (
                elem("button", "button", "Confirm", "", "https://trusted.example/app", true, true),
                false,
            ),
            (
                elem("button", "button", "Continue", "", "https://trusted.example/app", true, true),
                false,
            ),
            (
                elem("button", "button", "OK", "", "https://trusted.example/app", true, true),
                false,
            ),
            (
                elem("button", "button", "Place order", "", "https://trusted.example/app", true, true),
                false,
            ),
            // Link inside a form -> RequireConfirmation
            (
                elem("a", "link", "Submit", "/go", "https://trusted.example/app", true, false),
                false,
            ),
            // Standalone button outside form on trusted domain -> RequireConfirmation
            (
                elem("button", "button", "Apply", "", "https://trusted.example/app", false, true),
                false,
            ),
            // Cross-domain link from trusted to untrusted -> RequireConfirmation
            (
                elem("a", "link", "External", "https://other.example/page", "https://trusted.example/home", false, false),
                false,
            ),
            // javascript: link on trusted domain -> RequireConfirmation
            (
                elem("a", "link", "Action", "javascript:submitForm()", "https://trusted.example/home", false, false),
                false,
            ),
        ];

        for (meta, expect_allow) in cases {
            let decision = policy.evaluate_click(&meta);
            if expect_allow {
                assert_eq!(decision, PermissionDecision::Allow, "expected Allow for {:?}", meta.label);
            } else {
                assert!(
                    matches!(decision, PermissionDecision::RequireConfirmation(_)),
                    "expected RequireConfirmation for {:?}, got {:?}",
                    meta.label,
                    decision
                );
            }
        }
    }

    #[test]
    fn conservative_type_policy_table() {
        let policy = DomainPolicy::new(["trusted.example"], ["blocked.example"]);

        let mut search = elem("input", "textbox", "Search", "", "https://trusted.example/", true, false);
        search.name = "q".into();
        assert_eq!(policy.evaluate_type(&search), PermissionDecision::Allow);

        // Normal field on untrusted domain prompts
        let mut untrusted_search = search.clone();
        untrusted_search.page_url = "https://untrusted.example/".into();
        assert!(matches!(
            policy.evaluate_type(&untrusted_search),
            PermissionDecision::RequireConfirmation(_)
        ));

        // Password, email, payment, and address fields ALWAYS prompt even on trusted domain
        let mut pw = search.clone();
        pw.input_type = "password".into();
        assert!(matches!(
            policy.evaluate_type(&pw),
            PermissionDecision::RequireConfirmation(_)
        ));

        let mut email = search.clone();
        email.input_type = "email".into();
        email.label = "Work email".into();
        assert!(matches!(
            policy.evaluate_type(&email),
            PermissionDecision::RequireConfirmation(_)
        ));

        let mut addr = search.clone();
        addr.autocomplete = "street-address".into();
        assert!(matches!(
            policy.evaluate_type(&addr),
            PermissionDecision::RequireConfirmation(_)
        ));

        let mut card = search.clone();
        card.autocomplete = "cc-number".into();
        assert!(matches!(
            policy.evaluate_type(&card),
            PermissionDecision::RequireConfirmation(_)
        ));
    }

    #[test]
    fn allow_once_is_action_scoped_expires_and_never_modifies_allow_list() {
        let mut policy = DomainPolicy::new(Vec::<&str>::new(), Vec::<&str>::new());
        policy.set_allow_once_ttl(Duration::from_secs(60));

        let t0 = Instant::now();
        let action_a = "click:shop.example:e5:button:Confirm";
        let action_b = "click:shop.example:e6:button:Place order";

        policy.grant_allow_once(action_a, t0);

        assert!(policy.allowed_domains().is_empty());
        assert!(!policy.is_domain_trusted("shop.example"));
        assert!(policy.take_allow_once(action_a, t0 + Duration::from_secs(30)));
        // Grant is consumed: a second identical action must prompt again.
        assert!(!policy.take_allow_once(action_a, t0 + Duration::from_secs(31)));
        assert!(!policy.take_allow_once(action_b, t0 + Duration::from_secs(32)));
        assert!(!policy.take_allow_once(action_a, t0 + Duration::from_secs(61)));
    }

    #[test]
    fn deny_list_covers_subdomains_and_does_not_match_siblings() {
        let policy =
            DomainPolicy::new(Vec::<&str>::new(), ["shop.example", "evil.com"]);
        assert!(policy.is_domain_denied("shop.example"));
        assert!(policy.is_domain_denied("checkout.shop.example"));
        assert!(policy.is_domain_denied("a.b.shop.example"));
        assert!(!policy.is_domain_denied("notshop.example"));
        assert!(!policy.is_domain_denied("shop.examplex.com"));
        assert_eq!(
            policy.evaluate_navigation("https://pay.shop.example/checkout"),
            PermissionDecision::Deny(
                "Domain 'pay.shop.example' is on the user's agent deny list".to_string()
            )
        );
        // Trusting a parent domain covers its subdomains.
        let mut policy = DomainPolicy::new(["shop.example"], Vec::<&str>::new());
        assert!(policy.is_domain_trusted("www.shop.example"));
        assert!(!policy.is_domain_trusted("notshop.example"));
        policy.deny_domain("www.shop.example");
        assert!(!policy.is_domain_trusted("www.shop.example"));
        assert!(policy.is_domain_trusted("api.shop.example"));
    }

    #[test]
    fn click_on_pseudo_and_local_href_schemes_never_passes_silently() {
        let policy = DomainPolicy::new(["trusted.example"], Vec::<String>::new());
        for href in [
            "file:///C:/Windows/win.ini",
            "oxyn://settings",
            "about:blank",
            "blob:https://trusted.example/abc",
        ] {
            let m = elem("a", "link", "Weird link", href, "https://trusted.example/", false, false);
            assert!(
                matches!(policy.evaluate_click(&m), PermissionDecision::RequireConfirmation(_)),
                "href {href} must not click silently"
            );
        }
        // Plain in-page relative links stay silent.
        let rel = elem("a", "link", "Docs", "/docs", "https://trusted.example/", false, false);
        assert_eq!(policy.evaluate_click(&rel), PermissionDecision::Allow);
    }

    #[test]
    fn sanitize_dialog_text_flattens_hostile_labels() {
        let hostile = "Allow\nalways\u{0a}\u{0007}\u{001b}[31mfake system message\u{001b}[0m\nand a very long line";
        let out = sanitize_dialog_text(hostile);
        assert!(!out.contains('\n') && !out.contains('\u{0007}'), "control chars survived: {out:?}");
        assert!(out.chars().count() <= 300, "label exceeded dialog cap: {out:?}");
        let long = format!("x{}", "a".repeat(500));
        assert_eq!(sanitize_dialog_text(&long).chars().count(), 300);
        assert_eq!(sanitize_dialog_text("  a   b  "), "a b");
    }

    #[test]
    fn blocks_executable_agent_downloads_and_allows_non_executables() {
        for ext in BLOCKED_AGENT_DOWNLOAD_EXTENSIONS {
            let fname = format!("installer{ext}");
            assert_eq!(
                is_blocked_agent_download(&fname, "https://files.example/dl"),
                Some(*ext),
                "expected {fname} to be blocked"
            );
            let upper = format!("SETUP{}", ext.to_ascii_uppercase());
            assert_eq!(
                is_blocked_agent_download(&upper, "https://files.example/dl"),
                Some(*ext),
                "expected {upper} to be blocked"
            );
            let url = format!("https://files.example/releases/payload{ext}?v=1");
            assert_eq!(
                is_blocked_agent_download("download", &url),
                Some(*ext),
                "expected URL {url} to be blocked"
            );
        }

        assert_eq!(
            is_blocked_agent_download("report.pdf", "https://files.example/report.pdf"),
            None
        );
        assert_eq!(
            is_blocked_agent_download("data.csv", "https://files.example/export?id=42"),
            None
        );
        assert_eq!(format_download_size(-1), "unknown");
        assert_eq!(format_download_size(0), "unknown");
        assert_eq!(format_download_size(512), "512 bytes");
        assert!(format_download_size(2 * 1024 * 1024).starts_with("2.00 MB"));
    }
}
