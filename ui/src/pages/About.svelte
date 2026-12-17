<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { fetchAbout, postApi, type AboutInfo, type BootstrapState, type UpdateStatus } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';

  interface Props {
    state: BootstrapState;
  }

  let { state: s }: Props = $props();
  let info = $state<AboutInfo | null>(null);
  let checking = $state(false);
  let updateMsg = $state('');
  const tr = $derived(t(s.locale));

  async function checkUpdates() {
    checking = true;
    updateMsg = 'Checking...';
    await postApi('update/check');
    let attempts = 0;
    let timer: ReturnType<typeof setInterval> | null = null;
    timer = setInterval(async () => {
      attempts += 1;
      try {
        const res = await postApi('update/status');
        const st: UpdateStatus = await res.json();
        if (st.checking || (st.idle && attempts < 3)) return;
        if (timer) clearInterval(timer);
        checking = false;
        if (st.disabled) updateMsg = tr.aboutUpdatesDisabled;
        else if (st.error) updateMsg = `Check failed: ${st.error}`;
        else if (st.update_available) updateMsg = `New version ${st.latest_version} available.`;
        else updateMsg = `Up to date (${st.latest_version ?? info?.oxyn_version ?? ''}).`;
      } catch {
        if (timer) clearInterval(timer);
        checking = false;
        updateMsg = 'Update check failed.';
      }
      if (attempts >= 20) {
        if (timer) clearInterval(timer);
        checking = false;
        updateMsg = 'Check timed out.';
      }
    }, 1000);

    onDestroy(() => {
      if (timer) clearInterval(timer);
    });
  }

  onMount(() => {
    fetchAbout()
      .then((res) => {
        info = res;
      })
      .catch(() => {});
  });
</script>

<main class="page-wrap">
  <Card>
    <div class="page-head">
      <h1 class="heading-row">
        <svg width="24" height="24" viewBox="0 0 64 64" fill="none" aria-hidden="true">
          <path
            d="M12.5 27.5C15.5 43.2 25.0 52.0 34.8 49.4C43.2 47.2 49.8 35.8 53.0 13.5C47.6 31.8 41.0 40.8 33.8 42.4C26.2 44.1 18.6 37.8 12.5 27.5Z"
            fill="currentColor"
          />
          <circle cx="21.5" cy="17.5" r="6.2" fill="#648CFF" />
        </svg>
        {tr.aboutHeading}
      </h1>
      <a href="#/newtab">{tr.backToNewtab}</a>
    </div>

    {#if info}
      <div class="row"><span>{tr.aboutVersion}</span><code>{info.oxyn_version}</code></div>
      <div class="row"><span>{tr.aboutCef}</span><code>{info.cef_version}</code></div>
      <div class="row"><span>{tr.aboutChromium}</span><code>{info.chromium_version}</code></div>
      {#if info.chromium_age_days !== null}
        {#if info.chromium_age_days > info.stale_days_threshold}
          <p class="warn">
            <strong>Security Warning:</strong> Bundled Chromium is {info.chromium_age_days} days old
            (&gt; {info.stale_days_threshold} days).
          </p>
        {:else}
          <div class="row">
            <span>Chromium release date</span>
            <code>{info.chromium_release_date} ({info.chromium_age_days} days old)</code>
          </div>
        {/if}
      {/if}
      <div class="row">
        <span>{tr.aboutSandbox}</span>
        <code>{s.sandbox_active ? 'ACTIVE' : 'OFF'}</code>
      </div>
      <div class="row">
        <span>{tr.aboutUpdates}</span>
        {#if info.update_enabled}
          <div class="upd-ctrl">
            <button type="button" disabled={checking} onclick={checkUpdates}>
              {tr.aboutUpdatesCheck}
            </button>
            {#if updateMsg}
              <span class="upd-msg" role="status">{updateMsg}</span>
            {/if}
          </div>
        {:else}
          <span class="muted">{tr.aboutUpdatesDisabled}</span>
        {/if}
      </div>
    {/if}

    <div class="row">
      <span>{tr.aboutLicense}</span>
      <div><code>MPL-2.0</code> · <a href="#/licenses">{tr.aboutThirdParty}</a></div>
    </div>
    <div class="row">
      <span>{tr.shortcutsHeading}</span>
      <a href="#/shortcuts">{tr.shortcutsHeading} (Ctrl+/)</a>
    </div>
  </Card>
</main>

<style>
  .page-wrap {
    max-width: 860px;
    margin: 0 auto;
  }
  .page-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--ox-space-3);
    margin-bottom: var(--ox-space-3);
  }
  .heading-row {
    display: inline-flex;
    align-items: center;
    gap: var(--ox-space-2);
    margin: 0;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--ox-space-3);
    padding: 10px 0;
    border-top: 1px solid var(--ox-border-subtle);
  }
  .warn {
    color: var(--ox-danger);
    padding: 8px 0;
  }
  .muted {
    font-size: 12px;
    color: var(--ox-text-muted);
  }
  .upd-ctrl {
    display: flex;
    align-items: center;
    gap: var(--ox-space-2);
  }
  .upd-msg {
    font-size: 12px;
    color: var(--ox-text-secondary);
  }
</style>
