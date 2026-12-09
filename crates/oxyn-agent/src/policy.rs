use std::collections::HashSet;

use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionDecision {
    Allow,
    RequireConfirmation(String),
    Deny(String),
}

#[derive(Debug, Clone, Default)]
pub struct DomainPolicy {
    allowed: HashSet<String>,
    denied: HashSet<String>,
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
        if self.denied.contains(&domain) {
            return PermissionDecision::Deny(format!(
                "Domain '{domain}' is on the user's agent deny list"
            ));
        }
        if self.allowed.contains(&domain) {
            return PermissionDecision::Allow;
        }
        PermissionDecision::RequireConfirmation(format!(
            "Allow AI agent to navigate to new domain '{domain}'?\n\nURL: {raw_url}"
        ))
    }
}

/// Checks whether typing into an element requires explicit user confirmation.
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
    None
}

/// Checks whether clicking an element looks like a login, checkout, or download action.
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

pub fn normalize_domain(domain: &str) -> String {
    domain.trim().trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn detects_sensitive_inputs_and_clicks() {
        assert!(
            classify_sensitive_input("input", "password", "", "pw", "", "Password").is_some()
        );
        assert!(
            classify_sensitive_input("input", "text", "cc-number", "card", "", "Card").is_some()
        );
        assert!(
            classify_sensitive_input("input", "text", "", "q", "search", "Search Wikipedia")
                .is_none()
        );

        assert!(
            classify_sensitive_click("button", "button", "Pay Now", "", "https://shop.example")
                .is_some()
        );
        assert!(
            classify_sensitive_click(
                "button",
                "button",
                "Sign in",
                "",
                "https://example.com/login"
            )
            .is_some()
        );
        assert!(
            classify_sensitive_click(
                "a",
                "link",
                "Download installer",
                "https://example.com/app.exe",
                "https://example.com"
            )
            .is_some()
        );
        assert!(
            classify_sensitive_click(
                "a",
                "link",
                "Mozilla Public License",
                "/wiki/Mozilla_Public_License",
                "https://en.wikipedia.org/wiki/Rust"
            )
            .is_none()
        );
    }
}
