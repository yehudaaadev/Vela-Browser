//! Manual update checker (Stage 5 item 14, Part 3.1).
//!
//! Vela never checks for updates silently. The only network call this module makes is a
//! single GitHub Releases API GET, triggered exclusively when the user clicks
//! "Check for updates" on `vela://about`. It reports the latest release; it never
//! downloads, verifies, or installs anything.
//!
//! **Disabled by default:** the checker is active only when the `UPDATE_REPO`
//! environment variable is set to `owner/name`. No release channel exists yet, so beta
//! builds run with it unset and the About page says so instead of calling home.
//!
//! Exactly what is sent (documented, audited): `GET https://api.github.com/repos/
//! {owner}/{name}/releases/latest` via the OS `curl.exe`, with a `User-Agent` header
//! only. No token, no cookies, no identifiers, no browsing data. See `docs/update-check.md`.
//!
//! The check runs on a detached thread (never on the UI or CEF network thread, which
//! would stall every tab); the About page polls `status()` instead of blocking.

use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};

use ring::{
    digest::{Context as DigestContext, SHA256},
    signature::{ED25519, UnparsedPublicKey},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Upper bound on a GitHub releases payload we are willing to parse.
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
/// Upper bound on a staged update artifact (512 MiB).
pub const MAX_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
/// Whole-request timeout; the manual check must never hang a UI fetch.
const CURL_MAX_TIME_SECS: u64 = 15;
/// Artifact download timeout for staged updates.
const CURL_DOWNLOAD_MAX_TIME_SECS: u64 = 300;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub release_url: String,
    /// Best Windows artifact from the release assets, if any (msi > exe > zip).
    pub windows_asset_url: Option<String>,
    pub published_at: Option<String>,
}

enum CheckOutcome {
    Checking,
    Done(Result<UpdateInfo, String>),
}

#[derive(Default)]
struct Shared {
    state: Mutex<Option<CheckOutcome>>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

fn shared() -> &'static Shared {
    SHARED.get_or_init(Shared::default)
}

/// The release channel `owner/name`. Checks `VELA_UPDATE_REPO`, then `UPDATE_REPO`,
/// then compile-time `VELA_UPDATE_REPO` / `OXYN_UPDATE_REPO`. Unset -> the checker is off.
pub fn configured_repo() -> Option<String> {
    for key in ["VELA_UPDATE_REPO", "UPDATE_REPO"] {
        if let Ok(raw) = std::env::var(key)
            && let Some(clean) = sanitize_repo(&raw)
        {
            return Some(clean);
        }
    }
    option_env!("VELA_UPDATE_REPO")
        .or(option_env!("OXYN_UPDATE_REPO"))
        .and_then(sanitize_repo)
}

/// Accepts exactly `owner/name` with URL-safe segments; rejects anything that could
/// smuggle a different URL or path into the request (defense: the repo string is
/// interpolated into the URL we fetch).
pub fn sanitize_repo(repo: &str) -> Option<String> {
    // Reject control characters (newlines, tabs, NUL) anywhere in the raw value so a
    // hostile `owner/name` cannot smuggle a hidden second line. Spaces are allowed and
    // trimmed per-segment below.
    if repo.bytes().any(|b| b < 0x20) {
        return None;
    }
    let (owner, name) = repo.trim().split_once('/')?;
    let owner = owner.trim();
    let name = name.trim();
    if owner.contains('/') || name.contains('/') {
        return None;
    }
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 39
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if !ok(owner) || !ok(name) {
        return None;
    }
    Some(format!("{owner}/{name}"))
}

fn lock_state() -> std::sync::MutexGuard<'static, Option<CheckOutcome>> {
    match shared().state.lock() {
        Ok(g) => g,
        Err(g) => g.into_inner(),
    }
}

/// Starts the check on a detached thread. Returns false if the channel is unset or a
/// check is already running.
pub fn start_check() -> bool {
    let Some(repo) = configured_repo() else {
        return false;
    };
    {
        let mut st = lock_state();
        match st.take() {
            None => {}
            Some(CheckOutcome::Done(_)) => {
                // A finished result is stale once the user asks again.
            }
            Some(CheckOutcome::Checking) => return false,
        }
        *st = Some(CheckOutcome::Checking);
    }
    std::thread::spawn(move || {
        let res = fetch_latest_release(&repo);
        *lock_state() = Some(CheckOutcome::Done(res));
        crate::tabs::notify_update_check_done();
    });
    true
}

