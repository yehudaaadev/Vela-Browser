<script lang="ts">
  import { onMount } from 'svelte';
  import {
    clearPermissions,
    deletePassword,
    fetchChromeProfiles,
    fetchPasswords,
    fetchPermissions,
    importChromeProfile,
    importPasswordsCsv,
    postApi,
    revealPassword,
    revokePermission,
    savePassword,
    type BootstrapState,
    type ChromeProfile,
    type SavedPasswordEntry,
    type SitePermissionEntry,
  } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';
  import Toggle from '../components/Toggle.svelte';
  import SegmentedControl from '../components/SegmentedControl.svelte';

  interface Props {
    state: BootstrapState;
    onReload: () => Promise<void>;
  }

  let { state: s, onReload }: Props = $props();
  let search = $state('');
  let confirmingReset = $state<string | null>(null);
  let proxyDraft = $state('');
  $effect(() => { proxyDraft = s.proxy_server ?? ''; });
  let chromeProfiles = $state<ChromeProfile[]>([]);
  let selectedChromeProfile = $state('');
  let importBookmarks = $state(true);
  let openGoogleSignin = $state(false);
  let importingChrome = $state(false);
  let importStatus = $state('');
  let sitePerms = $state<SitePermissionEntry[]>([]);
  let savedPasswords = $state<SavedPasswordEntry[]>([]);
  let revealedMap = $state<Record<string, string>>({});
  let newPwOrigin = $state('');
  let newPwUser = $state('');
  let newPwPass = $state('');
  let pwStatus = $state('');
  const tr = $derived(t(s.locale));

  onMount(async () => {
    const [profiles, perms, pws] = await Promise.all([
      fetchChromeProfiles(),
      fetchPermissions(),
      fetchPasswords(),
    ]);
    chromeProfiles = profiles;
    if (profiles.length > 0) {
      selectedChromeProfile = profiles[0].id;
    }
    sitePerms = perms;
    savedPasswords = pws;
  });

  async function addSavedPassword() {
    if (!newPwOrigin.trim() || !newPwUser.trim() || !newPwPass) return;
    const ok = await savePassword(newPwOrigin.trim(), newPwUser.trim(), newPwPass);
    if (ok) {
      newPwOrigin = '';
      newPwUser = '';
      newPwPass = '';
      savedPasswords = await fetchPasswords();
    }
  }

  async function toggleRevealPassword(id: string) {
    if (revealedMap[id] !== undefined) {
      const next = { ...revealedMap };
      delete next[id];
      revealedMap = next;
      return;
    }
    const pw = await revealPassword(id);
    if (pw !== null) {
      revealedMap = { ...revealedMap, [id]: pw };
    }
  }

  async function removeSavedPassword(id: string) {
    await deletePassword(id);
    const next = { ...revealedMap };
    delete next[id];
    revealedMap = next;
    savedPasswords = await fetchPasswords();
  }

  async function handlePwCsvImport(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const text = await file.text();
    const count = await importPasswordsCsv(text);
    pwStatus = `${count}`;
    savedPasswords = await fetchPasswords();
    input.value = '';
  }

  async function revokeSitePerm(origin: string, kind: string) {
    await revokePermission(origin, kind);
    sitePerms = await fetchPermissions();
  }

  async function clearSitePerms() {
    await clearPermissions();
    sitePerms = [];
  }

  async function runChromeImport() {
    if (!selectedChromeProfile || (!importBookmarks && !openGoogleSignin)) return;
    importingChrome = true;
    importStatus = '';
    const res = await importChromeProfile(selectedChromeProfile, importBookmarks, openGoogleSignin);
    importingChrome = false;
    if (res.ok) {
      const count = res.added ?? 0;
      importStatus = importBookmarks
        ? `Imported ${count} bookmarks${openGoogleSignin ? ' and opened Google sign-in.' : '.'}`
        : 'Opened Google sign-in tab.';
      await onReload();
    } else {
      importStatus = res.error || 'Import failed.';
    }
  }

  async function save(key: string, value: string) {
    await postApi(`settings/set?key=${encodeURIComponent(key)}&value=${encodeURIComponent(value)}`);
    await onReload();
  }

  async function resetSection(sec: string) {
    if (confirmingReset !== sec) {
      confirmingReset = sec;
      return;
    }
    confirmingReset = null;
    await postApi(`settings/reset?section=${encodeURIComponent(sec)}`);
    await onReload();
  }

  function scrollToSection(id: string) {
    document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }

  const sleepMins = $derived(Math.round(s.sleep_timeout_secs / 60));
  const match = (text: string) =>
    !search.trim() || text.toLowerCase().includes(search.trim().toLowerCase());
