export interface BootstrapState {
  is_dark: boolean;
  theme_mode: 'system' | 'light' | 'dark';
  sandbox_active: boolean;
  agent_on: boolean;
  agent_port: number;
  agent_task_paused: boolean;
  agent_allowed_domains: string[];
  safe_mode: boolean;
  locale: string;
  search_engine: string;
  adblock_enabled: boolean;
  allowlist: string[];
  https_first: boolean;
  block_third_party_cookies: boolean;
  clear_on_exit: boolean;
  history_enabled: boolean;
  sleep_timeout_secs: number;
  memory_pressure_sleep_pct: number;
  total_blocked_session: number;
  data_dir: string;
  default_browser_registered: boolean;
  default_browser_active: boolean;
  auto_update_notify: boolean;
  doh_provider: 'cloudflare' | 'quad9' | 'google' | 'off';
  proxy_mode: 'system' | 'direct' | 'custom' | 'pac';
  proxy_server: string;
  password_manager_enabled: boolean;
}

export interface BookmarkItem {
  id: number;
  title: string;
  url: string;
  folder?: string;
}

export interface SitePermissionEntry {
  origin: string;
  kind: 'camera' | 'microphone' | 'geolocation' | 'notifications';
  decision: 'allow' | 'deny';
}

export interface SavedPasswordEntry {
  id: string;
  origin: string;
  username: string;
  updated_at_unix: number;
}

export interface HistoryItem {
  title: string;
  url: string;
  visited_at: number;
}

export interface DownloadItem {
  id: number;
  url: string;
  file_name: string;
  full_path: string;
  received_bytes: number;
  total_bytes: number;
  status: string;
}

export interface AboutInfo {
  oxyn_version: string;
  cef_version: string;
  chromium_version: string;
  chromium_release_date: string;
  chromium_age_days: number | null;
  stale_days_threshold: number;
  update_enabled: boolean;
}

export interface UpdateStatus {
  idle?: boolean;
  checking?: boolean;
  disabled?: boolean;
  error?: string;
  update_available?: boolean;
  latest_version?: string;
}

export interface ChromeProfile {
  id: string;
  name: string;
  email: string;
  bookmark_count: number;
}

export function safeHref(url: string): string {
  const trimmed = url.trim();
  return /^https?:\/\//i.test(trimmed) ? trimmed : '#';
}

export async function fetchBootstrap(): Promise<BootstrapState> {
  const res = await fetch('vela://api/bootstrap', { cache: 'no-store' });
  if (!res.ok) throw new Error(`bootstrap failed: ${res.status}`);
  return res.json();
}

export async function fetchBookmarks(): Promise<BookmarkItem[]> {
  const res = await fetch('vela://api/bookmarks', { cache: 'no-store' });
  if (!res.ok) return [];
  const data = await res.json();
  return data.items ?? [];
}

export async function fetchHistory(query = ''): Promise<{ enabled: boolean; items: HistoryItem[] }> {
  const q = query ? `?q=${encodeURIComponent(query)}` : '';
  const res = await fetch(`vela://api/history${q}`, { cache: 'no-store' });
  if (!res.ok) return { enabled: false, items: [] };
  const data = await res.json();
  return { enabled: Boolean(data.enabled), items: data.items ?? [] };
}

export async function fetchDownloads(): Promise<DownloadItem[]> {
  const res = await fetch('vela://api/downloads', { cache: 'no-store' });
  if (!res.ok) return [];
  const data = await res.json();
  return data.items ?? [];
}

export async function fetchAgentLog(): Promise<string[]> {
  const res = await fetch('vela://api/agent-log', { cache: 'no-store' });
  if (!res.ok) return [];
  const data = await res.json();
  return data.entries ?? [];
}

export async function fetchAbout(): Promise<AboutInfo> {
  const res = await fetch('vela://api/about', { cache: 'no-store' });
  if (!res.ok) throw new Error(`about failed: ${res.status}`);
  return res.json();
}

export async function fetchLicenses(): Promise<string> {
  const res = await fetch('vela://api/licenses', { cache: 'no-store' });
  if (!res.ok) return '';
  const data = await res.json();
  return data.notices ?? '';
}

export async function fetchChromeProfiles(): Promise<ChromeProfile[]> {
  const res = await fetch('vela://api/chrome/profiles', { cache: 'no-store' });
  if (!res.ok) return [];
  const data = await res.json();
  return data.profiles ?? [];
}

export async function importChromeProfile(
  profileId: string,
  bookmarks: boolean,
  googleSignin: boolean
): Promise<{ ok: boolean; added?: number; error?: string }> {
  const q = `chrome/import?profile=${encodeURIComponent(profileId)}&bookmarks=${bookmarks}&google_signin=${googleSignin}`;
  const res = await postApi(q);
  return res.json().catch(() => ({ ok: res.ok }));
}

export async function fetchPermissions(): Promise<SitePermissionEntry[]> {
  const res = await fetch('vela://api/permissions', { cache: 'no-store' });
  if (!res.ok) return [];
  const data = await res.json();
  return data.entries ?? [];
}

export async function revokePermission(origin: string, kind: string): Promise<void> {
  await postApi(`permissions/revoke?origin=${encodeURIComponent(origin)}&kind=${encodeURIComponent(kind)}`);
}

export async function clearPermissions(): Promise<void> {
  await postApi('permissions/clear');
}

export async function fetchPasswords(): Promise<SavedPasswordEntry[]> {
  const res = await fetch('vela://api/passwords', { cache: 'no-store' });
  if (!res.ok) return [];
  const data = await res.json();
  return data.entries ?? [];
}

export async function savePassword(origin: string, username: string, password: string): Promise<boolean> {
  const res = await postApi('passwords/save', JSON.stringify({ origin, username, password }));
  return res.ok;
}

export async function deletePassword(id: string): Promise<void> {
  await postApi(`passwords/delete?id=${encodeURIComponent(id)}`);
}

export async function revealPassword(id: string): Promise<string | null> {
  const res = await postApi('passwords/reveal', JSON.stringify({ id }));
  if (!res.ok) return null;
  const data = await res.json();
  return data.password ?? null;
}

export async function importPasswordsCsv(csvText: string): Promise<number> {
  const res = await postApi('passwords/import-csv', csvText);
  if (!res.ok) return 0;
  const data = await res.json();
  return data.imported ?? 0;
}

export async function postApi(path: string, body?: string): Promise<Response> {
  return fetch(`vela://api/${path}`, {
    method: 'POST',
    body
  });
}