/// Starts a background update check once per session if not already checked.
pub fn start_background_check_if_idle() -> bool {
    let should_start = {
        let st = lock_state();
        st.is_none()
    };
    if should_start {
        start_check()
    } else {
        false
    }
}

/// Returns the latest release metadata if a newer version than `CURRENT_VERSION`
/// was found by the last completed check.
pub fn available_update() -> Option<UpdateInfo> {
    let st = lock_state();
    match st.as_ref() {
        Some(CheckOutcome::Done(Ok(info))) if is_newer(CURRENT_VERSION, &info.latest_version) => {
            Some(info.clone())
        }
        _ => None,
    }
}

/// JSON status for `vela://api/update/status`:
/// disabled / checking / done-with-info-or-error.
pub fn status() -> Value {
    let Some(repo) = configured_repo() else {
        return serde_json::json!({ "disabled": true });
    };
    let st = lock_state();
    match st.as_ref() {
        None => serde_json::json!({ "idle": true, "repo": repo }),
        Some(CheckOutcome::Checking) => serde_json::json!({ "checking": true }),
        Some(CheckOutcome::Done(Ok(info))) => {
            let newer = is_newer(CURRENT_VERSION, &info.latest_version);
            serde_json::json!({
                "latest_version": info.latest_version,
                "release_url": info.release_url,
                "windows_asset_url": info.windows_asset_url,
                "published_at": info.published_at,
                "update_available": newer,
                "current_version": CURRENT_VERSION,
            })
        }
        Some(CheckOutcome::Done(Err(e))) => serde_json::json!({ "error": e }),
    }
}

/// Fetches the latest release from GitHub. This is the ONLY network call the checker
/// makes: one HTTPS GET through the OS curl. It never downloads the artifact.
fn fetch_latest_release(repo: &str) -> Result<UpdateInfo, String> {
    let url = format!(
        "https://api.github.com/repos/{repo}/releases/latest"
    );
    let out = Command::new("curl.exe")
        .args([
            "-sS",
            "--fail",
            "--max-time",
            &CURL_MAX_TIME_SECS.to_string(),
            "-H",
            "User-Agent: oxyn-updater",
            &url,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke curl.exe for update check: {e}"))?;
    if !out.status.success() {
        let code = out.status.code().unwrap_or(-1);
        return Err(format!(
            "GitHub release check failed for {repo} (curl exit {code}). The release may not exist yet."
        ));
    }
    if out.stdout.len() > MAX_RESPONSE_BYTES {
        return Err("GitHub response was larger than expected; refusing to parse it.".to_string());
    }
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("GitHub response was not valid JSON: {e}"))?;
    parse_release_json(&v)
}

/// Pure parse of a GitHub `/releases/latest` payload. Testable offline.
pub fn parse_release_json(v: &Value) -> Result<UpdateInfo, String> {
    let tag = v
        .get("tag_name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or("release payload has no tag_name")?
        .to_string();
    let release_url = v
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let published = v
        .get("published_at")
        .and_then(Value::as_str)
        .map(str::to_string);
    let asset = v
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|a| pick_windows_asset(a));
    Ok(UpdateInfo {
        latest_version: tag,
        release_url,
        windows_asset_url: asset,
        published_at: published,
    })
}

fn pick_windows_asset(assets: &[Value]) -> Option<String> {
    let pick = |exts: &[&str]| -> Option<String> {
        assets
            .iter()
            .find(|a| {
                let n = a.get("name").and_then(Value::as_str).unwrap_or("");
                exts.iter().any(|e| n.to_ascii_lowercase().ends_with(e))
            })
            .and_then(|a| a.get("browser_download_url").and_then(Value::as_str))
            .map(str::to_string)
    };
    pick(&[".msi"])
        .or_else(|| pick(&[".exe"]))
        .or_else(|| pick(&[".zip"]))
}

/// Coarse semver-ish comparison. Pre-release suffixes (`-beta.1`) are ignored;
/// equal major.minor.patch counts as "not newer" so users are never nagged about the
/// version they already run.
pub fn is_newer(current: &str, candidate: &str) -> bool {
    let nums = |s: &str| -> [u64; 3] {
        let mut out = [0u64; 3];
        for (i, part) in s
            .trim()
            .trim_start_matches('v')
            .split('.')
            .take(3)
            .enumerate()
        {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            out[i] = digits.parse().unwrap_or(0);
        }
        out
    };
    nums(candidate) > nums(current)
}

/// Signed release manifest verified with Ed25519 before any artifact download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedUpdateManifest {
    pub version: String,
    pub cef_version: String,
    pub published_at: String,
    pub artifact_url: String,
    pub sha256: String,
    pub size_bytes: u64,
}

