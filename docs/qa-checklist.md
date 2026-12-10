# Oxyn Stage 4 Manual QA Checklist (Top 20 Sites)

Mark each row `PASS` or `FAIL` after testing in a sandboxed release build (`target\release\bundle\oxyn-app.exe`).

| # | Category | Site / Flow | Expected Behavior | Status (PASS/FAIL) | Notes |
| --- | --- | --- | --- | --- | --- |
| 1 | Search | `https://duckduckgo.com` | Search, results, back/forward, no leftover ads | | |
| 2 | Video | `https://www.youtube.com` | Video playback, no pre-roll/overlay ads, audio prevents tab sleep | | |
| 3 | News | `https://www.theguardian.com` | Article renders cleanly, ad slots hidden, no breakage | | |
| 4 | News | `https://www.bbc.com` | Article + images load, tracking blocked | | |
| 5 | Code | `https://github.com` | Repo browsing, login flow, code view, `Ctrl+F` find | | |
| 6 | Docs | `https://doc.rust-lang.org` | Search, sidebar navigation, zoom `Ctrl +/-/0` | | |
| 7 | Reference | `https://en.wikipedia.org` | Fast load, links, context menu Open in New Tab | | |
| 8 | Maps | `https://www.openstreetmap.org` | Pan/zoom map, geolocation prompt (default deny) | | |
| 9 | Web Mail | `https://mail.proton.me` | Login page, compose/read (test cookie exceptions if needed) | | |
| 10 | Office/Docs | `https://docs.google.com` | Document view/edit, download export | | |
| 11 | Social/Forum | `https://news.ycombinator.com` | Thread navigation, bookmark `Ctrl+D` | | |
| 12 | Tech News | `https://techcrunch.com` | Heavy ad/tracker blocking without layout breakage | | |
| 13 | Dev Tools | `https://developer.mozilla.org` | Docs + interactive examples | | |
| 14 | Video | `https://vimeo.com` | Video player loads and plays smoothly | | |
| 15 | Banking-like Form | `https://httpbin.org/forms/post` | Form submission + AI confirmation gate when shared | | |
| 16 | HTTP Upgrade | `http://example.com` | Upgrades to `https://example.com` (HTTPS-first) | | |
| 17 | Bad HTTP/TLS | `http://neverssl.com` | Shows `oxyn://https-warning`, explicit proceed button works | | |
| 18 | Downloads | `https://ash-speed.hetzner.com/100MB.bin` | Progress in `oxyn://downloads`, cancel & open folder work | | |
| 19 | Permissions | `https://permission.site` | Camera/Mic/Geo/Notifications prompt & remember in `oxyn://settings` | | |
| 20 | Private Mode | `Ctrl+Shift+N` -> any site | No history saved, `[Private]` title, `AI` disabled | | |