</script>

<div class="st-shell">
  <nav class="st-nav" aria-label={tr.settingsTitle}>
    <button type="button" onclick={() => scrollToSection('sec-general')}>{tr.stSecGeneral}</button>
    <button type="button" onclick={() => scrollToSection('sec-privacy')}>{tr.stSecPrivacy}</button>
    <button type="button" onclick={() => scrollToSection('sec-adblock')}>{tr.stSecAdblock}</button>
    <button type="button" onclick={() => scrollToSection('sec-tabs')}>{tr.stSecTabs}</button>
    <button type="button" onclick={() => scrollToSection('sec-appearance')}>{tr.stSecAppearance}</button>
  </nav>

  <main class="st-main">
    <div class="st-top">
      <h1>{tr.settingsTitle}</h1>
      <input type="search" bind:value={search} placeholder={tr.settingsSearch} />
    </div>

    <div id="sec-general" class="sec">
      <Card>
        <div class="sec-head">
          <h2>{tr.stSecGeneral}</h2>
          <button type="button" onclick={() => resetSection('general')}>
            {confirmingReset === 'general' ? tr.settingsResetConfirm : tr.settingsReset}
          </button>
        </div>
        {#if match('language bahasa english indonesia')}
          <div class="row">
            <div><strong>{tr.langLabel}</strong></div>
            <SegmentedControl
              ariaLabel={tr.langLabel}
              value={s.locale}
              options={[
                { value: 'en', label: 'English' },
                { value: 'id', label: 'Bahasa Indonesia' }
              ]}
              onchange={(v) => save('locale', v)}
            />
          </div>
        {/if}
        {#if match('search engine brave duckduckgo google startpage kagi')}
          <div class="row">
            <div>
              <strong>Search engine</strong>
              <div class="desc">Default engine for address bar &amp; New Tab searches</div>
            </div>
            <SegmentedControl
              ariaLabel="Search engine"
              value={s.search_engine}
              options={[
                { value: 'https://search.brave.com/search?q={query}', label: 'Brave' },
                { value: 'https://duckduckgo.com/?q={query}', label: 'DuckDuckGo' },
                { value: 'https://www.google.com/search?q={query}', label: 'Google' },
                { value: 'https://www.startpage.com/do/search?q={query}', label: 'Startpage' },
                { value: 'https://kagi.com/search?q={query}', label: 'Kagi' }
              ]}
              onchange={(v) => save('search_engine', v)}
            />
          </div>
        {/if}
        {#if match('default browser windows')}
          <div class="row">
            <div>
              <strong>{tr.stDefaultBrowser}</strong>
              <div class="desc">
                {s.default_browser_active
                  ? tr.stDefaultBrowserActive
                  : s.default_browser_registered
                    ? tr.stDefaultBrowserReg
                    : tr.stDefaultBrowserNone}
              </div>
            </div>
            <button type="button" onclick={() => postApi('default-browser/register').then(onReload)}>
              {tr.stOpenWinApps}
            </button>
          </div>
        {/if}
        {#if match('update notification release check')}
          <div class="row">
            <div>
              <strong>{tr.stUpdateNotify}</strong>
              <div class="desc">{tr.stUpdateNotifyDesc}</div>
            </div>
            <Toggle
              label={tr.stUpdateNotify}
              checked={s.auto_update_notify}
              onchange={(v) => save('auto_update_notify', String(v))}
            />
          </div>
        {/if}
        {#if match('import chrome bookmarks google account profile')}
          <div class="row">
            <div>
              <strong>{tr.stChromeImport}</strong>
              <div class="desc">
                {#if chromeProfiles.length > 0}
                  {tr.stChromeImportDesc}
                {:else}
                  {tr.stChromeNone}
                {/if}
              </div>
              {#if chromeProfiles.length > 0}
                <div class="chrome-import-controls">
                  <label for="st-chrome-profile">{tr.stProfile}</label>
                  <select id="st-chrome-profile" bind:value={selectedChromeProfile}>
                    {#each chromeProfiles as p (p.id)}
                      <option value={p.id}>
                        {p.name}{p.email ? ` (${p.email})` : ''} — {p.bookmark_count} bookmarks
                      </option>
                    {/each}
                  </select>
                  <label for="st-import-bm">
                    <input id="st-import-bm" type="checkbox" bind:checked={importBookmarks} />
                    {tr.navBookmarks}
                  </label>
                  <label for="st-import-google">
                    <input id="st-import-google" type="checkbox" bind:checked={openGoogleSignin} />
                    {tr.welcomeChromeGoogle}
                  </label>
                </div>
                {#if importStatus}
                  <div class="desc">{importStatus}</div>
                {/if}
              {/if}
            </div>
            {#if chromeProfiles.length > 0}
              <button
                type="button"
                class="primary"
                disabled={importingChrome || (!importBookmarks && !openGoogleSignin)}
                onclick={runChromeImport}
              >
                {importingChrome ? tr.stImportingBtn : tr.stImportBtn}
              </button>
            {/if}
          </div>
        {/if}
      </Card>
    </div>

    <div id="sec-privacy" class="sec">
      <Card>
        <div class="sec-head">
          <h2>{tr.stSecPrivacy}</h2>
          <button type="button" onclick={() => resetSection('privacy')}>
            {confirmingReset === 'privacy' ? tr.settingsResetConfirm : tr.settingsReset}
          </button>
        </div>
        {#if match('https first mode')}
          <div class="row">
            <div><strong>{tr.stHttpsFirst}</strong></div>
            <Toggle
              label={tr.stHttpsFirst}
              checked={s.https_first}
              onchange={(v) => save('https_first', String(v))}
            />
          </div>
        {/if}
        {#if match('third party cookies')}
          <div class="row">
            <div><strong>{tr.stBlock3pCookies}</strong></div>
            <Toggle
              label={tr.stBlock3pCookies}
              checked={s.block_third_party_cookies}
              onchange={(v) => save('block_third_party_cookies', String(v))}
            />
          </div>
        {/if}
        {#if match('history save browsing')}
          <div class="row">
            <div><strong>{tr.stSaveHistory}</strong></div>
            <Toggle
              label={tr.stSaveHistory}
              checked={s.history_enabled}
              onchange={(v) => save('history_enabled', String(v))}
            />
          </div>
        {/if}
        {#if match('dns doh cloudflare quad9 google bypass unblock')}
          <div class="row">
            <div>
              <strong>{tr.stDoh}</strong>
              <div class="desc">{tr.stDohDesc}</div>
            </div>
            <SegmentedControl
              ariaLabel={tr.stDoh}
              value={s.doh_provider}
              options={[
                { value: 'cloudflare', label: 'Cloudflare' },
                { value: 'quad9', label: 'Quad9' },
                { value: 'google', label: 'Google' },
                { value: 'off', label: tr.stOff }
              ]}
              onchange={(v) => save('doh_provider', v)}
            />
          </div>
        {/if}
        {#if match('proxy socks5 http pac network')}
          <div class="row">
            <div>
              <strong>{tr.stProxy}</strong>
              <div class="desc">{tr.stProxyDesc}</div>
            </div>
            <SegmentedControl
              ariaLabel={tr.stProxy}
              value={s.proxy_mode}
              options={[
                { value: 'system', label: tr.stProxySystem },
                { value: 'direct', label: tr.stProxyDirect },
                { value: 'custom', label: tr.stProxyCustom },
                { value: 'pac', label: tr.stProxyPac }
              ]}
              onchange={(v) => save('proxy_mode', v)}
            />
          </div>
          {#if s.proxy_mode === 'custom' || s.proxy_mode === 'pac'}
            <div class="row">
              <div>
                <strong>{s.proxy_mode === 'pac' ? 'PAC Script URL' : 'Proxy Server'}</strong>
                <div class="desc">
                  {s.proxy_mode === 'pac'
                    ? 'https://example.com/proxy.pac'
                    : 'socks5://127.0.0.1:1080'}
                </div>
              </div>
              <div class="proxy-input">
                <input
                  type="text"
                  bind:value={proxyDraft}
                  placeholder={s.proxy_mode === 'pac' ? 'https://...' : 'socks5://127.0.0.1:1080'}
                  aria-label="Proxy address"
                />
                <button type="button" onclick={() => save('proxy_server', proxyDraft)}>{tr.stSave}</button>
              </div>
            </div>
          {/if}
        {/if}
        {#if match('passwords accounts login akun kata sandi autofill dpapi')}
          <div class="row">
            <div>
              <strong>{tr.stPasswordsToggle}</strong>
              <div class="desc">{tr.stPasswordsDesc}</div>
            </div>
            <Toggle
              label={tr.stPasswordsToggle}
              checked={s.password_manager_enabled}
              onchange={(v) => save('password_manager_enabled', v ? 'true' : 'false')}
            />
          </div>
          <div class="row">
            <div class="perm-wrap">
              <div class="perm-head">
                <strong>{tr.stPasswords}</strong>
                <label class="import-btn">
                  {tr.stPwImportCsv}{pwStatus ? ` (${pwStatus})` : ''}
                  <input type="file" accept=".csv,text/csv" onchange={handlePwCsvImport} hidden />
                </label>
              </div>
              <div class="pw-add-grid">
                <input type="text" placeholder={tr.stPwOrigin} bind:value={newPwOrigin} />
                <input type="text" placeholder={tr.stPwUser} bind:value={newPwUser} />
                <input type="password" placeholder={tr.stPwPass} bind:value={newPwPass} />
                <button type="button" onclick={addSavedPassword}>{tr.stPwAdd}</button>
              </div>
              {#if savedPasswords.length === 0}
                <div class="desc">{tr.stPasswordsEmpty}</div>
              {:else}
                <div class="perm-list">
                  {#each savedPasswords as pw (pw.id)}
                    <div class="perm-item">
                      <span>
                        <strong>{pw.origin}</strong> — {pw.username}
                        {#if revealedMap[pw.id] !== undefined}
                          <code>{revealedMap[pw.id]}</code>
                        {/if}
                      </span>
                      <div class="pw-actions">
                        <button type="button" onclick={() => toggleRevealPassword(pw.id)}>
                          {revealedMap[pw.id] !== undefined ? tr.stPwHide : tr.stPwReveal}
                        </button>
                        <button type="button" onclick={() => removeSavedPassword(pw.id)}>
                          {tr.stRevoke}
                        </button>
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {/if}
        {#if match('site permissions camera microphone geolocation notifications izin situs')}
          <div class="row">
            <div class="perm-wrap">
              <div class="perm-head">
                <div>
                  <strong>{tr.stSitePerms}</strong>
                  <div class="desc">{tr.stSitePermsDesc}</div>
                </div>
                {#if sitePerms.length > 0}
                  <button type="button" onclick={clearSitePerms}>{tr.stClearAll}</button>
                {/if}
              </div>
              {#if sitePerms.length === 0}
                <div class="desc">{tr.stSitePermsEmpty}</div>
              {:else}
                <div class="perm-list">
                  {#each sitePerms as p (`${p.origin}:${p.kind}`)}
                    <div class="perm-item">
                      <span>{p.origin} — {p.kind} ({p.decision})</span>
                      <button type="button" onclick={() => revokeSitePerm(p.origin, p.kind)}>
                        {tr.stRevoke}
                      </button>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {/if}
      </Card>
    </div>

    <div id="sec-adblock" class="sec">
      <Card>
        <div class="sec-head">
          <h2>{tr.stSecAdblock}</h2>
          <button type="button" onclick={() => resetSection('adblock')}>
            {confirmingReset === 'adblock' ? tr.settingsResetConfirm : tr.settingsReset}
          </button>
        </div>
        {#if match('easylist easyprivacy adblock')}
          <div class="row">
            <div><strong>{tr.stAdblockRule}</strong></div>
            <Toggle
              label={tr.stSecAdblock}
              checked={s.adblock_enabled}
              onchange={(v) => save('adblock_enabled', String(v))}
            />
          </div>
        {/if}
      </Card>
    </div>

    <div id="sec-tabs" class="sec">
      <Card>
        <div class="sec-head">
          <h2>{tr.stSecTabs}</h2>
          <button type="button" onclick={() => resetSection('tabs')}>
            {confirmingReset === 'tabs' ? tr.settingsResetConfirm : tr.settingsReset}
          </button>
        </div>
        {#if match('sleep timeout minutes')}
          <div class="row">
            <div>
              <strong>{tr.stSleepTimeout}</strong>
              <div class="desc">{sleepMins} {tr.stSleepDesc}</div>
            </div>
            <input
              type="range"
              min="0"
              max="60"
              step="5"
              value={sleepMins}
              onchange={(e) => save('sleep_timeout_secs', String(Number(e.currentTarget.value) * 60))}
            />
          </div>
        {/if}
      </Card>
    </div>

    <div id="sec-appearance" class="sec">
      <Card>
        <div class="sec-head">
          <h2>{tr.stSecAppearance}</h2>
          <button type="button" onclick={() => resetSection('appearance')}>
            {confirmingReset === 'appearance' ? tr.settingsResetConfirm : tr.settingsReset}
          </button>
        </div>
        {#if match('theme light dark system')}
          <div class="row">
            <div>
              <strong>{tr.themeLabel}</strong>
              <div class="desc">{tr.stThemeDesc}</div>
            </div>
            <SegmentedControl
              ariaLabel={tr.themeLabel}
              value={s.theme_mode}
              options={[
                { value: 'system', label: tr.themeSystem },
                { value: 'light', label: tr.themeLight },
                { value: 'dark', label: tr.themeDark }
              ]}
              onchange={(v) => save('theme', v)}
            />
          </div>
        {/if}
      </Card>
    </div>
  </main>
</div>

<style>
  .st-shell {
    max-width: 980px;
    margin: 0 auto;
    display: grid;
    grid-template-columns: 200px 1fr;
    gap: var(--ox-space-6);
    align-items: start;
  }
  .st-nav {
    position: sticky;
    top: var(--ox-space-6);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .st-nav button {
    text-align: left;
    padding: 8px 12px;
    border: none;
    border-radius: var(--ox-radius-md);
    background: transparent;
    color: var(--ox-text-secondary);
    font-weight: 500;
  }
  .st-nav button:hover {
    background: var(--ox-bg-hover);
    color: var(--ox-text-primary);
  }
  .st-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: var(--ox-space-4);
    gap: var(--ox-space-3);
  }
  .sec {
    margin-bottom: var(--ox-space-4);
  }
  .sec-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: var(--ox-space-2);
  }
  .sec-head h2 {
    margin: 0;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 0;
    border-top: 1px solid var(--ox-border-subtle);
    gap: var(--ox-space-3);
  }
  .desc {
    font-size: 12px;
    color: var(--ox-text-muted);
  }
  .proxy-input {
    display: flex;
    gap: var(--ox-space-2);
    align-items: center;
  }
  .chrome-import-controls {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    margin-top: 8px;
    font-size: 13px;
  }
  .perm-wrap {
    width: 100%;
  }
  .perm-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    margin-bottom: 6px;
  }
  .perm-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;
  }
  .perm-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 6px 10px;
    border-radius: var(--ox-radius-sm);
    background: var(--ox-bg-subtle);
    font-size: 12.5px;
  }
  .pw-add-grid {
    display: grid;
    grid-template-columns: 1.4fr 1fr 1fr auto;
    gap: 8px;
    margin: 8px 0;
  }
  .pw-actions {
    display: flex;
    gap: 6px;
    flex-shrink: 0;
  }
  .import-btn {
    padding: 5px 10px;
    border-radius: var(--ox-radius-sm);
    border: 1px solid var(--ox-border);
    background: var(--ox-bg-subtle);
    font-size: 12.5px;
    cursor: pointer;
  }
</style>
