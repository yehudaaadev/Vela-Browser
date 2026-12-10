# Changelog

All notable changes to Oxyn are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Owner-drawn Win32 top chrome with security indicator (`HTTPS`/`HTTP`/`Oxyn`), compact menu, always-visible AI status/kill switch, and Windows Light/Dark theme support.
- Trusted `oxyn://` internal pages (`newtab`, `about`, `bookmarks`, `history`, `downloads`, `settings`) with strict CSP and origin isolation.
- `oxyn-core` crate for local bookmarks, history, permissions, third-party cookie rules, HTTPS-first policy, downloads tracking, and session restore.

## [0.1.0] - 2026-12-09

### Added
- Stages 1-3 baseline: Windows `x86_64` CEF browser shell (`oxyn-app`), built-in EasyList/EasyPrivacy ad & tracker blocking (`oxyn-adblock`), sleeping tabs (`oxyn-tabs`), local MCP agent server (`oxyn-agent`), Windows CEF sandbox release bundle, and end-to-end verification (`scripts/verify-agent.ps1`).
