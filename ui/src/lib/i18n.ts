export type Locale = 'en' | 'id';

export interface Strings {
  appName: string;
  newtabTitle: string;
  newtabTagline: string;
  searchPlaceholder: string;
  searchButton: string;
  sandboxActive: string;
  sandboxOff: string;
  agentOn: string;
  agentOff: string;
  blockedSession: string;
  navBookmarks: string;
  navHistory: string;
  navDownloads: string;
  navSettings: string;
  navAgent: string;
  navShortcuts: string;
  navAbout: string;
  navLicenses: string;
  settingsTitle: string;
  settingsSearch: string;
  settingsReset: string;
  settingsResetConfirm: string;
  langLabel: string;
  themeLabel: string;
  themeSystem: string;
  themeLight: string;
  themeDark: string;
  emptyBookmarks: string;
  emptyHistory: string;
  emptyDownloads: string;
  backToNewtab: string;
  btnRemove: string;
  btnCancel: string;
  btnOpenFile: string;
  btnShowFolder: string;
  btnGoBack: string;
  btnTryAgain: string;
  bookmarksImportLabel: string;
  bookmarksImportBtn: string;
  bookmarksAllFolders: string;
  historySearchPlaceholder: string;
  historySearchBtn: string;
  historyDisable: string;
  historyEnable: string;
  historyClearLabel: string;
  historyClear1h: string;
  historyClear24h: string;
  historyClear7d: string;
  historyClearAll: string;
  agentHeading: string;
  agentDesc: string;
  agentEnable: string;
  agentDisable: string;
  agentCopyToken: string;
  agentPause: string;
  agentResume: string;
  agentStopTask: string;
  agentKill: string;
  agentMcpHeading: string;
  agentDomainsHeading: string;
  agentDomainsEmpty: string;
  agentAuditHeading: string;
  agentAuditEmpty: string;
  aboutHeading: string;
  aboutVersion: string;
  aboutCef: string;
  aboutChromium: string;
  aboutSandbox: string;
  aboutUpdates: string;
  aboutUpdatesCheck: string;
  aboutUpdatesDisabled: string;
  aboutLicense: string;
  aboutThirdParty: string;
  licensesHeading: string;
  backToAbout: string;
  shortcutsHeading: string;
  shortcutsDesc: string;
  welcomeHeading: string;
  welcomeIntro: string;
  welcomeSkip: string;
  welcomeContinue: string;
  welcomeNext: string;
  welcomeBack: string;
  welcomeStepTheme: string;
  welcomeStepPrivacy: string;
  welcomeStepChrome: string;
  welcomeThemeHint: string;
  welcomeSystemDesc: string;
  welcomeLightDesc: string;
  welcomeDarkDesc: string;
  welcomeLangHint: string;
  welcomePrivacyTitle: string;
  welcomePrivacyNote: string;
  welcomeAgentOnNote: string;
  welcomeAgentOffNote: string;
  welcomeChromeHint: string;
  welcomeChromeProfileLabel: string;
  welcomeChromeBookmarks: string;
  welcomeChromeBookmarksDesc: string;
  welcomeChromeGoogle: string;
  welcomeChromeGoogleDesc: string;
  httpsHeading: string;
  httpsIntro: string;
  httpsTarget: string;
  httpsProceed: string;
  crashHeading: string;
  crashIsolation: string;
  crashPage: string;
  crashReload: string;
  crashTips: string;
  stSecGeneral: string;
  stSecPrivacy: string;
  stSecAdblock: string;
  stSecTabs: string;
  stSecAppearance: string;
  stSearchEngine: string;
  stSearchEngineDesc: string;
  stDefaultBrowser: string;
  stDefaultBrowserActive: string;
  stDefaultBrowserReg: string;
  stDefaultBrowserNone: string;
  stOpenWinApps: string;
  stUpdateNotify: string;
  stUpdateNotifyDesc: string;
  stChromeImport: string;
  stChromeImportDesc: string;
  stChromeNone: string;
  stProfile: string;
  stImportBtn: string;
  stImportingBtn: string;
  stHttpsFirst: string;
  stBlock3pCookies: string;
  stSaveHistory: string;
  stDoh: string;
  stDohDesc: string;
  stOff: string;
  stProxy: string;
  stProxyDesc: string;
  stProxySystem: string;
  stProxyDirect: string;
  stProxyCustom: string;
  stProxyPac: string;
  stSave: string;
  stSitePerms: string;
  stSitePermsDesc: string;
  stSitePermsEmpty: string;
  stPasswords: string;
  stPasswordsDesc: string;
  stPasswordsToggle: string;
  stPasswordsEmpty: string;
  stPwOrigin: string;
  stPwUser: string;
  stPwPass: string;
  stPwAdd: string;
  stPwReveal: string;
  stPwHide: string;
  stPwImportCsv: string;
  stRevoke: string;
  stClearAll: string;
  stAdblockRule: string;
  stSleepTimeout: string;
  stSleepDesc: string;
  stThemeDesc: string;
}