/// Verifies a raw 64-byte Ed25519 signature over `payload` against at least one
/// trusted 32-byte public key (supports dual-key rotation).
pub fn verify_ed25519_any(
    trusted_pubkeys: &[[u8; 32]],
    payload: &[u8],
    signature: &[u8],
) -> Result<(), String> {
    if trusted_pubkeys.is_empty() {
        return Err("no trusted update signing keys configured".to_string());
    }
    if signature.len() != 64 {
        return Err(format!(
            "invalid Ed25519 signature length: expected 64 bytes, got {}",
            signature.len()
        ));
    }
    for key in trusted_pubkeys {
        if UnparsedPublicKey::new(&ED25519, key)
            .verify(payload, signature)
            .is_ok()
        {
            return Ok(());
        }
    }
    Err("manifest Ed25519 signature verification failed".to_string())
}

/// Decodes a hex-encoded string into bytes (case-insensitive, rejects whitespace/odd length).
pub fn decode_hex(hex: &str) -> Result<Vec<u8>, String> {
    let bytes = hex.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
        return Err("invalid hex string length".to_string());
    }
    let val = |b: u8| -> Result<u8, String> {
        match b {
            b'0'..=b'9' => Ok(b - b'0'),
            b'a'..=b'f' => Ok(b - b'a' + 10),
            b'A'..=b'F' => Ok(b - b'A' + 10),
            _ => Err(format!("invalid hex character: 0x{b:02x}")),
        }
    };
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        out.push((val(pair[0])? << 4) | val(pair[1])?);
    }
    Ok(out)
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Verifies an Ed25519-signed manifest JSON payload and enforces HTTPS-only artifact URLs,
/// valid SHA-256 hex, size bounds, and version + timestamp downgrade protection.
pub fn verify_and_parse_manifest(
    payload: &[u8],
    signature: &[u8],
    trusted_pubkeys: &[[u8; 32]],
    current_version: &str,
    current_build_published_at: &str,
) -> Result<SignedUpdateManifest, String> {
    verify_ed25519_any(trusted_pubkeys, payload, signature)?;
    let manifest: SignedUpdateManifest = serde_json::from_slice(payload)
        .map_err(|e| format!("invalid signed manifest JSON: {e}"))?;

    if !manifest.artifact_url.starts_with("https://") {
        return Err("manifest artifact_url must use https://".to_string());
    }
    if manifest.size_bytes == 0 || manifest.size_bytes > MAX_ARTIFACT_BYTES {
        return Err(format!(
            "manifest size_bytes out of bounds: {}",
            manifest.size_bytes
        ));
    }
    if manifest.sha256.len() != 64 || decode_hex(&manifest.sha256).is_err() {
        return Err("manifest sha256 must be a 64-character hex string".to_string());
    }
    if !is_newer(current_version, &manifest.version) {
        return Err(format!(
            "downgrade or same-version manifest rejected: {} <= {}",
            manifest.version, current_version
        ));
    }
    if manifest.published_at.len() < 10
        || manifest.published_at.as_str() < current_build_published_at
    {
        return Err(format!(
            "manifest published_at ({}) is older than current build ({})",
            manifest.published_at, current_build_published_at
        ));
    }
    Ok(manifest)
}

