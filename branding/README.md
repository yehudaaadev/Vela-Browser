# Vela Browser — Orbit Brand Identity

**Concept:** Vela Orbit — an asymmetric orbital trajectory arc paired with an off-axis focal node, conveying speed, exploration, and fluid navigation without decorative clutter.

## 1. Brand Colors

| Token | Hex | Usage |
|---|---|---|
| Midnight | `#10141D` | Primary app icon surface, light-mode symbol & wordmark |
| Electric Blue | `#648CFF` | Primary focal node accent, interactive highlights |
| Off White | `#F4F5F7` | Dark-mode orbital arc & inverted logo |
| Slate | `#929BAA` | Secondary metadata and muted captions |
| Dark Background | `#0D1117` | High-contrast black mark & dark canvas |

## 2. Logo Variations (`branding/logo/`)

- `vela-symbol.svg` — Primary two-tone mark (`#10141D` arc + `#648CFF` node).
- `vela-horizontal.svg` — Primary horizontal lockup (symbol + lowercase `vela` wordmark).
- `vela-wordmark.svg` — Standalone lowercase `vela` wordmark.
- `vela-monochrome.svg` — Single-color `#10141D` mark.
- `vela-white.svg` — Single-color `#F4F5F7` mark for dark surfaces.
- `vela-black.svg` — Single-color `#0D1117` mark for light surfaces and print.
- `vela-blue.svg` — Single-color `#648CFF` accent mark.

## 3. Clear Space & Minimum Size

- **Clear space:** Maintain at least `0.25x` the symbol width (`16px` on a `64px` mark) on all four sides.
- **Minimum size:**
  - Symbol only: `16x16 px` (use optically simplified `favicon-16.png` / `favicon.svg` below `24px`).
  - Horizontal lockup: `96px` wide minimum.
  - Wordmark only: `64px` wide minimum.

## 4. Background Usage

- **Light backgrounds (`#FFFFFF`, `#F4F5F7`, `#F5F6FA`):** Use `vela-symbol.svg`, `vela-horizontal.svg`, `vela-monochrome.svg`, or `vela-black.svg`.
- **Dark backgrounds (`#0D1117`, `#10141D`, `#181A20`):** Use `vela-white.svg` or the app icon (`app-icon-*.png`).

## 5. SVG & Favicon Implementation

- Prefer inline SVG or `<img src=".../favicon.svg" alt="Vela">` with explicit `width`/`height` attributes.
- Windows desktop icon (`assets/branding/oxyn.ico` & `branding/icons/favicon.ico`) embeds `16`, `24`, `32`, `48`, `64`, and `256` px PNG frames.
- Browser SPA favicon is served at `vela://app/favicon.svg` and linked in `ui/index.html`.
