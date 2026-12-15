//! Externalized UI strings (Stage 5, Part 5.5).
//!
//! Proof-of-concept string table supporting English (`en`) and Indonesian (`id`)
//! for internal `oxyn://` pages and chrome status strings.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    En,
    Id,
}

impl Locale {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "id" | "id-id" | "indonesian" | "bahasa" => Self::Id,
            _ => Self::En,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct UiStrings {
    pub newtab_title: &'static str,
    pub newtab_tagline: &'static str,
    pub sandbox_active: &'static str,
    pub sandbox_off: &'static str,
    pub agent_on: &'static str,
    pub agent_off: &'static str,
    pub shortcuts_label: &'static str,
    pub nav_bookmarks: &'static str,
    pub nav_history: &'static str,
    pub nav_downloads: &'static str,
    pub nav_settings: &'static str,
    pub nav_about: &'static str,
    pub welcome_title: &'static str,
    pub welcome_heading: &'static str,
    pub welcome_intro: &'static str,
    pub welcome_search_heading: &'static str,
    pub welcome_search_note: &'static str,
    pub welcome_lang_heading: &'static str,
    pub welcome_continue: &'static str,
    // Chrome popup menu
    pub menu_new_tab: &'static str,
    pub menu_new_private: &'static str,
    pub menu_bookmark_page: &'static str,
    pub menu_pin_tab: &'static str,
    pub menu_unpin_tab: &'static str,
    pub menu_share_ai: &'static str,
    pub menu_unshare_ai: &'static str,
    pub menu_copy_token: &'static str,
    pub menu_resume_ai: &'static str,
    pub menu_pause_ai: &'static str,
    pub menu_stop_ai: &'static str,
    pub menu_audit_log: &'static str,
    pub menu_about: &'static str,
    pub menu_crash_folder: &'static str,
    // Bookmarks page
    pub bookmarks_title: &'static str,
    pub bookmarks_empty: &'static str,
    pub bookmarks_import_label: &'static str,
    pub bookmarks_import_btn: &'static str,
    pub btn_remove: &'static str,
    // History page
    pub history_title: &'static str,
    pub history_empty: &'static str,
    pub history_search_placeholder: &'static str,
    pub history_search_btn: &'static str,
    pub history_disable: &'static str,
    pub history_enable: &'static str,
    pub history_clear_label: &'static str,
    pub history_clear_1h: &'static str,
    pub history_clear_24h: &'static str,
    pub history_clear_7d: &'static str,
    pub history_clear_all: &'static str,
    // Downloads page
    pub downloads_title: &'static str,
    pub downloads_empty: &'static str,
    pub downloads_in_progress: &'static str,
    pub downloads_completed: &'static str,
    pub downloads_cancelled: &'static str,
    pub downloads_blocked: &'static str,
    pub btn_cancel: &'static str,
    pub btn_open_file: &'static str,
    pub btn_show_folder: &'static str,
    // Settings page
    pub settings_title: &'static str,
    pub settings_heading: &'static str,
    pub settings_menu_hint: &'static str,
    pub settings_perms_heading: &'static str,
    pub settings_perms_empty: &'static str,
    pub settings_privacy_heading: &'static str,
    pub settings_clear_btn: &'static str,
    pub settings_clear_done: &'static str,
    pub settings_passwords_note: &'static str,
    // HTTPS warning page
    pub https_title: &'static str,
    pub https_heading: &'static str,
    pub https_intro: &'static str,
    pub https_target_label: &'static str,
    pub https_go_back: &'static str,
    pub https_proceed: &'static str,
    // Crash page
    pub crash_title: &'static str,
    pub crash_heading: &'static str,
    pub crash_default_reason: &'static str,
    pub crash_isolation_note: &'static str,
    pub crash_page_label: &'static str,
    pub crash_reload: &'static str,
    pub crash_open_newtab: &'static str,
    pub crash_tips: &'static str,
    // About page & common
    pub about_title: &'static str,
    pub about_heading: &'static str,
    pub about_version_label: &'static str,
    pub about_cef_label: &'static str,
    pub about_chromium_label: &'static str,
    pub about_sandbox_label: &'static str,
    pub about_license_label: &'static str,
    pub about_safe_mode_note: &'static str,
    pub about_updates_label: &'static str,
    pub about_updates_check: &'static str,
    pub about_updates_disabled: &'static str,
    pub back_to_newtab: &'static str,
}

pub const EN: UiStrings = UiStrings {
    newtab_title: "New Tab - Oxyn",
    newtab_tagline: "Ad-free, memory-efficient, agent-ready desktop browser.",
    sandbox_active: "Sandbox: ACTIVE",
    sandbox_off: "Sandbox: OFF",
    agent_on: "Agent: ON",
    agent_off: "Agent: OFF",
    shortcuts_label: "Shortcuts",
    nav_bookmarks: "Bookmarks",
    nav_history: "History",
    nav_downloads: "Downloads",
    nav_settings: "Settings",
    nav_about: "About",
    welcome_title: "Welcome to Oxyn",
    welcome_heading: "Welcome to Oxyn",
    welcome_intro: "Oxyn blocks ads and trackers locally, sleeps idle tabs, and keeps AI automation opt-in and localhost-only.",
    welcome_search_heading: "Choose your default search engine",
    welcome_search_note: "No tracking-heavy search engine is silently preselected. Pick one below or keep DuckDuckGo.",
    welcome_lang_heading: "Language / Bahasa",
    welcome_continue: "Save and start browsing",
    menu_new_tab: "New Tab\tCtrl+T",
    menu_new_private: "New Private Window\tCtrl+Shift+N",
    menu_bookmark_page: "Bookmark This Page\tCtrl+D",
    menu_pin_tab: "Pin Tab\tCtrl+Shift+P",
    menu_unpin_tab: "Unpin Tab\tCtrl+Shift+P",
    menu_share_ai: "Share Tab with AI",
    menu_unshare_ai: "Unshare Tab from AI",
    menu_copy_token: "Copy Agent Token (30s auto-clear)",
    menu_resume_ai: "Resume AI Task",
    menu_pause_ai: "Pause AI Task",
    menu_stop_ai: "Stop AI Task",
    menu_audit_log: "Agent Audit Log",
    menu_about: "About Oxyn",
    menu_crash_folder: "Open Crash Folder (local reports only)",
    bookmarks_title: "Bookmarks - Oxyn",
    bookmarks_empty: "No bookmarks yet. Press Ctrl+D on any page to save it.",
    bookmarks_import_label: "Import Netscape HTML:",
    bookmarks_import_btn: "Import",
    btn_remove: "Remove",
    history_title: "History - Oxyn",
    history_empty: "No history entries.",
    history_search_placeholder: "Search history...",
    history_search_btn: "Search",
    history_disable: "Disable History",
    history_enable: "Enable History",
    history_clear_label: "Clear:",
    history_clear_1h: "Last Hour",
    history_clear_24h: "24 Hours",
    history_clear_7d: "7 Days",
    history_clear_all: "All Time",
    downloads_title: "Downloads - Oxyn",
    downloads_empty: "No downloads in this session.",
    downloads_in_progress: "Downloading...",
    downloads_completed: "Completed",
    downloads_cancelled: "Cancelled",
    downloads_blocked: "Blocked",
    btn_cancel: "Cancel",
    btn_open_file: "Open File",
    btn_show_folder: "Show Folder",
    settings_title: "Settings - Oxyn",
    settings_heading: "Settings & Site Permissions",
    settings_menu_hint: "Use Menu -> Settings for adblock, sleep timeout, allowlist, and agent settings.",
    settings_perms_heading: "Site Permissions (Camera, Mic, Geolocation, Notifications)",
    settings_perms_empty: "No saved site permissions.",
    settings_privacy_heading: "Privacy Data",
    settings_clear_btn: "Clear Browsing Data Now",
    settings_clear_done: "Cleared cookies, cache, and history.",
    settings_passwords_note: "Passwords: CEF's built-in password manager is disabled. Use an external password manager.",
    https_title: "HTTPS Unavailable - Oxyn",
    https_heading: "HTTPS Connection Failed",
    https_intro: "Oxyn tried to connect securely using HTTPS-first mode, but the secure connection failed.",
    https_target_label: "Target URL:",
    https_go_back: "Go Back",
    https_proceed: "Proceed Anyway (Insecure HTTP)",
    crash_title: "Tab crashed - Oxyn",
    crash_heading: "This tab crashed",
    crash_default_reason: "Renderer process crashed",
    crash_isolation_note: "Only this tab was affected; your other tabs are still open.",
    crash_page_label: "Page:",
    crash_reload: "Reload page",
    crash_open_newtab: "Open a new tab",
    crash_tips: "Tips: reload the page, close this tab, or run oxyn-app --safe-mode when troubleshooting.",
    about_title: "About Oxyn",
    about_heading: "About Oxyn",
    about_version_label: "Oxyn version:",
    about_cef_label: "CEF version:",
    about_chromium_label: "Chromium version:",
    about_sandbox_label: "Windows CEF Sandbox:",
    about_license_label: "License:",
    about_safe_mode_note: "SAFE MODE: persisted settings ignored, bundled filter lists only, agent server disabled.",
    about_updates_label: "Updates:",
    about_updates_check: "Check for updates",
    about_updates_disabled: "checking is disabled in this build (no release channel configured; set UPDATE_REPO to enable). No automatic checks are ever made.",
    back_to_newtab: "Back to New Tab",
};

pub const ID: UiStrings = UiStrings {
    newtab_title: "Tab Baru - Oxyn",
    newtab_tagline: "Browser desktop bebas iklan, hemat memori, dan siap agen AI.",
    sandbox_active: "Sandbox: AKTIF",
    sandbox_off: "Sandbox: NONAKTIF",
    agent_on: "Agen: AKTIF",
    agent_off: "Agen: NONAKTIF",
    shortcuts_label: "Pintasan",
    nav_bookmarks: "Markah",
    nav_history: "Riwayat",
    nav_downloads: "Unduhan",
    nav_settings: "Pengaturan",
    nav_about: "Tentang",
    welcome_title: "Selamat Datang di Oxyn",
    welcome_heading: "Selamat Datang di Oxyn",
    welcome_intro: "Oxyn memblokir iklan dan pelacak secara lokal, menidurkan tab menganggur, dan menjaga otomasi AI tetap opt-in di localhost.",
    welcome_search_heading: "Pilih mesin pencari bawaan",
    welcome_search_note: "Tidak ada mesin pencari pelacak yang dipilih diam-diam. Pilih di bawah atau gunakan DuckDuckGo.",
    welcome_lang_heading: "Bahasa / Language",
    welcome_continue: "Simpan dan mulai menjelajah",
    menu_new_tab: "Tab Baru\tCtrl+T",
    menu_new_private: "Jendela Privat Baru\tCtrl+Shift+N",
    menu_bookmark_page: "Tandai Halaman Ini\tCtrl+D",
    menu_pin_tab: "Sematkan Tab\tCtrl+Shift+P",
    menu_unpin_tab: "Lepas Sematan Tab\tCtrl+Shift+P",
    menu_share_ai: "Bagikan Tab ke AI",
    menu_unshare_ai: "Hentikan Berbagi Tab ke AI",
    menu_copy_token: "Salin Token Agen (hapus otomatis 30d)",
    menu_resume_ai: "Lanjutkan Tugas AI",
    menu_pause_ai: "Jeda Tugas AI",
    menu_stop_ai: "Hentikan Tugas AI",
    menu_audit_log: "Log Audit Agen",
    menu_about: "Tentang Oxyn",
    menu_crash_folder: "Buka Folder Crash (laporan lokal saja)",
    bookmarks_title: "Markah - Oxyn",
    bookmarks_empty: "Belum ada markah. Tekan Ctrl+D di halaman mana saja untuk menyimpannya.",
    bookmarks_import_label: "Impor HTML Netscape:",
    bookmarks_import_btn: "Impor",
    btn_remove: "Hapus",
    history_title: "Riwayat - Oxyn",
    history_empty: "Tidak ada riwayat penjelajahan.",
    history_search_placeholder: "Cari riwayat...",
    history_search_btn: "Cari",
    history_disable: "Nonaktifkan Riwayat",
    history_enable: "Aktifkan Riwayat",
    history_clear_label: "Hapus:",
    history_clear_1h: "1 Jam Terakhir",
    history_clear_24h: "24 Jam",
    history_clear_7d: "7 Hari",
    history_clear_all: "Semua Waktu",
    downloads_title: "Unduhan - Oxyn",
    downloads_empty: "Tidak ada unduhan pada sesi ini.",
    downloads_in_progress: "Mengunduh...",
    downloads_completed: "Selesai",
    downloads_cancelled: "Dibatalkan",
    downloads_blocked: "Diblokir",
    btn_cancel: "Batal",
    btn_open_file: "Buka Berkas",
    btn_show_folder: "Tampilkan Folder",
    settings_title: "Pengaturan - Oxyn",
    settings_heading: "Pengaturan & Izin Situs",
    settings_menu_hint: "Gunakan Menu -> Pengaturan untuk adblock, waktu tidur tab, daftar izin, dan agen AI.",
    settings_perms_heading: "Izin Situs (Kamera, Mikrofon, Lokasi, Notifikasi)",
    settings_perms_empty: "Belum ada izin situs tersimpan.",
    settings_privacy_heading: "Data Privasi",
    settings_clear_btn: "Hapus Data Penjelajahan Sekarang",
    settings_clear_done: "Cookie, cache, dan riwayat telah dihapus.",
    settings_passwords_note: "Kata Sandi: pengelola kata sandi bawaan CEF dinonaktifkan. Gunakan pengelola kata sandi eksternal.",
    https_title: "HTTPS Tidak Tersedia - Oxyn",
    https_heading: "Koneksi HTTPS Gagal",
    https_intro: "Oxyn mencoba terhubung secara aman menggunakan mode HTTPS-first, tetapi koneksi aman gagal.",
    https_target_label: "URL Tujuan:",
    https_go_back: "Kembali",
    https_proceed: "Tetap Lanjutkan (HTTP Tidak Aman)",
    crash_title: "Tab crash - Oxyn",
    crash_heading: "Tab ini mengalami crash",
    crash_default_reason: "Proses renderer berhenti tiba-tiba",
    crash_isolation_note: "Hanya tab ini yang terdampak; tab lain tetap terbuka.",
    crash_page_label: "Halaman:",
    crash_reload: "Muat ulang halaman",
    crash_open_newtab: "Buka tab baru",
    crash_tips: "Tips: muat ulang halaman, tutup tab ini, atau jalankan oxyn-app --safe-mode saat pemecahan masalah.",
    about_title: "Tentang Oxyn",
    about_heading: "Tentang Oxyn",
    about_version_label: "Versi Oxyn:",
    about_cef_label: "Versi CEF:",
    about_chromium_label: "Versi Chromium:",
    about_sandbox_label: "Sandbox CEF Windows:",
    about_license_label: "Lisensi:",
    about_safe_mode_note: "MODE AMAN: pengaturan tersimpan diabaikan, hanya daftar filter bawaan, server agen dinonaktifkan.",
    about_updates_label: "Pembaruan:",
    about_updates_check: "Periksa pembaruan",
    about_updates_disabled: "pemeriksaan dinonaktifkan pada build ini (kanal rilis belum dikonfigurasi; atur UPDATE_REPO untuk mengaktifkan). Tidak ada pemeriksaan otomatis.",
    back_to_newtab: "Kembali ke Tab Baru",
};

pub fn strings(locale: Locale) -> &'static UiStrings {
    match locale {
        Locale::En => &EN,
        Locale::Id => &ID,
    }
}

pub fn strings_for_code(code: &str) -> &'static UiStrings {
    strings(Locale::parse(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_parse_and_strings_are_complete() {
        assert_eq!(Locale::parse("en"), Locale::En);
        assert_eq!(Locale::parse("id"), Locale::Id);
        assert_eq!(Locale::parse("id-ID"), Locale::Id);
        assert_eq!(Locale::parse("unknown"), Locale::En);

        for loc in [Locale::En, Locale::Id] {
            let s = strings(loc);
            assert!(!s.newtab_title.is_empty());
            assert!(!s.newtab_tagline.is_empty());
            assert!(!s.welcome_heading.is_empty());
            assert!(!s.welcome_continue.is_empty());
            assert!(!s.nav_bookmarks.is_empty());
            assert!(!s.nav_settings.is_empty());
        }
        assert_ne!(EN.newtab_title, ID.newtab_title);
        assert_ne!(EN.welcome_heading, ID.welcome_heading);
    }
}
