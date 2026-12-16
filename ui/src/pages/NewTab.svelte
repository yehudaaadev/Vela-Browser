<script lang="ts">
  import { onMount } from 'svelte';
  import {
    ShieldCheck,
    Bot,
    Bookmark,
    History,
    Download,
    Settings,
    Search,
    Keyboard,
    Sun,
    Moon,
    Monitor
  } from '@lucide/svelte';
  import {
    fetchBookmarks,
    postApi,
    safeHref,
    type BookmarkItem,
    type BootstrapState
  } from '../lib/api';
  import { t } from '../lib/i18n';

  interface Props {
    state: BootstrapState;
    onReload: () => Promise<void>;
  }

  let { state: s, onReload }: Props = $props();
  let query = $state('');
  let bookmarks = $state<BookmarkItem[]>([]);
  let timeText = $state('');
  let dateText = $state('');
  const tr = $derived(t(s.locale));

  function updateClock() {
    const now = new Date();
    const loc = s.locale === 'id' ? 'id-ID' : 'en-US';
    timeText = now.toLocaleTimeString(loc, { hour: '2-digit', minute: '2-digit', hour12: false });
    dateText = now.toLocaleDateString(loc, { weekday: 'long', month: 'short', day: 'numeric' });
  }

  function hostOf(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, '');
    } catch {
      return url;
    }
  }

  function monogramOf(title: string, url: string): string {
    return (title || hostOf(url) || 'O').trim().charAt(0).toUpperCase();
  }

  function engineBadge(url: string): string {
    if (url.includes('brave.com')) return 'Brave';
    if (url.includes('duckduckgo.com')) return 'DuckDuckGo';
    if (url.includes('google.com')) return 'Google';
    if (url.includes('startpage.com')) return 'Startpage';
    if (url.includes('kagi.com')) return 'Kagi';
    return 'Search';
  }

  function onSearch(e: SubmitEvent) {
    e.preventDefault();
    const q = query.trim();
    if (!q) return;
    const isUrl =
      /^https?:\/\//i.test(q) || /^oxyn:\/\//i.test(q) || (!q.includes(' ') && q.includes('.'));
    if (isUrl) {
      window.location.href = /^https?:\/\//i.test(q) || /^oxyn:\/\//i.test(q) ? q : `https://${q}`;
    } else {
      window.location.href = s.search_engine.replace('{query}', encodeURIComponent(q));
    }
  }

  async function setTheme(mode: 'system' | 'light' | 'dark') {
    await postApi(`settings/set?key=theme&value=${encodeURIComponent(mode)}`);
    await onReload();
  }

  onMount(() => {
    updateClock();
    const timer = setInterval(updateClock, 15_000);
    fetchBookmarks()
      .then((items) => {
        bookmarks = items.slice(0, 7);
      })
      .catch(() => {});
    return () => clearInterval(timer);
  });
</script>

