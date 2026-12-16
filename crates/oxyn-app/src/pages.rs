//! Stage 6 redesigned `vela://` internal pages built on `tokens.rs` and `icons.rs`.
//!
//! Strict CSP (`default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'`),
//! zero remote assets, zero tracking, full Light/Dark/High-Contrast parity.

use oxyn_core::{downloads::DownloadStatus, permissions::PermissionKind};

use crate::{
    icons::Icon,
    scheme::{BUNDLED_CHROMIUM_RELEASE_DATE, DEFAULT_CHROMIUM_STALE_DAYS, chromium_age_days},
    tabs::{self, SharedUiSnapshot},
    tokens::DesignTokens,
};

const THIRD_PARTY_NOTICES: &str = include_str!("../../../THIRD_PARTY_NOTICES.md");

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn safe_href(url: &str) -> String {
    let lower = url.trim_start().to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        esc(url)
    } else {
        "#".to_string()
    }
}

fn page_shell(is_dark: bool, title: &str, extra_css: &str, body: &str) -> String {
    let base = DesignTokens::for_dark(is_dark).to_css_document_base();
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>{base}{extra_css}</style></head><body>{body}</body></html>",
        title = esc(title),
    )
}

pub fn render_newtab(snap: &SharedUiSnapshot) -> String {
    let tr = crate::i18n::strings_for_code(&snap.locale);
    let sbx_badge = if snap.sandbox_active {
        format!("<span class=\"pill ok\">{} {}</span>", Icon::ShieldCheck.svg(13), esc(tr.sandbox_active))
    } else {
        format!("<span class=\"pill warn\">{} {}</span>", Icon::AlertTriangle.svg(13), esc(tr.sandbox_off))
    };
    let agent_badge = if snap.agent_on {
        format!("<a class=\"pill agent\" href=\"vela://agent\">{} {}</a>", Icon::Bot.svg(13), esc(tr.agent_on))
    } else {
        format!("<a class=\"pill\" href=\"vela://agent\">{} {}</a>", Icon::Bot.svg(13), esc(tr.agent_off))
    };
    let blocked_badge = format!(
        "<span class=\"pill\">{} {} blocked this session</span>",
        Icon::ShieldCheck.svg(13),
        snap.total_blocked_session
    );
    let safe_note = if snap.safe_mode {
        format!("<div class=\"banner warn\">{}</div>", esc(tr.about_safe_mode_note))
    } else {
        String::new()
    };

    let shortcuts = [
        ("vela://bookmarks", tr.nav_bookmarks, Icon::Bookmark),
        ("vela://history", tr.nav_history, Icon::History),
        ("vela://downloads", tr.nav_downloads, Icon::Download),
        ("vela://settings", tr.nav_settings, Icon::Settings),
        ("vela://agent", "AI Agent", Icon::Bot),
        ("vela://shortcuts", tr.shortcuts_label, Icon::Search),
        ("vela://about", tr.nav_about, Icon::Info),
    ];
    let mut grid = String::new();
    for (href, label, icon) in shortcuts {
        grid.push_str(&format!(
            "<a class=\"tile\" href=\"{href}\"><span class=\"tile-ic\">{ic}</span><span>{lbl}</span></a>",
            ic = icon.svg(18),
            lbl = esc(label)
        ));
    }

    let extra_css = "\
        .nt-wrap{max-width:740px;margin:48px auto 24px;display:flex;flex-direction:column;gap:20px}\
        .nt-head{display:flex;align-items:baseline;justify-content:space-between;gap:12px;flex-wrap:wrap}\
        .nt-brand{font-size:26px;font-weight:600;letter-spacing:-0.02em;margin:0}\
        .nt-sub{margin:0;color:var(--ox-text-secondary);font-size:13px}\
        .nt-search{display:flex;gap:8px;background:var(--ox-bg-surface);border:1px solid var(--ox-border-strong);\
        border-radius:10px;padding:6px 8px 6px 14px;align-items:center}\
        .nt-search:focus-within{border-color:var(--ox-accent);box-shadow:0 0 0 2px var(--ox-accent-subtle)}\
        .nt-search input{flex:1;border:none;background:transparent;padding:6px 4px;font-size:14px;outline:none}\
        .nt-search input:focus-visible{outline:none}\
        .nt-pills{display:flex;flex-wrap:wrap;gap:8px;align-items:center}\
        .pill.ok{border-color:var(--ox-success);color:var(--ox-success)}\
        .pill.warn{border-color:var(--ox-warning);color:var(--ox-warning)}\
        .pill.agent{border-color:var(--ox-agent-accent);background:var(--ox-agent-tint);color:var(--ox-agent-accent)}\
        .nt-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(130px,1fr));gap:10px}\
        .tile{display:flex;align-items:center;gap:10px;padding:12px 14px;border-radius:10px;\
        background:var(--ox-bg-surface);border:1px solid var(--ox-border-subtle);color:var(--ox-text-primary);\
        font-weight:500;text-decoration:none;transition:background var(--ox-motion-fast) ease,border-color var(--ox-motion-fast) ease}\
        .tile:hover{background:var(--ox-bg-hover);border-color:var(--ox-border-strong);text-decoration:none}\
        .tile-ic{display:inline-flex;color:var(--ox-text-secondary)}\
        .banner.warn{padding:10px 14px;border-radius:8px;border:1px solid var(--ox-warning);color:var(--ox-warning);background:var(--ox-bg-surface)}";

    let body = format!(
        "<main class=\"nt-wrap\">\
         <div class=\"nt-head\"><h1 class=\"nt-brand\">Oxyn</h1><p class=\"nt-sub\">{tagline}</p></div>\
         {safe_note}\
         <form class=\"nt-search\" id=\"nt-form\" data-tmpl=\"{tmpl}\">\
         <span class=\"tile-ic\">{search_ic}</span>\
         <input id=\"nt-q\" type=\"search\" placeholder=\"Search the web or enter an address...\" autofocus>\
         <button type=\"submit\" class=\"primary\">Go</button>\
         </form>\
         <div class=\"nt-pills\">{blocked_badge}{sbx_badge}{agent_badge}</div>\
         <section class=\"nt-grid\" aria-label=\"{sc_lbl}\">{grid}</section>\
         </main>\
         <script>(function(){{\
            var f=document.getElementById('nt-form');\
            if(!f)return;\
            f.addEventListener('submit',function(e){{\
                e.preventDefault();\
                var q=(document.getElementById('nt-q').value||'').trim();\
                if(!q)return;\
                if(/^https?:\\/\\//i.test(q)||/^oxyn:\\/\\//i.test(q)){{location.href=q;return;}}\
                if(q.indexOf(' ')===-1&&q.indexOf('.')>0){{location.href='https://'+q;return;}}\
                var t=f.dataset.tmpl||'https://duckduckgo.com/?q={{query}}';\
                location.href=t.replace('{{query}}',encodeURIComponent(q));\
            }});\
         }})();</script>",
        tagline = esc(tr.newtab_tagline),
        tmpl = esc(&snap.search_engine),
        search_ic = Icon::Search.svg(16),
        sc_lbl = esc(tr.shortcuts_label),
    );
    page_shell(snap.is_dark, tr.newtab_title, extra_css, &body)
}