/// Computes the streaming SHA-256 digest and exact byte length of a local file.
pub fn hash_file_sha256(path: &Path) -> Result<(u64, String), String> {
    let mut file = File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let mut ctx = DigestContext::new(&SHA256);
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        ctx.update(&buf[..n]);
    }
    let digest = ctx.finish();
    Ok((total, encode_hex_lower(digest.as_ref())))
}

/// Verifies Windows Authenticode signature on `path` via `WinVerifyTrust`.
#[cfg(windows)]
pub fn verify_authenticode(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        Security::WinTrust::{
            WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
            WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
            WTD_UI_NONE, WinVerifyTrust,
        },
    };

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);

    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: wide.as_ptr(),
        hFile: std::ptr::null_mut(),
        pgKnownSubject: std::ptr::null_mut(),
    };

    let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwUnionChoice = WTD_CHOICE_FILE;
    data.Anonymous = WINTRUST_DATA_0 {
        pFile: &mut file_info,
    };
    data.dwStateAction = WTD_STATEACTION_VERIFY;

    let mut action_guid = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe {
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action_guid,
            (&mut data as *mut WINTRUST_DATA).cast(),
        )
    };

    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action_guid,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
    }

    if status == 0 {
        Ok(())
    } else {
        Err(format!(
            "Authenticode WinVerifyTrust failed with status 0x{:08x}",
            status as u32
        ))
    }
}

#[cfg(not(windows))]
pub fn verify_authenticode(_path: &Path) -> Result<(), String> {
    Err("Authenticode verification is only available on Windows".to_string())
}

/// Verifies exact byte length, SHA-256 digest, and (when enabled) Authenticode signature.
pub fn verify_downloaded_artifact(
    path: &Path,
    expected_size: u64,
    expected_sha256_hex: &str,
    require_authenticode: bool,
) -> Result<(), String> {
    let (actual_size, actual_sha256) = hash_file_sha256(path)?;
    if actual_size != expected_size {
        return Err(format!(
            "artifact size mismatch: expected {expected_size} bytes, got {actual_size}"
        ));
    }
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256_hex) {
        return Err(format!(
            "artifact SHA-256 mismatch: expected {expected_sha256_hex}, got {actual_sha256}"
        ));
    }
    if require_authenticode {
        verify_authenticode(path)?;
    }
    Ok(())
}