<main class="zen-shell">
  <div class="zen-center">
    <div class="zen-clock">
      {#if timeText}
        <div class="zen-time">{timeText}</div>
      {/if}
      {#if dateText}
        <div class="zen-date">{dateText}</div>
      {/if}
    </div>

    <form class="zen-search" onsubmit={onSearch}>
      <Search size={18} aria-hidden="true" />
      <label class="sr-only" for="zen-search-input">{tr.searchPlaceholder}</label>
      <input
        id="zen-search-input"
        type="search"
        bind:value={query}
        placeholder={tr.searchPlaceholder}
      />
      <span class="zen-engine-tag">{engineBadge(s.search_engine)}</span>
      <kbd class="zen-kbd">Ctrl+K</kbd>
    </form>

    {#if bookmarks.length > 0}
      <ul class="zen-tiles" aria-label={tr.navBookmarks}>
        {#each bookmarks as b (b.id)}
          <li>
            <a class="zen-tile" href={safeHref(b.url)}>
              <span class="zen-icon mono" aria-hidden="true">{monogramOf(b.title, b.url)}</span>
              <span class="zen-label">{b.title || hostOf(b.url)}</span>
            </a>
          </li>
        {/each}
      </ul>
    {:else}
      <ul class="zen-tiles" aria-label={tr.appName}>
        <li>
          <a class="zen-tile" href="#/bookmarks">
            <span class="zen-icon"><Bookmark size={18} aria-hidden="true" /></span>
            <span class="zen-label">{tr.navBookmarks}</span>
          </a>
        </li>
        <li>
          <a class="zen-tile" href="#/history">
            <span class="zen-icon"><History size={18} aria-hidden="true" /></span>
            <span class="zen-label">{tr.navHistory}</span>
          </a>
        </li>
        <li>
          <a class="zen-tile" href="#/downloads">
            <span class="zen-icon"><Download size={18} aria-hidden="true" /></span>
            <span class="zen-label">{tr.navDownloads}</span>
          </a>
        </li>
        <li>
          <a class="zen-tile" href="#/agent">
            <span class="zen-icon"><Bot size={18} aria-hidden="true" /></span>
            <span class="zen-label">{tr.navAgent}</span>
          </a>
        </li>
        <li>
          <a class="zen-tile" href="#/settings">
            <span class="zen-icon"><Settings size={18} aria-hidden="true" /></span>
            <span class="zen-label">{tr.navSettings}</span>
          </a>
        </li>
        <li>
          <a class="zen-tile" href="#/shortcuts">
            <span class="zen-icon"><Keyboard size={18} aria-hidden="true" /></span>
            <span class="zen-label">{tr.navShortcuts}</span>
          </a>
        </li>
      </ul>
    {/if}
  </div>

  <footer class="zen-footer">
    <div class="zen-status">
      <span class="status-pill">
        <ShieldCheck size={13} aria-hidden="true" />
        {s.total_blocked_session} {tr.blockedSession}
      </span>
      <a class="status-pill" class:agent-on={s.agent_on} href="#/agent">
        <Bot size={13} aria-hidden="true" />
        {s.agent_on ? tr.agentOn : tr.agentOff}
      </a>
    </div>

    <div class="zen-theme-pill" role="group" aria-label={tr.themeLabel}>
      <button
        type="button"
        class:active={s.theme_mode === 'system'}
        aria-label={tr.themeSystem}
        onclick={() => setTheme('system')}
      >
        <Monitor size={14} aria-hidden="true" />
      </button>
      <button
        type="button"
        class:active={s.theme_mode === 'light'}
        aria-label={tr.themeLight}
        onclick={() => setTheme('light')}
      >
        <Sun size={14} aria-hidden="true" />
      </button>
      <button
        type="button"
        class:active={s.theme_mode === 'dark'}
        aria-label={tr.themeDark}
        onclick={() => setTheme('dark')}
      >
        <Moon size={14} aria-hidden="true" />
      </button>
      <a class="zen-gear" href="#/settings" aria-label={tr.navSettings}>
        <Settings size={14} aria-hidden="true" />
      </a>
    </div>
  </footer>
</main>

<style>
  .zen-shell {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background:
      radial-gradient(64% 48% at 50% 18%, var(--ox-accent-subtle) 0%, transparent 72%),
      var(--ox-bg-surface);
    padding: 20px 28px;
  }
  .zen-center {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 28px;
    padding: 16px 0 36px;
  }
  .zen-clock {
    text-align: center;
  }
  .zen-time {
    font-size: 60px;
    font-weight: 200;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.04em;
    line-height: 1.02;
    color: var(--ox-text-primary);
  }
  .zen-date {
    margin-top: 8px;
    font-size: 13px;
    font-weight: 500;
    color: var(--ox-text-muted);
    letter-spacing: 0.02em;
  }
  .zen-search {
    width: 100%;
    max-width: 580px;
    height: 52px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 14px 0 20px;
    border-radius: var(--ox-radius-pill);
    background: var(--ox-bg-surface);
    border: 1px solid var(--ox-border-subtle);
    box-shadow: var(--ox-shadow-md);
    color: var(--ox-text-muted);
    transition:
      border-color var(--ox-motion-std) ease,
      box-shadow var(--ox-motion-std) ease;
  }
  .zen-search:focus-within {
    border-color: var(--ox-accent);
    box-shadow:
      0 0 0 3px var(--ox-accent-subtle),
      var(--ox-shadow-md);
  }
  .zen-search input {
    flex: 1;
    border: none;
    background: transparent;
    padding: 0;
    font-size: 14px;
    color: var(--ox-text-primary);
    outline: none;
  }
  .zen-engine-tag {
    font-size: 11px;
    font-weight: 600;
    color: var(--ox-accent);
    background: var(--ox-accent-subtle);
    padding: 3px 9px;
    border-radius: var(--ox-radius-pill);
  }
  .zen-kbd {
    font-family: var(--ox-font-mono);
    font-size: 11px;
    padding: 3px 8px;
    border-radius: var(--ox-radius-pill);
    background: var(--ox-bg-subtle);
    color: var(--ox-text-muted);
    border: 1px solid var(--ox-border-subtle);
  }
  .zen-tiles {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 14px;
    max-width: 620px;
  }
  .zen-tile {
    width: 82px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 9px;
    padding: 10px 6px;
    border-radius: var(--ox-radius-lg);
    color: var(--ox-text-secondary);
    transition:
      transform var(--ox-motion-fast) ease,
      background var(--ox-motion-fast) ease,
      color var(--ox-motion-fast) ease;
  }
  .zen-tile:hover {
    transform: translateY(-2px);
    background: var(--ox-bg-subtle);
    color: var(--ox-text-primary);
    text-decoration: none;
  }
  .zen-icon {
    width: 48px;
    height: 48px;
    border-radius: 15px;
    background: var(--ox-bg-surface);
    border: 1px solid var(--ox-border-subtle);
    box-shadow: var(--ox-shadow-sm);
    color: var(--ox-text-primary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
    font-weight: 600;
    transition:
      border-color var(--ox-motion-fast) ease,
      box-shadow var(--ox-motion-fast) ease;
  }
  .zen-tile:hover .zen-icon {
    border-color: var(--ox-border-strong);
    box-shadow: var(--ox-shadow-md);
  }
  .zen-icon.mono {
    background: var(--ox-accent-subtle);
    border-color: transparent;
    color: var(--ox-accent);
  }
  .zen-label {
    font-size: 12px;
    font-weight: 500;
    max-width: 76px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: center;
  }
  .zen-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--ox-space-2);
  }
  .zen-status {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 500;
    color: var(--ox-text-muted);
    background: var(--ox-bg-subtle);
    padding: 5px 11px;
    border-radius: var(--ox-radius-pill);
  }
  .status-pill:hover {
    color: var(--ox-text-primary);
    text-decoration: none;
  }
  .status-pill.agent-on {
    color: var(--ox-agent-accent);
    background: var(--ox-agent-tint);
  }
  .zen-theme-pill {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 3px;
    border-radius: var(--ox-radius-pill);
    background: var(--ox-bg-subtle);
    border: 1px solid var(--ox-border-subtle);
  }
  .zen-theme-pill button,
  .zen-gear {
    border: none;
    background: transparent;
    color: var(--ox-text-muted);
    width: 28px;
    height: 28px;
    padding: 0;
    border-radius: var(--ox-radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .zen-theme-pill button:hover,
  .zen-gear:hover {
    color: var(--ox-text-primary);
    background: var(--ox-bg-hover);
    text-decoration: none;
  }
  .zen-theme-pill button.active {
    background: var(--ox-bg-surface);
    color: var(--ox-accent);
    box-shadow: var(--ox-shadow-sm);
  }
  .sr-only {
    position: absolute;
    clip-path: inset(50%);
    overflow: hidden;
    width: 1px;
    height: 1px;
    white-space: nowrap;
  }
</style>
