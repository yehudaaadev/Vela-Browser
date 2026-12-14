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