pub fn render_settings(snap: &SharedUiSnapshot) -> String {
    let tr = crate::i18n::strings_for_code(&snap.locale);
    let perms = tabs::permissions_snapshot();
    let mut perm_rows = String::new();
    for (origin, map) in perms.entries {
        for (kind, dec) in map {
            let kind_key = match kind {
                PermissionKind::Camera => "camera",
                PermissionKind::Microphone => "microphone",
                PermissionKind::Geolocation => "geolocation",
                PermissionKind::Notifications => "notifications",
            };
            perm_rows.push_str(&format!(
                "<div class=\"row\"><div><code>{}</code> · {} ({:?})</div>\
                 <button class=\"oxyn-perm-remove\" data-origin=\"{}\" data-kind=\"{}\">{}</button></div>",
                esc(&origin),
                kind.label(),
                dec,
                esc(&origin),
                kind_key,
                esc(tr.btn_remove)
            ));
        }
    }
    if perm_rows.is_empty() {
        perm_rows.push_str(&format!("<p>{}</p>", esc(tr.settings_perms_empty)));
    }

    let allowlist_html = if snap.allowlist.is_empty() {
        "<p>No sites allowlisted. All websites have tracker &amp; ad blocking active.</p>".to_string()
    } else {
        let items: Vec<String> = snap
            .allowlist
            .iter()
            .map(|h| format!("<span class=\"pill\">{}</span>", esc(h)))
            .collect();
        format!("<p>{}</p>", items.join(" "))
    };

    let default_status = if snap.default_browser_active {
        "Default browser"
    } else if snap.default_browser_registered {
        "Registered in Windows Default Apps"
    } else {
        "Not registered"
    };
    let unregister_btn = if snap.default_browser_registered {
        " <button id=\"st-unreg-default\" type=\"button\">Remove Registration</button>"
    } else {
        ""
    };

    let sel = |cur: &str, v: &str| if cur == v { " selected" } else { "" };
    let chk = |b: bool| if b { " checked" } else { "" };

    let extra_css = "\
        .st-shell{max-width:1020px;margin:0 auto;display:grid;grid-template-columns:210px 1fr;gap:24px;align-items:start}\
        .st-nav{position:sticky;top:24px;display:flex;flex-direction:column;gap:4px}\
        .st-nav a{display:flex;align-items:center;gap:8px;padding:8px 12px;border-radius:8px;color:var(--ox-text-secondary);font-weight:500}\
        .st-nav a:hover{background:var(--ox-bg-hover);color:var(--ox-text-primary);text-decoration:none}\
        .st-top{display:flex;justify-content:space-between;align-items:center;gap:12px;margin-bottom:16px;flex-wrap:wrap}\
        .st-top input{min-width:260px}\
        .st-sec{background:var(--ox-bg-surface);border:1px solid var(--ox-border-subtle);border-radius:10px;padding:18px 20px;margin-bottom:16px}\
        .st-sec-head{display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;gap:8px}\
        .st-sec-head h2{margin:0}\
        .st-desc{font-size:12px;color:var(--ox-text-muted);margin:2px 0 0}\
        @media (max-width:760px){.st-shell{grid-template-columns:1fr}.st-nav{position:static;flex-direction:row;flex-wrap:wrap} }";

    let body = format!(
        "<div class=\"st-shell\">\
         <nav class=\"st-nav\" aria-label=\"Settings sections\">\
         <a href=\"#general\">{} General</a>\
         <a href=\"#privacy\">{} Privacy &amp; security</a>\
         <a href=\"#adblock\">{} Ad blocking</a>\
         <a href=\"#tabs\">{} Tabs &amp; memory</a>\
         <a href=\"#agent\">{} AI agent</a>\
         <a href=\"#downloads\">{} Downloads</a>\
         <a href=\"#appearance\">{} Appearance</a>\
         <a href=\"#about\">{} About</a>\
         </nav>\
         <main>\
         <div class=\"st-top\"><h1>{heading}</h1>\
         <input id=\"st-search\" type=\"search\" placeholder=\"Search settings...\"></div>\
         \
         <section class=\"st-sec\" id=\"general\">\
         <div class=\"st-sec-head\"><h2>General</h2><button class=\"st-reset\" data-sec=\"general\">Reset to defaults</button></div>\
         <div class=\"row st-item\"><div><strong>Search engine</strong><div class=\"st-desc\">Used when searching from the address bar or New Tab. Default: DuckDuckGo.</div></div>\
         <select class=\"st-select\" data-key=\"search_engine\">\
         <option value=\"https://duckduckgo.com/?q={{query}}\"{s_ddg}>DuckDuckGo</option>\
         <option value=\"https://www.startpage.com/do/search?q={{query}}\"{s_sp}>Startpage</option>\
         <option value=\"https://search.brave.com/search?q={{query}}\"{s_br}>Brave Search</option>\
         <option value=\"https://www.ecosia.org/search?q={{query}}\"{s_ec}>Ecosia</option>\
         <option value=\"https://kagi.com/search?q={{query}}\"{s_kg}>Kagi</option>\
         <option value=\"https://www.google.com/search?q={{query}}\"{s_gg}>Google</option>\
         </select></div>\
         <div class=\"row st-item\"><div><strong>Language / Bahasa</strong><div class=\"st-desc\">Interface language for menus and internal pages. Default: English.</div></div>\
         <select class=\"st-select\" data-key=\"locale\">\
         <option value=\"en\"{l_en}>English (en)</option>\
         <option value=\"id\"{l_id}>Bahasa Indonesia (id)</option>\
         </select></div>\
         <div class=\"row st-item\"><div><strong>Default browser</strong><div class=\"st-desc\">Opt-in HKCU registration only. Windows Settings lets you choose Vela without hijacking defaults. Status: <span class=\"pill\">{default_status}</span></div></div>\
         <div><button id=\"st-set-default\" type=\"button\">Open Windows Default Apps</button>{unregister_btn}</div></div>\
         <div class=\"row st-item\"><div><strong>Local data location</strong><div class=\"st-desc\">All settings, bookmarks, history, and crash reports stay on this device.</div></div>\
         <code>{data_dir}</code></div>\
         </section>\
         \
         <section class=\"st-sec\" id=\"privacy\">\
         <div class=\"st-sec-head\"><h2>Privacy &amp; security</h2><button class=\"st-reset\" data-sec=\"privacy\">Reset to defaults</button></div>\
         <div class=\"row st-item\"><div><strong>HTTPS-first mode</strong><div class=\"st-desc\">Upgrade connections to HTTPS and warn before loading unencrypted HTTP. Default: On.</div></div>\
         <input type=\"checkbox\" class=\"st-chk\" data-key=\"https_first\"{c_https}></div>\
         <div class=\"row st-item\"><div><strong>Block third-party cookies</strong><div class=\"st-desc\">Prevent cross-site tracking cookies while keeping first-party logins working. Default: On.</div></div>\
         <input type=\"checkbox\" class=\"st-chk\" data-key=\"block_third_party_cookies\"{c_3p}></div>\
         <div class=\"row st-item\"><div><strong>Save browsing history</strong><div class=\"st-desc\">Store visited pages locally for address bar suggestions and History. Default: On.</div></div>\
         <input type=\"checkbox\" class=\"st-chk\" data-key=\"history_enabled\"{c_hist}></div>\
         <div class=\"row st-item\"><div><strong>Clear browsing data on exit</strong><div class=\"st-desc\">Remove cookies, cache, and history automatically when Vela closes. Default: Off.</div></div>\
         <input type=\"checkbox\" class=\"st-chk\" data-key=\"clear_on_exit\"{c_clear}></div>\
         <div class=\"row st-item\"><div><strong>Clear browsing data now</strong><div class=\"st-desc\">Immediately removes local cookies, cache, and history.</div></div>\
         <button id=\"st-clear-now\">{clear_btn}</button></div>\
         <h3>Site permissions</h3>{perm_rows}\
         <p class=\"st-desc\" style=\"margin-top:12px\">{pw_note}</p>\
         </section>\
         \
         <section class=\"st-sec\" id=\"adblock\">\
         <div class=\"st-sec-head\"><h2>Ad blocking</h2><button class=\"st-reset\" data-sec=\"adblock\">Reset to defaults</button></div>\
         <div class=\"row st-item\"><div><strong>Built-in EasyList &amp; EasyPrivacy</strong><div class=\"st-desc\">Blocks ads, trackers, and tracking URL parameters locally. Default: On.</div></div>\
         <input type=\"checkbox\" class=\"st-chk\" data-key=\"adblock_enabled\"{c_ab}></div>\
         <div style=\"margin-top:10px\"><strong>Allowlisted sites</strong>{allowlist_html}</div>\
         </section>\
         \
         <section class=\"st-sec\" id=\"tabs\">\
         <div class=\"st-sec-head\"><h2>Tabs &amp; memory</h2><button class=\"st-reset\" data-sec=\"tabs\">Reset to defaults</button></div>\
         <div class=\"row st-item\"><div><strong>Idle tab sleep timeout (seconds)</strong><div class=\"st-desc\">Unloads idle background tabs to save RAM; pinned and audio tabs stay awake. Default: 600s.</div></div>\
         <input type=\"text\" class=\"st-num\" data-key=\"sleep_timeout_secs\" value=\"{sleep_s}\" style=\"width:96px\"></div>\
         <div class=\"row st-item\"><div><strong>Memory-pressure sleep threshold (%)</strong><div class=\"st-desc\">Proactively sleep oldest idle tab when system RAM exceeds this percentage (0 disables). Default: 80%.</div></div>\
         <input type=\"text\" class=\"st-num\" data-key=\"memory_pressure_sleep_pct\" value=\"{mem_pct}\" style=\"width:96px\"></div>\
         </section>\
         \
         <section class=\"st-sec\" id=\"agent\">\
         <div class=\"st-sec-head\"><h2>AI agent</h2><button class=\"st-reset\" data-sec=\"agent\">Reset to defaults</button></div>\
         <div class=\"row st-item\"><div><strong>Local MCP server</strong><div class=\"st-desc\">Off by default. Binds strictly to 127.0.0.1:{agent_port} with native confirmations and Kill Switch.</div></div>\
         <a href=\"vela://agent\"><button type=\"button\">Open Agent Panel</button></a></div>\
         </section>\
         \
         <section class=\"st-sec\" id=\"downloads\">\
         <div class=\"st-sec-head\"><h2>Downloads</h2></div>\
         <div class=\"row st-item\"><div><strong>Downloads manager</strong><div class=\"st-desc\">Filenames are sanitized against path traversal; agent downloads require confirmation.</div></div>\
         <a href=\"vela://downloads\"><button type=\"button\">Open Downloads</button></a></div>\
         </section>\
         \
         <section class=\"st-sec\" id=\"appearance\">\
         <div class=\"st-sec-head\"><h2>Appearance</h2><button class=\"st-reset\" data-sec=\"appearance\">Reset to defaults</button></div>\
         <div class=\"row st-item\"><div><strong>Theme</strong><div class=\"st-desc\">Follows Windows Light/Dark by default; High Contrast overrides automatically.</div></div>\
         <select class=\"st-select\" data-key=\"theme\">\
         <option value=\"system\"{t_sys}>System default</option>\
         <option value=\"light\"{t_lgt}>Light</option>\
         <option value=\"dark\"{t_drk}>Dark</option>\
         </select></div>\
         </section>\
         \
         <section class=\"st-sec\" id=\"about\">\
         <div class=\"st-sec-head\"><h2>About</h2></div>\
         <div class=\"row st-item\"><div><strong>Vela {ver}</strong><div class=\"st-desc\">Windows CEF sandbox: {sbx}. License: MPL-2.0.</div></div>\
         <div><a href=\"vela://about\"><button type=\"button\">About</button></a> \
         <a href=\"vela://licenses\"><button type=\"button\">Licenses</button></a></div></div>\
         </section>\
         </main></div>\
         <script>(function(){{\
            function save(k,v){{return fetch('vela://api/settings/set?key='+encodeURIComponent(k)+'&value='+encodeURIComponent(v),{{method:'POST'}}).then(function(){{if(k==='theme'||k==='locale')setTimeout(function(){{location.reload();}},120);}});}}\
            document.querySelectorAll('.st-select').forEach(function(el){{el.addEventListener('change',function(){{save(el.dataset.key,el.value);}});}});\
            document.querySelectorAll('.st-chk').forEach(function(el){{el.addEventListener('change',function(){{save(el.dataset.key,el.checked?'true':'false');}});}});\
            document.querySelectorAll('.st-num').forEach(function(el){{el.addEventListener('change',function(){{save(el.dataset.key,el.value);}});}});\
            document.querySelectorAll('.st-reset').forEach(function(btn){{btn.addEventListener('click',function(){{fetch('vela://api/settings/reset?section='+encodeURIComponent(btn.dataset.sec),{{method:'POST'}}).then(function(){{setTimeout(function(){{location.reload();}},120);}});}});}});\
            var clr=document.getElementById('st-clear-now');\
            if(clr)clr.addEventListener('click',function(){{fetch('vela://api/privacy/clear',{{method:'POST'}}).then(function(){{alert('{clear_done}');}});}});\
            var defBtn=document.getElementById('st-set-default');\
            if(defBtn)defBtn.addEventListener('click',function(){{fetch('vela://api/default-browser/register',{{method:'POST'}}).then(function(){{setTimeout(function(){{location.reload();}},350);}});}});\
            var unregBtn=document.getElementById('st-unreg-default');\
            if(unregBtn)unregBtn.addEventListener('click',function(){{fetch('vela://api/default-browser/unregister',{{method:'POST'}}).then(function(){{setTimeout(function(){{location.reload();}},250);}});}});\
            document.querySelectorAll('.oxyn-perm-remove').forEach(function(btn){{btn.addEventListener('click',function(){{fetch('vela://api/permissions/remove?origin='+encodeURIComponent(btn.dataset.origin)+'&kind='+encodeURIComponent(btn.dataset.kind),{{method:'POST'}}).then(function(){{location.reload();}});}});}});\
            var q=document.getElementById('st-search');\
            if(q)q.addEventListener('input',function(){{var term=q.value.trim().toLowerCase();document.querySelectorAll('.st-item').forEach(function(r){{r.style.display=!term||r.textContent.toLowerCase().indexOf(term)>=0?'':'none';}});}});\
         }})();</script>",
        Icon::Settings.svg(15),
        Icon::Lock.svg(15),
        Icon::ShieldCheck.svg(15),
        Icon::Moon.svg(15),
        Icon::Bot.svg(15),
        Icon::Download.svg(15),
        Icon::Home.svg(15),
        Icon::Info.svg(15),
        heading = esc(tr.nav_settings),
        s_ddg = sel(&snap.search_engine, "https://duckduckgo.com/?q={query}"),
        s_sp = sel(&snap.search_engine, "https://www.startpage.com/do/search?q={query}"),
        s_br = sel(&snap.search_engine, "https://search.brave.com/search?q={query}"),
        s_ec = sel(&snap.search_engine, "https://www.ecosia.org/search?q={query}"),
        s_kg = sel(&snap.search_engine, "https://kagi.com/search?q={query}"),
        s_gg = sel(&snap.search_engine, "https://www.google.com/search?q={query}"),
        l_en = sel(&snap.locale, "en"),
        l_id = sel(&snap.locale, "id"),
        default_status = esc(default_status),
        unregister_btn = unregister_btn,
        data_dir = esc(&snap.data_dir),
        c_https = chk(snap.https_first),
        c_3p = chk(snap.block_third_party_cookies),
        c_hist = chk(snap.history_enabled),
        c_clear = chk(snap.clear_on_exit),
        clear_btn = esc(tr.settings_clear_btn),
        clear_done = esc(tr.settings_clear_done),
        pw_note = esc(tr.settings_passwords_note),
        c_ab = chk(snap.adblock_enabled),
        sleep_s = snap.sleep_timeout_secs,
        mem_pct = snap.memory_pressure_sleep_pct,
        agent_port = snap.agent_port,
        t_sys = sel(&snap.theme_mode, "system"),
        t_lgt = sel(&snap.theme_mode, "light"),
        t_drk = sel(&snap.theme_mode, "dark"),
        ver = env!("CARGO_PKG_VERSION"),
        sbx = if snap.sandbox_active { "ACTIVE" } else { "OFF" },
    );
    page_shell(snap.is_dark, tr.settings_title, extra_css, &body)
}

