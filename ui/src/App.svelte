<script lang="ts">
  import { onMount } from 'svelte';
  import { fetchBootstrap, type BootstrapState } from './lib/api';
  import { t } from './lib/i18n';
  import NewTab from './pages/NewTab.svelte';
  import SettingsPage from './pages/Settings.svelte';
  import BookmarksPage from './pages/Bookmarks.svelte';
  import HistoryPage from './pages/History.svelte';
  import DownloadsPage from './pages/Downloads.svelte';
  import AgentPage from './pages/Agent.svelte';
  import AboutPage from './pages/About.svelte';
  import LicensesPage from './pages/Licenses.svelte';
  import ShortcutsPage from './pages/Shortcuts.svelte';
  import WelcomePage from './pages/Welcome.svelte';
  import ErrorPage from './pages/Error.svelte';
  import HttpsWarningPage from './pages/HttpsWarning.svelte';
  import CrashPage from './pages/Crash.svelte';
  import Card from './components/Card.svelte';

  function parseLocation(): { route: string; params: URLSearchParams } {
    const rawHash = window.location.hash;
    if (rawHash.startsWith('#/')) {
      const stripped = rawHash.slice(2);
      const qIdx = stripped.indexOf('?');
      const route = (qIdx >= 0 ? stripped.slice(0, qIdx) : stripped).toLowerCase() || 'newtab';
      const params = new URLSearchParams(
        qIdx >= 0 ? stripped.slice(qIdx + 1) : window.location.search
      );
      return { route, params };
    }
    const host = window.location.hostname.toLowerCase();
    const route = !host || host === 'app' || host === 'localhost' ? 'newtab' : host;
    return { route, params: new URLSearchParams(window.location.search) };
  }

  const initial = parseLocation();
  let bootState = $state<BootstrapState | null>(null);
  let bootError = $state<string | null>(null);
  let route = $state<string>(initial.route);
  let params = $state<URLSearchParams>(initial.params);

  const tr = $derived(t(bootState?.locale ?? 'en'));

  $effect(() => {
    const isDark = bootState?.is_dark ?? false;
    document.documentElement.dataset.theme = isDark ? 'dark' : 'light';
    document.documentElement.lang = bootState?.locale === 'id' ? 'id' : 'en';
  });

  $effect(() => {
    const titles: Record<string, string> = {
      newtab: tr.newtabTitle,
      settings: `${tr.settingsTitle} - ${tr.appName}`,
      bookmarks: `${tr.navBookmarks} - ${tr.appName}`,
      history: `${tr.navHistory} - ${tr.appName}`,
      downloads: `${tr.navDownloads} - ${tr.appName}`,
      agent: `${tr.navAgent} - ${tr.appName}`,
      about: `${tr.aboutHeading} - ${tr.appName}`,
      licenses: `${tr.navLicenses} - ${tr.appName}`,
      shortcuts: `${tr.shortcutsHeading} - ${tr.appName}`,
      welcome: tr.welcomeHeading,
      error: `Error - ${tr.appName}`,
      'https-warning': `${tr.httpsHeading} - ${tr.appName}`,
      crash: `${tr.crashHeading} - ${tr.appName}`
    };
    document.title = titles[route] ?? tr.appName;
  });

  async function reloadState() {
    try {
      bootState = await fetchBootstrap();
      bootError = null;
    } catch (e) {
      // Never leave a blank page: surface a retryable error instead.
      bootError = e instanceof Error ? e.message : String(e);
    }
  }

  onMount(() => {
    const onHash = () => {
      if (window.location.hash && !window.location.hash.startsWith('#/')) return;
      const next = parseLocation();
      route = next.route;
      params = next.params;
    };
    window.addEventListener('hashchange', onHash);
    reloadState().catch(() => {});
    return () => window.removeEventListener('hashchange', onHash);
  });
</script>

{#if bootError && !bootState}
  <main class="fallback">
    <Card>
      <h1>{tr.appName}</h1>
      <p>{bootError}</p>
      <button type="button" onclick={() => reloadState()}>Retry</button>
    </Card>
  </main>
{:else if bootState}
  {#if route === 'newtab'}
    <NewTab state={bootState} onReload={reloadState} />
  {:else if route === 'welcome'}
    <WelcomePage state={bootState} onReload={reloadState} />
  {:else}
    <div class="page-frame">
      {#if route === 'settings'}
        <SettingsPage state={bootState} onReload={reloadState} />
      {:else if route === 'bookmarks'}
        <BookmarksPage state={bootState} />
      {:else if route === 'history'}
        <HistoryPage state={bootState} initialQuery={params.get('q') ?? ''} onReload={reloadState} />
      {:else if route === 'downloads'}
        <DownloadsPage state={bootState} />
      {:else if route === 'agent'}
        <AgentPage state={bootState} onReload={reloadState} />
      {:else if route === 'about'}
        <AboutPage state={bootState} />
      {:else if route === 'licenses'}
        <LicensesPage state={bootState} />
      {:else if route === 'shortcuts'}
        <ShortcutsPage state={bootState} />
      {:else if route === 'error'}
        <ErrorPage
          state={bootState}
          kind={params.get('kind') ?? 'generic'}
          url={params.get('url') ?? ''}
          detail={params.get('detail') ?? ''}
        />
      {:else if route === 'https-warning'}
        <HttpsWarningPage
          state={bootState}
          url={params.get('url') ?? ''}
          host={params.get('host') ?? ''}
        />
      {:else if route === 'crash'}
        <CrashPage
          state={bootState}
          url={params.get('url') ?? ''}
          reason={params.get('reason') ?? ''}
        />
      {:else}
        <main class="fallback">
          <Card>
            <h1>{tr.appName} — {route}</h1>
            <p><a href="#/newtab">{tr.backToNewtab}</a></p>
          </Card>
        </main>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .page-frame {
    padding: var(--ox-space-6);
  }
  .fallback {
    max-width: 840px;
    margin: 0 auto;
  }
</style>
