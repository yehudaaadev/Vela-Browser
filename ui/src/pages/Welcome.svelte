<script lang="ts">
  import { onMount } from 'svelte';
  import {
    fetchChromeProfiles,
    importChromeProfile,
    postApi,
    type BootstrapState,
    type ChromeProfile,
  } from '../lib/api';
  import { t } from '../lib/i18n';

  interface Props {
    state: BootstrapState;
    onReload: () => Promise<void>;
  }

  let { state: s, onReload }: Props = $props();
  let step = $state<1 | 2 | 3>(1);
  let theme = $state<'system' | 'light' | 'dark'>('system');
  $effect(() => { theme = s.theme_mode || 'system'; });
  let locale = $state<'en' | 'id'>('en');
  $effect(() => { locale = s.locale === 'id' ? 'id' : 'en'; });
  let saving = $state(false);
  let chromeProfiles = $state<ChromeProfile[]>([]);
  let selectedProfileId = $state('');
  let importBookmarks = $state(true);
  let openGoogleSignin = $state(false);

  const tr = $derived(t(locale));
  const totalSteps = $derived(chromeProfiles.length > 0 ? 3 : 2);
  const selectedProfile = $derived(
    chromeProfiles.find((p) => p.id === selectedProfileId) ?? null
  );

  onMount(async () => {
    const profiles = await fetchChromeProfiles();
    chromeProfiles = profiles;
    if (profiles.length > 0) {
      selectedProfileId = profiles[0].id;
    }
  });

  async function selectTheme(next: 'system' | 'light' | 'dark') {
    theme = next;
    await postApi(`settings/set?key=theme&value=${encodeURIComponent(next)}`);
    await onReload();
  }

  async function selectLocale(next: 'en' | 'id') {
    locale = next;
    await postApi(`settings/set?key=locale&value=${encodeURIComponent(next)}`);
    await onReload();
  }

  async function finish(skip: boolean) {
    saving = true;
    const chosenTheme = skip ? 'system' : theme;
    const chosenLocale = skip ? 'en' : locale;
    if (!skip && selectedProfileId && (importBookmarks || openGoogleSignin)) {
      await importChromeProfile(selectedProfileId, importBookmarks, openGoogleSignin);
    }
    await postApi(`settings/set?key=theme&value=${encodeURIComponent(chosenTheme)}`);
    await postApi(
      `welcome/complete?engine=brave&locale=${encodeURIComponent(chosenLocale)}`
    );
    await onReload();
    window.location.hash = '#/newtab';
  }
</script>