pub fn render_agent(snap: &SharedUiSnapshot) -> String {
    let entries = tabs::recent_audit_entries(20);
    let audit_html = if entries.is_empty() {
        "<p>No agent actions recorded yet. Audit entries appear here when an MCP client connects.</p>".to_string()
    } else {
        let mut s = String::new();
        for line in entries.iter().rev() {
            s.push_str(&format!("<div class=\"audit-line\"><code>{}</code></div>", esc(line)));
        }
        s
    };
    let domains_html = if snap.agent_allowed_domains.is_empty() {
        "<p>No permanently allowed domains. New domains always prompt via a native Windows dialog.</p>".to_string()
    } else {
        snap.agent_allowed_domains
            .iter()
            .map(|d| format!("<span class=\"pill\">{}</span>", esc(d)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let status_pill = if snap.agent_on {
        format!(
            "<span class=\"pill\" style=\"border-color:var(--ox-agent-accent);background:var(--ox-agent-tint);color:var(--ox-agent-accent)\">{} Running on 127.0.0.1:{}</span>",
            Icon::Bot.svg(13),
            snap.agent_port
        )
    } else {
        format!("<span class=\"pill\">{} Off (default)</span>", Icon::Bot.svg(13))
    };

    let extra_css = "\
        .ag-actions{display:flex;flex-wrap:wrap;gap:8px;margin:14px 0}\
        .audit-line{padding:6px 0;border-bottom:1px solid var(--ox-border-subtle);word-break:break-all;font-size:12px}\
        pre{background:var(--ox-bg-subtle);border:1px solid var(--ox-border-subtle);border-radius:8px;padding:12px;overflow:auto;font-family:'Cascadia Mono','Consolas',monospace;font-size:12px}";

    let body = format!(
        "<div class=\"card\">\
         <h1>{} AI Agent Control Panel</h1>\
         <p>Oxyn's MCP server is strictly localhost-only, off by default, and never exposes arbitrary JavaScript execution or cookies.</p>\
         <div>{status_pill}</div>\
         <div class=\"ag-actions\">\
         <button class=\"primary ag-op\" data-op=\"toggle\">{toggle_lbl}</button>\
         <button class=\"ag-op\" data-op=\"copy_token\">Copy Token (30s auto-clear)</button>\
         <button class=\"ag-op\" data-op=\"pause\">{pause_lbl}</button>\
         <button class=\"ag-op\" data-op=\"stop\">Stop Current Task</button>\
         <button class=\"danger ag-op\" data-op=\"kill\">Kill Switch (Stop Server)</button>\
         </div>\
         <h2>MCP Client Connection</h2>\
         <p>Point Claude Code, Cursor, or any MCP client to <code>oxyn-mcp-stdio.exe</code> (or Streamable HTTP at <code>http://127.0.0.1:{port}/mcp</code> with Bearer token).</p>\
         <pre>{{\n  \"mcpServers\": {{\n    \"oxyn\": {{ \"command\": \"oxyn-mcp-stdio.exe\" }}\n  }}\n}}</pre>\
         <h2>Allowed Domains</h2>\
         <div>{domains_html}</div>\
         <h2>Recent Audit Log (last 20)</h2>\
         {audit_html}\
         </div>\
         <script>(function(){{\
            document.querySelectorAll('.ag-op').forEach(function(b){{\
                b.addEventListener('click',function(){{\
                    fetch('vela://api/agent/action?op='+encodeURIComponent(b.dataset.op),{{method:'POST'}}).then(function(){{setTimeout(function(){{location.reload();}},200);}});\
                }});\
            }});\
         }})();</script>",
        Icon::Bot.svg(20),
        toggle_lbl = if snap.agent_on { "Disable Agent Server" } else { "Enable Agent Server" },
        pause_lbl = if snap.agent_task_paused { "Resume Task" } else { "Pause Task" },
        port = snap.agent_port,
    );
    page_shell(snap.is_dark, "AI Agent - Vela", extra_css, &body)
}

pub fn render_error(snap: &SharedUiSnapshot, kind: &str, url: &str, detail: &str) -> String {
    let safe_url = esc(url);
    let safe_detail = esc(detail);
    let (title, heading, summary, show_cert_advanced) = match kind {
        "offline" => (
            "No Internet - Vela",
            "You appear to be offline",
            "Vela could not reach the network. Check your Wi-Fi or Ethernet connection and try again.",
            false,
        ),
        "dns" => (
            "Site Not Found - Vela",
            "This site can't be reached",
            "The domain name could not be resolved. Check the spelling of the address or your DNS settings.",
            false,
        ),
        "cert" => (
            "Certificate Error - Vela",
            "Your connection is not private",
            "The site's TLS certificate could not be verified. Attackers may be trying to intercept your connection.",
            true,
        ),
        "policy" => (
            "Blocked by Policy - Vela",
            "Navigation blocked by Vela security policy",
            "This request was blocked to protect your session or local privacy boundaries.",
            false,
        ),
        _ => (
            "Page Load Error - Vela",
            "Unable to load this page",
            "An unexpected network or page error interrupted loading.",
            false,
        ),
    };
    let reload_btn = if url.starts_with("http://") || url.starts_with("https://") {
        format!("<a href=\"{safe_url}\"><button class=\"primary\">Try again</button></a>")
    } else {
        String::new()
    };
    let advanced_block = if show_cert_advanced {
        "<details style=\"margin-top:16px\"><summary style=\"cursor:pointer;color:var(--ox-text-secondary)\">Advanced (not recommended)</summary>\
         <p style=\"margin-top:8px;color:var(--ox-danger)\"><strong>Warning:</strong> Certificate errors usually indicate a misconfigured server, captive portal, or active man-in-the-middle attack. Vela does not allow blind click-through bypasses for invalid TLS certificates.</p></details>"
    } else {
        ""
    };
    let body = format!(
        "<div class=\"card\">\
         <h1>{} {heading}</h1>\
         <p>{summary}</p>\
         <p>Address: <code>{safe_url}</code></p>\
         {detail_p}\
         <div style=\"display:flex;gap:8px;margin-top:16px\">\
         <button id=\"err-back\">Go Back</button>{reload_btn}\
         <a href=\"vela://newtab\"><button>New Tab</button></a>\
         </div>\
         {advanced_block}\
         </div>\
         <script>(function(){{var b=document.getElementById('err-back');if(b)b.addEventListener('click',function(){{history.back();}});}})();</script>",
        Icon::AlertTriangle.svg(20),
        detail_p = if safe_detail.is_empty() {
            String::new()
        } else {
            format!("<p style=\"font-size:12px\">Details: <code>{safe_detail}</code></p>")
        },
    );
    page_shell(snap.is_dark, title, "", &body)
}

pub fn render_licenses(snap: &SharedUiSnapshot) -> String {
    let body = format!(
        "<div class=\"card\">\
         <h1>{} Open-Source Licenses &amp; Notices</h1>\
         <p><a href=\"vela://about\">Back to About Vela</a></p>\
         <pre style=\"white-space:pre-wrap;font-family:'Cascadia Mono','Consolas',monospace;font-size:12px;background:var(--ox-bg-subtle);padding:14px;border-radius:8px;border:1px solid var(--ox-border-subtle)\">{}</pre>\
         </div>",
        Icon::Info.svg(20),
        esc(THIRD_PARTY_NOTICES),
    );
    page_shell(snap.is_dark, "Licenses - Vela", "", &body)
}

pub fn render_shortcuts(snap: &SharedUiSnapshot) -> String {
    let rows = [
        ("Ctrl+T", "Open a new tab"),
        ("Ctrl+W", "Close current tab"),
        ("Ctrl+Shift+T", "Reopen last closed tab"),
        ("Ctrl+Shift+A", "Search open and recently closed tabs"),
        ("Ctrl+Tab / Ctrl+1..9", "Switch between open tabs"),
        ("Ctrl+Shift+P", "Pin or unpin active tab"),
        ("Ctrl+L", "Focus address bar"),
        ("Ctrl+D", "Bookmark current page"),
        ("Ctrl+P", "Print current page"),
        ("Ctrl+Shift+S", "Save current page as PDF"),
        ("Ctrl+F / Esc", "Find in page / close find bar"),
        ("F5", "Reload current page"),
        ("F6 / Shift+F6", "Cycle keyboard focus across chrome and page"),
        ("F11", "Toggle fullscreen"),
        ("Ctrl+Shift+N", "Open Private Window (agent disabled)"),
        ("Ctrl+Shift+E", "Toggle tracker blocker on current site"),
        ("Ctrl+Shift+K", "AI Agent Kill Switch (immediate stop)"),
        ("Ctrl+/", "Open this keyboard shortcuts guide"),
    ];
    let mut list = String::new();
    for (k, d) in rows {
        list.push_str(&format!(
            "<div class=\"row\"><span>{d}</span><code>{k}</code></div>"
        ));
    }
    let body = format!(
        "<div class=\"card\">\
         <h1>{} Keyboard Shortcuts</h1>\
         <p>Vela supports full keyboard navigation across tabs, toolbar, address bar, and web content.</p>\
         {list}\
         <p style=\"margin-top:16px\"><a href=\"vela://newtab\">Back to New Tab</a></p>\
         </div>",
        Icon::Search.svg(20),
    );
    page_shell(snap.is_dark, "Keyboard Shortcuts - Vela", "", &body)
}

pub fn render_welcome(snap: &SharedUiSnapshot) -> String {
    let tr = crate::i18n::strings_for_code(&snap.locale);
    let extra_css = "\
        .wk-head{display:flex;justify-content:space-between;align-items:center;margin-bottom:12px}\
        .wk-step{padding:14px 0;border-top:1px solid var(--ox-border-subtle)}\
        .wk-opts{display:flex;flex-wrap:wrap;gap:8px;margin-top:8px}\
        .wk-opt{display:inline-flex;align-items:center;gap:6px;padding:7px 12px;border-radius:8px;border:1px solid var(--ox-border-strong);background:var(--ox-bg-subtle);cursor:pointer}";
    let body = format!(
        "<div class=\"card\">\
         <div class=\"wk-head\"><h1>{heading}</h1><button id=\"wk-skip\">Skip</button></div>\
         <p>{intro}</p>\
         <div class=\"wk-step\">\
         <h2>1. Choose theme</h2>\
         <p>Follows Windows Light/Dark automatically unless you prefer a fixed theme.</p>\
         <div class=\"wk-opts\">\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"theme\" value=\"system\" checked> System</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"theme\" value=\"light\"> Light</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"theme\" value=\"dark\"> Dark</label>\
         </div></div>\
         <div class=\"wk-step\">\
         <h2>2. {search_h}</h2>\
         <p>{search_n}</p>\
         <div class=\"wk-opts\">\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"eng\" value=\"duckduckgo\" checked> DuckDuckGo</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"eng\" value=\"startpage\"> Startpage</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"eng\" value=\"brave\"> Brave Search</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"eng\" value=\"ecosia\"> Ecosia</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"eng\" value=\"kagi\"> Kagi</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"eng\" value=\"google\"> Google</label>\
         </div></div>\
         <div class=\"wk-step\">\
         <h2>3. Privacy defaults &amp; Language</h2>\
         <p>EasyList/EasyPrivacy ad blocking, third-party cookie blocking, and HTTPS-first are <strong>ON</strong>. The AI agent server is <strong>OFF by default</strong> and never sends data to external servers.</p>\
         <div class=\"wk-opts\">\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"loc\" value=\"en\" checked> English</label>\
         <label class=\"wk-opt\"><input type=\"radio\" name=\"loc\" value=\"id\"> Bahasa Indonesia</label>\
         </div></div>\
         <div style=\"margin-top:18px\"><button class=\"primary\" id=\"wk-go\">{cont}</button></div>\
         </div>\
         <script>(function(){{\
            function finish(skip){{\
                var eng=skip?'duckduckgo':(document.querySelector('input[name=eng]:checked')||{{value:'duckduckgo'}}).value;\
                var loc=skip?'en':(document.querySelector('input[name=loc]:checked')||{{value:'en'}}).value;\
                var th=skip?'system':(document.querySelector('input[name=theme]:checked')||{{value:'system'}}).value;\
                fetch('vela://api/settings/set?key=theme&value='+encodeURIComponent(th),{{method:'POST'}})\
                  .then(function(){{return fetch('vela://api/welcome/complete?engine='+encodeURIComponent(eng)+'&locale='+encodeURIComponent(loc),{{method:'POST'}});}})\
                  .then(function(){{location.href='vela://newtab';}});\
            }}\
            var g=document.getElementById('wk-go');if(g)g.addEventListener('click',function(){{finish(false);}});\
            var s=document.getElementById('wk-skip');if(s)s.addEventListener('click',function(){{finish(true);}});\
         }})();</script>",
        heading = esc(tr.welcome_heading),
        intro = esc(tr.welcome_intro),
        search_h = esc(tr.welcome_search_heading),
        search_n = esc(tr.welcome_search_note),
        cont = esc(tr.welcome_continue),
    );
    page_shell(snap.is_dark, tr.welcome_title, extra_css, &body)
}

pub fn render_about_enhanced(snap: &SharedUiSnapshot, update_enabled: bool) -> String {
    let tr = crate::i18n::strings_for_code(&snap.locale);
    let oxyn_ver = env!("CARGO_PKG_VERSION");
    let cef_ver = format!(
        "{}.{}.{}",
        cef::sys::CEF_VERSION_MAJOR,
        cef::sys::CEF_VERSION_MINOR,
        cef::sys::CEF_VERSION_PATCH
    );
    let chrome_ver = format!(
        "{}.{}.{}.{}",
        cef::sys::CHROME_VERSION_MAJOR,
        cef::sys::CHROME_VERSION_MINOR,
        cef::sys::CHROME_VERSION_BUILD,
        cef::sys::CHROME_VERSION_PATCH
    );
    let sbx = if snap.sandbox_active { "ACTIVE" } else { "OFF" };
    let age_note = match chromium_age_days() {
        Some(days) if days > DEFAULT_CHROMIUM_STALE_DAYS => format!(
            "<p style=\"color:var(--ox-danger)\"><strong>Security Warning:</strong> Bundled Chromium is {days} days old (&gt; {DEFAULT_CHROMIUM_STALE_DAYS} days).</p>"
        ),
        Some(days) => format!(
            "<div class=\"row\"><span>Chromium release date</span><code>{BUNDLED_CHROMIUM_RELEASE_DATE} ({days} days old)</code></div>"
        ),
        None => String::new(),
    };
    let updates_ui = if update_enabled {
        format!(
            "<div class=\"row\"><span>{lbl}</span><div><button id=\"oxyn-upd-check\">{btn}</button> <span id=\"oxyn-upd-res\"></span></div></div>\
             <script>(function(){{var b=document.getElementById('oxyn-upd-check');var r=document.getElementById('oxyn-upd-res');if(b)b.addEventListener('click',function(){{b.disabled=true;r.textContent='Checking...';fetch('vela://api/update/check',{{method:'POST'}}).then(function(){{var n=0;var t=setInterval(function(){{n++;fetch('vela://api/update/status',{{method:'POST'}}).then(function(x){{return x.json();}}).then(function(s){{if(s.checking||(s.idle&&n<3))return;clearInterval(t);b.disabled=false;if(s.error)r.textContent='Failed: '+s.error;else if(s.update_available)r.textContent='New: '+s.latest_version;else r.textContent='Up to date ('+s.latest_version+')';}});if(n>=20){{clearInterval(t);b.disabled=false;r.textContent='Timed out.';}} }},1000);}});}});}})();</script>",
            lbl = esc(tr.about_updates_label),
            btn = esc(tr.about_updates_check),
        )
    } else {
        format!(
            "<div class=\"row\"><span>{lbl}</span><span style=\"font-size:12px;color:var(--ox-text-muted)\">{msg}</span></div>",
            lbl = esc(tr.about_updates_label),
            msg = esc(tr.about_updates_disabled),
        )
    };
    let body = format!(
        "<div class=\"card\">\
         <h1>{} {heading}</h1>\
         <div class=\"row\"><span>{ver_lbl}</span><code>{oxyn_ver}</code></div>\
         <div class=\"row\"><span>{cef_lbl}</span><code>{cef_ver}</code></div>\
         <div class=\"row\"><span>{chr_lbl}</span><code>{chrome_ver}</code></div>\
         {age_note}\
         <div class=\"row\"><span>{sbx_lbl}</span><code>{sbx}</code></div>\
         {updates_ui}\
         <div class=\"row\"><span>{lic_lbl}</span><div><code>MPL-2.0</code> · <a href=\"vela://licenses\">Third-Party Notices</a></div></div>\
         <div class=\"row\"><span>Shortcuts &amp; Help</span><a href=\"vela://shortcuts\">Keyboard Shortcuts (Ctrl+/)</a></div>\
         </div>",
        Icon::Info.svg(20),
        heading = esc(tr.about_heading),
        ver_lbl = esc(tr.about_version_label),
        cef_lbl = esc(tr.about_cef_label),
        chr_lbl = esc(tr.about_chromium_label),
        sbx_lbl = esc(tr.about_sandbox_label),
        lic_lbl = esc(tr.about_license_label),
    );
    page_shell(snap.is_dark, tr.about_title, "", &body)
}

#[allow(dead_code)]
pub fn render_downloads_clean(snap: &SharedUiSnapshot) -> String {
    let tr = crate::i18n::strings_for_code(&snap.locale);
    let list = tabs::downloads_snapshot();
    let mut rows = String::new();
    for d in list {
        let status_str = match d.status {
            DownloadStatus::InProgress => d
                .progress_percent()
                .map(|p| format!("{} ({p}%)", tr.downloads_in_progress.trim_end_matches("...")))
                .unwrap_or_else(|| tr.downloads_in_progress.to_string()),
            DownloadStatus::Completed => tr.downloads_completed.to_string(),
            DownloadStatus::Cancelled => tr.downloads_cancelled.to_string(),
            DownloadStatus::Blocked => tr.downloads_blocked.to_string(),
        };
        let actions = match d.status {
            DownloadStatus::InProgress => format!(
                "<button onclick=\"fetch('vela://api/downloads/cancel?id={}',{{method:'POST'}}).then(()=>location.reload())\">{}</button>",
                d.id,
                esc(tr.btn_cancel)
            ),
            DownloadStatus::Completed => format!(
                "<button onclick=\"fetch('vela://api/downloads/open?id={}',{{method:'POST'}})\">{}</button> \
                 <button onclick=\"fetch('vela://api/downloads/folder?id={}',{{method:'POST'}})\">{}</button>",
                d.id,
                esc(tr.btn_open_file),
                d.id,
                esc(tr.btn_show_folder)
            ),
            _ => String::new(),
        };
        rows.push_str(&format!(
            "<div class=\"row\"><div><strong>{}</strong><div style=\"font-size:12px;color:var(--ox-text-muted)\">{} · {}</div></div><div>{}</div></div>",
            esc(&d.file_name),
            esc(&status_str),
            esc(&d.url),
            actions
        ));
    }
    if rows.is_empty() {
        rows.push_str(&format!(
            "<div style=\"padding:24px 0;text-align:center;color:var(--ox-text-muted)\">{}<p>{}</p></div>",
            Icon::Download.svg(24),
            esc(tr.downloads_empty)
        ));
    }
    let body = format!(
        "<div class=\"card\"><h1>{} {}</h1>{rows}</div>",
        Icon::Download.svg(20),
        esc(tr.nav_downloads),
    );
    page_shell(snap.is_dark, tr.downloads_title, "", &body)
}

#[allow(dead_code)]
pub fn render_bookmarks_clean(snap: &SharedUiSnapshot) -> String {
    let tr = crate::i18n::strings_for_code(&snap.locale);
    let items = tabs::bookmarks_snapshot();
    let mut rows = String::new();
    for b in items {
        rows.push_str(&format!(
            "<div class=\"row bm-row\"><div><a href=\"{u}\">{t}</a><div style=\"font-size:12px;color:var(--ox-text-muted)\">{u}</div></div>\
             <button onclick=\"fetch('vela://api/bookmarks/remove?id={id}',{{method:'POST'}}).then(()=>location.reload())\">{rm}</button></div>",
            id = b.id,
            u = safe_href(&b.url),
            t = esc(&b.title),
            rm = esc(tr.btn_remove),
        ));
    }
    if rows.is_empty() {
        rows.push_str(&format!(
            "<div style=\"padding:24px 0;text-align:center;color:var(--ox-text-muted)\">{}<p>{}</p></div>",
            Icon::Bookmark.svg(24),
            esc(tr.bookmarks_empty)
        ));
    }
    let body = format!(
        "<div class=\"card\">\
         <div style=\"display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;margin-bottom:12px\">\
         <h1 style=\"margin:0\">{} {}</h1>\
         <input id=\"bm-q\" type=\"search\" placeholder=\"Filter bookmarks...\"></div>\
         <p>{imp_lbl} <input type=\"file\" id=\"imp\" accept=\".html,.htm\"> \
         <button onclick=\"const f=document.getElementById('imp').files[0];if(!f)return;f.text().then(t=>fetch('vela://api/bookmarks/import',{{method:'POST',body:t}}).then(()=>location.reload()))\">{imp_btn}</button></p>\
         {rows}</div>\
         <script>(function(){{var q=document.getElementById('bm-q');if(q)q.addEventListener('input',function(){{var t=q.value.trim().toLowerCase();document.querySelectorAll('.bm-row').forEach(function(r){{r.style.display=!t||r.textContent.toLowerCase().indexOf(t)>=0?'':'none';}});}});}})();</script>",
        Icon::Bookmark.svg(20),
        esc(tr.nav_bookmarks),
        imp_lbl = esc(tr.bookmarks_import_label),
        imp_btn = esc(tr.bookmarks_import_btn),
    );
    page_shell(snap.is_dark, tr.bookmarks_title, "", &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_stage6_pages_render_cleanly_in_light_and_dark() {
        for is_dark in [false, true] {
            let snap = SharedUiSnapshot {
                is_dark,
                sandbox_active: true,
                ..SharedUiSnapshot::default()
            };
            for html in [
                render_newtab(&snap),
                render_settings(&snap),
                render_agent(&snap),
                render_error(&snap, "cert", "https://bad.example/", "ERR_CERT_AUTHORITY_INVALID"),
                render_licenses(&snap),
                render_shortcuts(&snap),
                render_welcome(&snap),
                render_about_enhanced(&snap, false),
            ] {
                assert!(html.contains("--ox-bg-canvas:"));
                assert!(!html.contains("{{"));
                assert!(!html.contains("}}"));
            }
        }
    }
}