const EN: Strings = {
  appName: 'Vela',
  newtabTitle: 'New Tab - Vela',
  newtabTagline: 'Ad-free, memory-efficient, agent-ready desktop browser.',
  searchPlaceholder: 'Search the web or enter an address...',
  searchButton: 'Go',
  sandboxActive: 'Sandbox: ACTIVE',
  sandboxOff: 'Sandbox: OFF',
  agentOn: 'Agent: ON',
  agentOff: 'Agent: OFF',
  blockedSession: 'blocked this session',
  navBookmarks: 'Bookmarks',
  navHistory: 'History',
  navDownloads: 'Downloads',
  navSettings: 'Settings',
  navAgent: 'AI Agent',
  navShortcuts: 'Shortcuts',
  navAbout: 'About',
  navLicenses: 'Licenses',
  settingsTitle: 'Settings',
  settingsSearch: 'Search settings...',
  settingsReset: 'Reset to defaults',
  settingsResetConfirm: 'Reset this section to defaults?',
  langLabel: 'Language',
  themeLabel: 'Theme',
  themeSystem: 'System',
  themeLight: 'Light',
  themeDark: 'Dark',
  emptyBookmarks: 'No bookmarks yet. Press Ctrl+D on any page to save it.',
  emptyHistory: 'No history entries.',
  emptyDownloads: 'No downloads in this session.',
  backToNewtab: 'Back to New Tab',
  btnRemove: 'Remove',
  btnCancel: 'Cancel',
  btnOpenFile: 'Open file',
  btnShowFolder: 'Show in folder',
  btnGoBack: 'Go Back',
  btnTryAgain: 'Try again',
  bookmarksImportLabel: 'Import bookmarks HTML',
  bookmarksImportBtn: 'Import',
  bookmarksAllFolders: 'All folders',
  historySearchPlaceholder: 'Search history...',
  historySearchBtn: 'Search',
  historyDisable: 'Pause history',
  historyEnable: 'Resume history',
  historyClearLabel: 'Clear history:',
  historyClear1h: 'Last hour',
  historyClear24h: 'Last 24 hours',
  historyClear7d: 'Last 7 days',
  historyClearAll: 'All time',
  agentHeading: 'AI Agent Control Panel',
  agentDesc: 'Vela runs its MCP server on localhost (127.0.0.1) with local token auth and per-domain confirmation dialogs, never exposing arbitrary JavaScript execution or cookies.',
  agentEnable: 'Enable Agent Server',
  agentDisable: 'Disable Agent Server',
  agentCopyToken: 'Copy Token (30s auto-clear)',
  agentPause: 'Pause Task',
  agentResume: 'Resume Task',
  agentStopTask: 'Stop Current Task',
  agentKill: 'Kill Switch (Stop Server)',
  agentMcpHeading: 'MCP Client Connection',
  agentDomainsHeading: 'Allowed Domains',
  agentDomainsEmpty: 'No permanently allowed domains. New domains always prompt via a native Windows dialog.',
  agentAuditHeading: 'Recent Audit Log',
  agentAuditEmpty: 'No agent actions recorded yet. Audit entries appear here when an MCP client connects.',
  aboutHeading: 'About Vela',
  aboutVersion: 'Vela version',
  aboutCef: 'CEF version',
  aboutChromium: 'Chromium version',
  aboutSandbox: 'Sandbox',
  aboutUpdates: 'Updates',
  aboutUpdatesCheck: 'Check for updates',
  aboutUpdatesDisabled: 'Disabled (no update repository configured)',
  aboutLicense: 'License',
  aboutThirdParty: 'Third-Party Notices',
  licensesHeading: 'Open-Source Licenses & Notices',
  backToAbout: 'Back to About Vela',
  shortcutsHeading: 'Keyboard Shortcuts',
  shortcutsDesc: 'Vela supports full keyboard navigation across tabs, toolbar, address bar, and web content.',
  welcomeHeading: 'Welcome to Vela',
  welcomeIntro: 'Choose your defaults before you start browsing. Everything can be changed later in Settings.',
  welcomeSkip: 'Skip',
  welcomeContinue: 'Start Browsing',
  welcomeNext: 'Continue',
  welcomeBack: 'Back',
  welcomeStepTheme: 'Appearance',
  welcomeStepPrivacy: 'Language & Privacy',
  welcomeStepChrome: 'Import from Chrome',
  welcomeThemeHint: 'Pick how Vela looks. Click a card to preview it live.',
  welcomeSystemDesc: 'Matches your Windows theme',
  welcomeLightDesc: 'Soft Porcelain light canvas',
  welcomeDarkDesc: 'Midnight Slate dark canvas',
  welcomeLangHint: 'Select your preferred interface language.',
  welcomePrivacyTitle: 'Private by default',
  welcomePrivacyNote: 'Brave Search (!d / !g bangs), EasyList & EasyPrivacy ad blocking, Cloudflare DoH, and HTTPS-first are enabled.',
  welcomeAgentOnNote: 'AI Agent MCP server is active on localhost.',
  welcomeAgentOffNote: 'AI Agent MCP server is off until enabled in Settings.',
  welcomeChromeHint: 'Bring your bookmarks from an existing Google Chrome profile.',
  welcomeChromeProfileLabel: 'Detected Chrome profile',
  welcomeChromeBookmarks: 'Import bookmarks',
  welcomeChromeBookmarksDesc: 'Copies http(s) bookmarks from the selected Chrome profile',
  welcomeChromeGoogle: 'Open Google Account sign-in',
  welcomeChromeGoogleDesc: 'Opens accounts.google.com in a new tab after setup',
  httpsHeading: 'Insecure HTTP Connection',
  httpsIntro: 'HTTPS-first mode paused navigation because this site does not use encryption.',
  httpsTarget: 'Target address:',
  httpsProceed: 'Continue to HTTP (this session)',
  crashHeading: 'This tab crashed',
  crashIsolation: 'Other tabs and your browser session remain unaffected.',
  crashPage: 'Page:',
  crashReload: 'Reload page',
  crashTips: 'If this keeps happening on the same site, try closing heavy tabs or restarting Vela in Safe Mode.',
  stSecGeneral: 'General',
  stSecPrivacy: 'Privacy & security',
  stSecAdblock: 'Ad blocking',
  stSecTabs: 'Tabs & memory',
  stSecAppearance: 'Appearance',
  stSearchEngine: 'Search engine',
  stSearchEngineDesc: 'Brave Search is the fast, ad-free default. Switch anytime or use !d / !g in the address bar.',
  stDefaultBrowser: 'Default browser',
  stDefaultBrowserActive: 'Default browser',
  stDefaultBrowserReg: 'Registered in Windows Default Apps',
  stDefaultBrowserNone: 'Not registered',
  stOpenWinApps: 'Open Windows Default Apps',
  stUpdateNotify: 'Update notifications',
  stUpdateNotifyDesc: 'Notify when a new Vela release is available',
  stChromeImport: 'Import from Google Chrome',
  stChromeImportDesc: 'Bring bookmarks into Vela or open Google sign-in from a local Chrome profile',
  stChromeNone: 'No local Google Chrome profiles detected',
  stProfile: 'Profile',
  stImportBtn: 'Import',
  stImportingBtn: 'Importing…',
  stHttpsFirst: 'HTTPS-first mode',
  stBlock3pCookies: 'Block third-party cookies',
  stSaveHistory: 'Save browsing history',
  stDoh: 'DNS-over-HTTPS (DoH)',
  stDohDesc: 'Encrypts DNS queries to bypass ISP/DNS blocking safely across all searches',
  stOff: 'Off',
  stProxy: 'Network proxy',
  stProxyDesc: 'Applied to all tabs & searches (localhost always bypassed)',
  stProxySystem: 'System',
  stProxyDirect: 'Direct',
  stProxyCustom: 'Custom',
  stProxyPac: 'PAC',
  stSave: 'Save',
  stSitePerms: 'Site permissions',
  stSitePermsDesc: 'Manage saved Camera, Microphone, Location, and Notification permissions per site',
  stSitePermsEmpty: 'No saved site permissions yet.',
  stPasswords: 'Saved accounts & passwords',
  stPasswordsDesc: 'Encrypted locally with Windows DPAPI for any domain (.com, .sch.id, .ac.id, etc.)',
  stPasswordsToggle: 'Enable local password autofill',
  stPasswordsEmpty: 'No saved passwords yet.',
  stPwOrigin: 'Site URL or domain (e.g. sso.school.sch.id)',
  stPwUser: 'Username or email',
  stPwPass: 'Password',
  stPwAdd: 'Add Account',
  stPwReveal: 'Show',
  stPwHide: 'Hide',
  stPwImportCsv: 'Import Chrome CSV',
  stRevoke: 'Revoke',
  stClearAll: 'Clear all',
  stAdblockRule: 'Built-in EasyList & EasyPrivacy',
  stSleepTimeout: 'Idle tab sleep timeout',
  stSleepDesc: 'minutes (0 disables sleeping)',
  stThemeDesc: 'Applies to Vela UI and website prefers-color-scheme.'
};