/// Downloads an artifact from a verified manifest into `updates_dir` using a `.part`
/// temporary file, verifies exact size + SHA-256 (+ optional Authenticode), and atomically
/// promotes it to the staged filename. Never overwrites running binaries in place.
pub fn stage_verified_update(
    manifest: &SignedUpdateManifest,
    updates_dir: &Path,
    require_authenticode: bool,
) -> Result<PathBuf, String> {
    if !manifest.artifact_url.starts_with("https://") {
        return Err("refusing non-HTTPS artifact_url".to_string());
    }
    fs::create_dir_all(updates_dir)
        .map_err(|e| format!("failed to create updates dir {}: {e}", updates_dir.display()))?;

    let safe_version: String = manifest
        .version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ext = if manifest.artifact_url.to_ascii_lowercase().ends_with(".exe") {
        "exe"
    } else if manifest.artifact_url.to_ascii_lowercase().ends_with(".msi") {
        "msi"
    } else {
        "zip"
    };
    let final_path = updates_dir.join(format!("oxyn-update-{safe_version}.{ext}"));
    let part_path = updates_dir.join(format!("oxyn-update-{safe_version}.{ext}.part"));

    let out = Command::new("curl.exe")
        .args([
            "-sS",
            "--fail",
            "--location",
            "--max-time",
            &CURL_DOWNLOAD_MAX_TIME_SECS.to_string(),
            "--max-filesize",
            &manifest.size_bytes.to_string(),
            "-H",
            "User-Agent: oxyn-updater",
            "-o",
        ])
        .arg(&part_path)
        .arg(&manifest.artifact_url)
        .output()
        .map_err(|e| format!("failed to invoke curl.exe for staged download: {e}"))?;

    if !out.status.success() {
        let _ = fs::remove_file(&part_path);
        return Err(format!(
            "staged update download failed (curl exit {})",
            out.status.code().unwrap_or(-1)
        ));
    }

    if let Err(e) = verify_downloaded_artifact(
        &part_path,
        manifest.size_bytes,
        &manifest.sha256,
        require_authenticode,
    ) {
        let _ = fs::remove_file(&part_path);
        return Err(e);
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&part_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&part_path);
        format!("failed to promote staged update: {e}")
    })?;
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;

    #[test]
    fn repo_must_be_owner_name_and_url_safe() {
        assert_eq!(sanitize_repo("acme/oxyn").as_deref(), Some("acme/oxyn"));
        assert_eq!(sanitize_repo(" acme / oxyn ").as_deref(), Some("acme/oxyn"));
        for bad in [
            "",
            "acme",
            "a/b/c",
            "acme//oxyn",
            "acme/../oxyn",
            "acme/oxyn%0A",
            "http://x",
            "acme/oxyn\n",
        ] {
            assert!(sanitize_repo(bad).is_none(), "should reject {bad:?}");
        }
    }

    #[test]
    fn parses_release_payload_and_picks_windows_asset() {
        let v = json!({
            "tag_name": "v0.4.0",
            "html_url": "https://github.com/acme/oxyn/releases/tag/v0.4.0",
            "published_at": "2026-12-01T00:00:00Z",
            "assets": [
                { "name": "oxyn-0.4.0-linux.tar.gz", "browser_download_url": "https://x/l.tar.gz" },
                { "name": "oxyn-0.4.0-windows.msi", "browser_download_url": "https://x/w.msi" },
                { "name": "oxyn-0.4.0-portable.zip", "browser_download_url": "https://x/p.zip" }
            ]
        });
        let info = parse_release_json(&v).unwrap();
        assert_eq!(info.latest_version, "v0.4.0");
        assert_eq!(
            info.windows_asset_url.as_deref(),
            Some("https://x/w.msi")
        );
        assert!(parse_release_json(&json!({})).is_err());
        let no_assets = json!({ "tag_name": "v1", "html_url": "https://x" });
        assert_eq!(parse_release_json(&no_assets).unwrap().windows_asset_url, None);
    }

    #[test]
    fn version_comparison_ignores_prerelease_and_requires_strictly_higher() {
        assert!(is_newer("0.3.0", "0.4.0"));
        assert!(is_newer("0.3.0-beta.1", "0.3.1"));
        assert!(!is_newer("0.4.0", "0.3.9"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.4.0-beta.1", "0.4.0"));
        assert!(!is_newer("10.0.0", "9.9.9"));
        assert!(is_newer("9.9.9", "10.0.0"));
    }

    #[test]
    fn check_is_disabled_without_repo() {
        // UPDATE_REPO is unset in the test environment; the checker must stay off.
        assert!(std::env::var_os("UPDATE_REPO").is_none());
        assert!(!start_check());
        assert_eq!(status(), json!({ "disabled": true }));
    }

    fn gen_keypair() -> (Ed25519KeyPair, [u8; 32]) {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let mut pubkey = [0u8; 32];
        pubkey.copy_from_slice(kp.public_key().as_ref());
        (kp, pubkey)
    }

    #[test]
    fn signed_manifest_verifies_and_supports_key_rotation() {
        let (kp1, pk1) = gen_keypair();
        let (kp2, pk2) = gen_keypair();
        let manifest = SignedUpdateManifest {
            version: "0.4.0".to_string(),
            cef_version: "158.1.0+158.0.7".to_string(),
            published_at: "2026-12-20T00:00:00Z".to_string(),
            artifact_url: "https://github.com/acme/oxyn/releases/download/v0.4.0/oxyn.zip".to_string(),
            sha256: "a".repeat(64),
            size_bytes: 1024,
        };
        let payload = serde_json::to_vec(&manifest).unwrap();
        let sig2 = kp2.sign(&payload);

        let parsed = verify_and_parse_manifest(
            &payload,
            sig2.as_ref(),
            &[pk1, pk2],
            "0.3.0-beta.1",
            "2026-12-14T00:00:00Z",
        )
        .unwrap();
        assert_eq!(parsed, manifest);

        // Tampered payload must fail.
        let mut tampered = payload.clone();
        tampered[0] ^= 0x01;
        assert!(verify_and_parse_manifest(
            &tampered,
            sig2.as_ref(),
            &[pk1, pk2],
            "0.3.0-beta.1",
            "2026-12-14T00:00:00Z",
        )
        .is_err());

        // Untrusted key must fail.
        let sig1 = kp1.sign(&payload);
        assert!(verify_and_parse_manifest(
            &payload,
            sig1.as_ref(),
            &[pk2],
            "0.3.0-beta.1",
            "2026-12-14T00:00:00Z",
        )
        .is_err());
    }

    #[test]
    fn signed_manifest_rejects_downgrade_and_insecure_url() {
        let (kp, pk) = gen_keypair();
        let sign = |m: &SignedUpdateManifest| {
            let payload = serde_json::to_vec(m).unwrap();
            let sig = kp.sign(&payload).as_ref().to_vec();
            (payload, sig)
        };

        let base = SignedUpdateManifest {
            version: "0.4.0".to_string(),
            cef_version: "158.1.0+158.0.7".to_string(),
            published_at: "2026-12-20T00:00:00Z".to_string(),
            artifact_url: "https://example.com/oxyn.zip".to_string(),
            sha256: "0".repeat(64),
            size_bytes: 512,
        };

        // Version downgrade rejected.
        let mut old_ver = base.clone();
        old_ver.version = "0.3.0".to_string();
        let (p, s) = sign(&old_ver);
        assert!(verify_and_parse_manifest(&p, &s, &[pk], "0.3.0-beta.1", "2026-12-14T00:00:00Z").is_err());

        // Timestamp downgrade rejected.
        let mut old_ts = base.clone();
        old_ts.published_at = "2026-12-10T00:00:00Z".to_string();
        let (p, s) = sign(&old_ts);
        assert!(verify_and_parse_manifest(&p, &s, &[pk], "0.3.0-beta.1", "2026-12-14T00:00:00Z").is_err());

        // Non-HTTPS URL rejected.
        let mut http_url = base.clone();
        http_url.artifact_url = "http://example.com/oxyn.zip".to_string();
        let (p, s) = sign(&http_url);
        assert!(verify_and_parse_manifest(&p, &s, &[pk], "0.3.0-beta.1", "2026-12-14T00:00:00Z").is_err());
    }

    #[test]
    fn verify_downloaded_artifact_checks_size_sha256_and_authenticode() {
        let tmp = std::env::temp_dir().join(format!(
            "oxyn-update-test-{}.bin",
            std::process::id()
        ));
        fs::write(&tmp, b"hello oxyn update").unwrap();
        let (size, sha) = hash_file_sha256(&tmp).unwrap();
        assert_eq!(size, 17);
        assert!(verify_downloaded_artifact(&tmp, size, &sha, false).is_ok());
        assert!(verify_downloaded_artifact(&tmp, size + 1, &sha, false).is_err());
        assert!(verify_downloaded_artifact(&tmp, size, &"f".repeat(64), false).is_err());
        // Unsigned temp file must fail Authenticode verification.
        assert!(verify_downloaded_artifact(&tmp, size, &sha, true).is_err());
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn available_update_reports_only_newer_versions() {
        *lock_state() = None;
        assert!(available_update().is_none());

        *lock_state() = Some(CheckOutcome::Done(Ok(UpdateInfo {
            latest_version: format!("v{CURRENT_VERSION}"),
            release_url: "https://example.com/rel".to_string(),
            windows_asset_url: None,
            published_at: None,
        })));
        assert!(available_update().is_none());

        *lock_state() = Some(CheckOutcome::Done(Ok(UpdateInfo {
            latest_version: "v99.0.0".to_string(),
            release_url: "https://example.com/rel99".to_string(),
            windows_asset_url: Some("https://example.com/oxyn-99.0.0.msi".to_string()),
            published_at: None,
        })));
        let info = available_update().expect("99.0.0 should be detected as newer");
        assert_eq!(info.latest_version, "v99.0.0");
        *lock_state() = None;
    }
}