<main class="wk-canvas">
  <section class="wk-shell" aria-label={tr.welcomeHeading}>
    <header class="wk-brand">
      <div class="wk-logo" aria-hidden="true">
        <svg viewBox="0 0 32 32" width="28" height="28" fill="none">
          <path
            d="M26.2 9.4A12 12 0 1 0 22.6 25.8"
            stroke="currentColor"
            stroke-width="2.6"
            stroke-linecap="round"
          />
          <circle cx="24.5" cy="14" r="2.75" fill="#648CFF" />
        </svg>
        <span class="wk-wordmark">vela</span>
      </div>

      <nav class="wk-steps" aria-label="Onboarding steps">
        <button
          type="button"
          class="wk-step-pill"
          class:active={step === 1}
          class:done={step > 1}
          onclick={() => (step = 1)}
        >
          <span class="wk-num">1</span>
          <span>{tr.welcomeStepTheme}</span>
        </button>
        <button
          type="button"
          class="wk-step-pill"
          class:active={step === 2}
          class:done={step > 2}
          onclick={() => (step = 2)}
        >
          <span class="wk-num">2</span>
          <span>{tr.welcomeStepPrivacy}</span>
        </button>
        {#if chromeProfiles.length > 0}
          <button
            type="button"
            class="wk-step-pill"
            class:active={step === 3}
            onclick={() => (step = 3)}
          >
            <span class="wk-num">3</span>
            <span>{tr.welcomeStepChrome}</span>
          </button>
        {/if}
      </nav>
    </header>

    <div class="wk-intro">
      <h1>{tr.welcomeHeading}</h1>
      <p>{tr.welcomeIntro}</p>
    </div>

    <div class="wk-body">
      {#if step === 1}
        <p class="wk-hint">{tr.welcomeThemeHint}</p>
        <div class="wk-theme-grid" role="radiogroup" aria-label={tr.themeLabel}>
          <button
            type="button"
            role="radio"
            aria-checked={theme === 'system'}
            class="wk-theme-card"
            class:selected={theme === 'system'}
            onclick={() => selectTheme('system')}
          >
            <div class="wk-preview wk-preview-system" aria-hidden="true">
              <div class="wk-prev-half light">
                <span class="wk-prev-rail"></span>
                <span class="wk-prev-pane"></span>
              </div>
              <div class="wk-prev-half dark">
                <span class="wk-prev-rail"></span>
                <span class="wk-prev-pane"></span>
              </div>
            </div>
            <strong>{tr.themeSystem}</strong>
            <span>{tr.welcomeSystemDesc}</span>
          </button>

          <button
            type="button"
            role="radio"
            aria-checked={theme === 'light'}
            class="wk-theme-card"
            class:selected={theme === 'light'}
            onclick={() => selectTheme('light')}
          >
            <div class="wk-preview wk-preview-light" aria-hidden="true">
              <span class="wk-prev-rail"></span>
              <span class="wk-prev-pane"></span>
            </div>
            <strong>{tr.themeLight}</strong>
            <span>{tr.welcomeLightDesc}</span>
          </button>

          <button
            type="button"
            role="radio"
            aria-checked={theme === 'dark'}
            class="wk-theme-card"
            class:selected={theme === 'dark'}
            onclick={() => selectTheme('dark')}
          >
            <div class="wk-preview wk-preview-dark" aria-hidden="true">
              <span class="wk-prev-rail"></span>
              <span class="wk-prev-pane"></span>
            </div>
            <strong>{tr.themeDark}</strong>
            <span>{tr.welcomeDarkDesc}</span>
          </button>
        </div>
      {:else if step === 2}
        <p class="wk-hint">{tr.welcomeLangHint}</p>
        <div class="wk-lang-grid" role="radiogroup" aria-label={tr.langLabel}>
          <button
            type="button"
            role="radio"
            aria-checked={locale === 'en'}
            class="wk-choice-card"
            class:selected={locale === 'en'}
            onclick={() => selectLocale('en')}
          >
            <strong>English</strong>
            <span>International</span>
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={locale === 'id'}
            class="wk-choice-card"
            class:selected={locale === 'id'}
            onclick={() => selectLocale('id')}
          >
            <strong>Bahasa Indonesia</strong>
            <span>Indonesia</span>
          </button>
        </div>

        <div class="wk-summary-box">
          <strong>{tr.welcomePrivacyTitle}</strong>
          <p>{tr.welcomePrivacyNote}</p>
          <p class="wk-agent-note">
            {s.agent_on ? tr.welcomeAgentOnNote : tr.welcomeAgentOffNote}
          </p>
        </div>
      {:else if step === 3}
        <p class="wk-hint">{tr.welcomeChromeHint}</p>
        <div class="wk-chrome-box">
          <label class="wk-field-label" for="wk-chrome-profile">
            {tr.welcomeChromeProfileLabel}
          </label>
          <select id="wk-chrome-profile" class="wk-select" bind:value={selectedProfileId}>
            {#each chromeProfiles as p (p.id)}
              <option value={p.id}>
                {p.name}{p.email ? ` (${p.email})` : ''} — {p.bookmark_count} bookmarks
              </option>
            {/each}
          </select>

          {#if selectedProfile}
            <div class="wk-check-list">
              <label class="wk-check-card" for="wk-import-bm">
                <input id="wk-import-bm" type="checkbox" bind:checked={importBookmarks} />
                <div>
                  <strong>{tr.welcomeChromeBookmarks}</strong>
                  <span>{tr.welcomeChromeBookmarksDesc} ({selectedProfile.bookmark_count})</span>
                </div>
              </label>

              <label class="wk-check-card" for="wk-import-google">
                <input id="wk-import-google" type="checkbox" bind:checked={openGoogleSignin} />
                <div>
                  <strong>{tr.welcomeChromeGoogle}</strong>
                  <span>{tr.welcomeChromeGoogleDesc}</span>
                </div>
              </label>
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <footer class="wk-footer">
      <button type="button" class="wk-ghost" disabled={saving} onclick={() => finish(true)}>
        {tr.welcomeSkip}
      </button>

      <div class="wk-actions">
        {#if step > 1}
          <button
            type="button"
            disabled={saving}
            onclick={() => (step = step === 3 ? 2 : 1)}
          >
            {tr.welcomeBack}
          </button>
        {/if}

        {#if step < totalSteps}
          <button
            type="button"
            class="primary"
            disabled={saving}
            onclick={() => (step = step === 1 ? 2 : 3)}
          >
            {tr.welcomeNext}
          </button>
        {:else}
          <button type="button" class="primary" disabled={saving} onclick={() => finish(false)}>
            {tr.welcomeContinue}
          </button>
        {/if}
      </div>
    </footer>
  </section>
</main>

<style>
  .wk-canvas {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 28px 20px;
    background: var(--ox-bg-base);
  }
  .wk-shell {
    width: 100%;
    max-width: 720px;
    background: var(--ox-bg-surface);
    border: 1px solid var(--ox-border-subtle);
    border-radius: var(--ox-radius-lg);
    padding: 28px 32px;
    box-shadow: var(--ox-shadow-md);
  }
  .wk-brand {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
    margin-bottom: 24px;
  }
  .wk-logo {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    color: var(--ox-text-primary);
  }
  .wk-wordmark {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .wk-steps {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .wk-step-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    font-size: 12px;
    border-radius: 999px;
    background: var(--ox-bg-subtle);
    border: 1px solid var(--ox-border-subtle);
    color: var(--ox-text-muted);
  }
  .wk-step-pill.active {
    color: var(--ox-text-primary);
    border-color: var(--ox-accent);
    background: var(--ox-bg-surface);
  }
  .wk-step-pill.done {
    color: var(--ox-text-secondary);
  }
  .wk-num {
    width: 16px;
    height: 16px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 600;
    background: var(--ox-bg-hover);
  }
  .wk-step-pill.active .wk-num {
    background: var(--ox-accent);
    color: var(--ox-on-accent);
  }
  .wk-intro h1 {
    font-size: 24px;
    margin: 0 0 6px;
  }
  .wk-intro p {
    margin: 0;
    font-size: 14px;
    color: var(--ox-text-secondary);
  }
  .wk-body {
    margin-top: 22px;
  }
  .wk-hint {
    margin: 0 0 14px;
    font-size: 13px;
    color: var(--ox-text-muted);
  }
  .wk-theme-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }
  .wk-theme-card,
  .wk-choice-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    gap: 4px;
    padding: 12px;
    border-radius: var(--ox-radius-md);
    background: var(--ox-bg-subtle);
    border: 1.5px solid var(--ox-border-subtle);
    color: var(--ox-text-primary);
  }
  .wk-theme-card strong,
  .wk-choice-card strong {
    font-size: 13.5px;
    font-weight: 600;
  }
  .wk-theme-card span,
  .wk-choice-card span {
    font-size: 12px;
    color: var(--ox-text-muted);
    font-weight: 400;
  }
  .wk-theme-card.selected,
  .wk-choice-card.selected {
    border-color: var(--ox-accent);
    background: var(--ox-bg-surface);
  }
  .wk-preview {
    width: 100%;
    height: 76px;
    border-radius: var(--ox-radius-sm);
    display: flex;
    gap: 4px;
    padding: 6px;
    margin-bottom: 6px;
    border: 1px solid var(--ox-border-subtle);
    overflow: hidden;
  }
  .wk-preview-light {
    background: #eef0f5;
  }
  .wk-preview-light .wk-prev-rail {
    width: 24%;
    background: #e2e6ef;
    border-radius: 4px;
  }
  .wk-preview-light .wk-prev-pane {
    flex: 1;
    background: #ffffff;
    border-radius: 4px;
  }
  .wk-preview-dark {
    background: #14161c;
  }
  .wk-preview-dark .wk-prev-rail {
    width: 24%;
    background: #1c1f27;
    border-radius: 4px;
  }
  .wk-preview-dark .wk-prev-pane {
    flex: 1;
    background: #232731;
    border-radius: 4px;
  }
  .wk-preview-system {
    padding: 0;
    gap: 0;
  }
  .wk-prev-half {
    flex: 1;
    display: flex;
    gap: 3px;
    padding: 6px;
  }
  .wk-prev-half.light {
    background: #eef0f5;
  }
  .wk-prev-half.light .wk-prev-rail {
    width: 28%;
    background: #e2e6ef;
    border-radius: 3px;
  }
  .wk-prev-half.light .wk-prev-pane {
    flex: 1;
    background: #ffffff;
    border-radius: 3px;
  }
  .wk-prev-half.dark {
    background: #14161c;
  }
  .wk-prev-half.dark .wk-prev-rail {
    width: 28%;
    background: #1c1f27;
    border-radius: 3px;
  }
  .wk-prev-half.dark .wk-prev-pane {
    flex: 1;
    background: #232731;
    border-radius: 3px;
  }
  .wk-lang-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .wk-summary-box {
    margin-top: 14px;
    padding: 14px 16px;
    border-radius: var(--ox-radius-md);
    background: var(--ox-bg-subtle);
    border: 1px solid var(--ox-border-subtle);
  }
  .wk-summary-box strong {
    font-size: 13px;
    display: block;
    margin-bottom: 4px;
  }
  .wk-summary-box p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
  }
  .wk-agent-note {
    margin-top: 6px !important;
    color: var(--ox-text-muted);
  }
  .wk-chrome-box {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .wk-field-label {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--ox-text-secondary);
  }
  .wk-select {
    width: 100%;
    padding: 9px 12px;
  }
  .wk-check-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .wk-check-card {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--ox-radius-md);
    background: var(--ox-bg-subtle);
    border: 1px solid var(--ox-border-subtle);
    cursor: pointer;
  }
  .wk-check-card input {
    margin-top: 3px;
  }
  .wk-check-card strong {
    display: block;
    font-size: 13px;
    font-weight: 600;
  }
  .wk-check-card span {
    display: block;
    font-size: 12px;
    color: var(--ox-text-muted);
  }
  .wk-footer {
    margin-top: 26px;
    padding-top: 18px;
    border-top: 1px solid var(--ox-border-subtle);
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  .wk-actions {
    display: flex;
    gap: 8px;
  }
  .wk-ghost {
    background: transparent;
    border-color: transparent;
    color: var(--ox-text-muted);
  }
  .wk-ghost:hover {
    background: var(--ox-bg-subtle);
    color: var(--ox-text-primary);
  }
  @media (max-width: 600px) {
    .wk-theme-grid,
    .wk-lang-grid {
      grid-template-columns: 1fr;
    }
    .wk-shell {
      padding: 20px;
    }
  }
</style>