const ID: Strings = {
  appName: 'Vela',
  newtabTitle: 'Tab Baru - Vela',
  newtabTagline: 'Browser desktop bebas iklan, hemat memori, dan siap agen AI.',
  searchPlaceholder: 'Cari di web atau masukkan alamat...',
  searchButton: 'Buka',
  sandboxActive: 'Sandbox: AKTIF',
  sandboxOff: 'Sandbox: NONAKTIF',
  agentOn: 'Agen: AKTIF',
  agentOff: 'Agen: NONAKTIF',
  blockedSession: 'diblokir sesi ini',
  navBookmarks: 'Markah',
  navHistory: 'Riwayat',
  navDownloads: 'Unduhan',
  navSettings: 'Pengaturan',
  navAgent: 'Agen AI',
  navShortcuts: 'Pintasan',
  navAbout: 'Tentang',
  navLicenses: 'Lisensi',
  settingsTitle: 'Pengaturan',
  settingsSearch: 'Cari pengaturan...',
  settingsReset: 'Kembalikan bawaan',
  settingsResetConfirm: 'Kembalikan bagian ini ke pengaturan bawaan?',
  langLabel: 'Bahasa',
  themeLabel: 'Tema',
  themeSystem: 'Sistem',
  themeLight: 'Terang',
  themeDark: 'Gelap',
  emptyBookmarks: 'Belum ada markah. Tekan Ctrl+D di halaman mana saja untuk menyimpannya.',
  emptyHistory: 'Tidak ada riwayat penjelajahan.',
  emptyDownloads: 'Tidak ada unduhan pada sesi ini.',
  backToNewtab: 'Kembali ke Tab Baru',
  btnRemove: 'Hapus',
  btnCancel: 'Batal',
  btnOpenFile: 'Buka file',
  btnShowFolder: 'Tampilkan di folder',
  btnGoBack: 'Kembali',
  btnTryAgain: 'Coba lagi',
  bookmarksImportLabel: 'Impor markah HTML',
  bookmarksImportBtn: 'Impor',
  bookmarksAllFolders: 'Semua folder',
  historySearchPlaceholder: 'Cari riwayat...',
  historySearchBtn: 'Cari',
  historyDisable: 'Jeda riwayat',
  historyEnable: 'Aktifkan riwayat',
  historyClearLabel: 'Hapus riwayat:',
  historyClear1h: '1 jam terakhir',
  historyClear24h: '24 jam terakhir',
  historyClear7d: '7 hari terakhir',
  historyClearAll: 'Semua waktu',
  agentHeading: 'Panel Kontrol Agen AI',
  agentDesc: 'Server MCP Vela berjalan di localhost (127.0.0.1) dengan autentikasi token lokal dan dialog konfirmasi per domain, tanpa membuka eksekusi JavaScript bebas atau cookie.',
  agentEnable: 'Aktifkan Server Agen',
  agentDisable: 'Nonaktifkan Server Agen',
  agentCopyToken: 'Salin Token (hapus otomatis 30 detik)',
  agentPause: 'Jeda Tugas',
  agentResume: 'Lanjutkan Tugas',
  agentStopTask: 'Hentikan Tugas Saat Ini',
  agentKill: 'Kill Switch (Hentikan Server)',
  agentMcpHeading: 'Koneksi Klien MCP',
  agentDomainsHeading: 'Domain Diizinkan',
  agentDomainsEmpty: 'Belum ada domain yang diizinkan permanen. Domain baru selalu meminta konfirmasi lewat dialog native Windows.',
  agentAuditHeading: 'Log Audit Terbaru',
  agentAuditEmpty: 'Belum ada aksi agen yang tercatat. Entri audit muncul di sini saat klien MCP terhubung.',
  aboutHeading: 'Tentang Vela',
  aboutVersion: 'Versi Vela',
  aboutCef: 'Versi CEF',
  aboutChromium: 'Versi Chromium',
  aboutSandbox: 'Sandbox',
  aboutUpdates: 'Pembaruan',
  aboutUpdatesCheck: 'Periksa pembaruan',
  aboutUpdatesDisabled: 'Nonaktif (repositori pembaruan belum dikonfigurasi)',
  aboutLicense: 'Lisensi',
  aboutThirdParty: 'Pemberitahuan Pihak Ketiga',
  licensesHeading: 'Lisensi Sumber Terbuka & Pemberitahuan',
  backToAbout: 'Kembali ke Tentang Vela',
  shortcutsHeading: 'Pintasan Keyboard',
  shortcutsDesc: 'Vela mendukung navigasi keyboard penuh di seluruh tab, toolbar, bilah alamat, dan konten web.',
  welcomeHeading: 'Selamat Datang di Vela',
  welcomeIntro: 'Atur preferensi awal sebelum mulai menjelajah. Semua opsi dapat diubah kapan saja di Pengaturan.',
  welcomeSkip: 'Lewati',
  welcomeContinue: 'Mulai Menjelajah',
  welcomeNext: 'Lanjut',
  welcomeBack: 'Kembali',
  welcomeStepTheme: 'Tampilan',
  welcomeStepPrivacy: 'Bahasa & Privasi',
  welcomeStepChrome: 'Impor dari Chrome',
  welcomeThemeHint: 'Pilih tampilan Vela. Klik kartu untuk melihat pratinjau langsung.',
  welcomeSystemDesc: 'Mengikuti tema Windows Anda',
  welcomeLightDesc: 'Kanvas terang Soft Porcelain',
  welcomeDarkDesc: 'Kanvas gelap Midnight Slate',
  welcomeLangHint: 'Pilih bahasa antarmuka yang Anda gunakan.',
  welcomePrivacyTitle: 'Privat secara bawaan',
  welcomePrivacyNote: 'Brave Search (pintasan !d / !g), pemblokir iklan EasyList & EasyPrivacy, Cloudflare DoH, dan HTTPS-first sudah aktif.',
  welcomeAgentOnNote: 'Server MCP Agen AI aktif di localhost.',
  welcomeAgentOffNote: 'Server MCP Agen AI nonaktif sampai diaktifkan di Pengaturan.',
  welcomeChromeHint: 'Bawa markah Anda dari profil Google Chrome yang terpasang.',
  welcomeChromeProfileLabel: 'Profil Chrome terdeteksi',
  welcomeChromeBookmarks: 'Impor markah',
  welcomeChromeBookmarksDesc: 'Menyalin markah http(s) dari profil Chrome yang dipilih',
  welcomeChromeGoogle: 'Buka login Akun Google',
  welcomeChromeGoogleDesc: 'Membuka accounts.google.com di tab baru setelah setup',
  httpsHeading: 'Koneksi HTTP Tidak Aman',
  httpsIntro: 'Mode HTTPS-first menjeda navigasi karena situs ini tidak menggunakan enkripsi.',
  httpsTarget: 'Alamat tujuan:',
  httpsProceed: 'Lanjutkan ke HTTP (sesi ini)',
  crashHeading: 'Tab ini mengalami crash',
  crashIsolation: 'Tab lain dan sesi browser Anda tetap aman.',
  crashPage: 'Halaman:',
  crashReload: 'Muat ulang halaman',
  crashTips: 'Jika masalah ini terus terjadi di situs yang sama, coba tutup tab berat atau mulai ulang Vela dalam Safe Mode.',
  stSecGeneral: 'Umum',
  stSecPrivacy: 'Privasi & keamanan',
  stSecAdblock: 'Pemblokir iklan',
  stSecTabs: 'Tab & memori',
  stSecAppearance: 'Tampilan',
  stSearchEngine: 'Mesin pencari',
  stSearchEngineDesc: 'Brave Search cepat dan bebas iklan secara bawaan. Ubah kapan saja atau ketik !d / !g di bilah alamat.',
  stDefaultBrowser: 'Browser bawaan',
  stDefaultBrowserActive: 'Browser bawaan aktif',
  stDefaultBrowserReg: 'Terdaftar di Windows Default Apps',
  stDefaultBrowserNone: 'Belum terdaftar',
  stOpenWinApps: 'Buka Windows Default Apps',
  stUpdateNotify: 'Notifikasi pembaruan',
  stUpdateNotifyDesc: 'Beri tahu saat rilis Vela baru tersedia',
  stChromeImport: 'Impor dari Google Chrome',
  stChromeImportDesc: 'Bawa markah ke Vela atau buka login Google dari profil Chrome lokal',
  stChromeNone: 'Tidak ada profil Google Chrome lokal terdeteksi',
  stProfile: 'Profil',
  stImportBtn: 'Impor',
  stImportingBtn: 'Mengimpor…',
  stHttpsFirst: 'Mode HTTPS-first',
  stBlock3pCookies: 'Blokir cookie pihak ketiga',
  stSaveHistory: 'Simpan riwayat penjelajahan',
  stDoh: 'DNS-over-HTTPS (DoH)',
  stDohDesc: 'Mengenkripsi kueri DNS untuk melewati pemblokiran DNS/ISP secara aman',
  stOff: 'Nonaktif',
  stProxy: 'Proksi jaringan',
  stProxyDesc: 'Berlaku untuk semua tab & pencarian (localhost selalu dilewati)',
  stProxySystem: 'Sistem',
  stProxyDirect: 'Langsung',
  stProxyCustom: 'Kustom',
  stProxyPac: 'PAC',
  stSave: 'Simpan',
  stSitePerms: 'Izin situs',
  stSitePermsDesc: 'Kelola izin Kamera, Mikrofon, Lokasi, dan Notifikasi yang tersimpan per situs',
  stSitePermsEmpty: 'Belum ada izin situs yang tersimpan.',
  stPasswords: 'Akun & kata sandi tersimpan',
  stPasswordsDesc: 'Dienkripsi lokal dengan Windows DPAPI untuk semua domain (.com, .sch.id, .ac.id, dll.)',
  stPasswordsToggle: 'Aktifkan autofill kata sandi lokal',
  stPasswordsEmpty: 'Belum ada akun atau kata sandi tersimpan.',
  stPwOrigin: 'URL atau domain situs (mis. sso.sekolah.sch.id)',
  stPwUser: 'Username atau email',
  stPwPass: 'Kata sandi',
  stPwAdd: 'Tambah Akun',
  stPwReveal: 'Lihat',
  stPwHide: 'Tutup',
  stPwImportCsv: 'Impor CSV Chrome',
  stRevoke: 'Cabut',
  stClearAll: 'Hapus semua',
  stAdblockRule: 'EasyList & EasyPrivacy bawaan',
  stSleepTimeout: 'Batas waktu tidur tab diam',
  stSleepDesc: 'menit (0 menonaktifkan fitur tidur)',
  stThemeDesc: 'Berlaku untuk antarmuka Vela dan prefers-color-scheme situs web.'
};

export function t(locale: string): Strings {
  return locale === 'id' ? ID : EN;
}
