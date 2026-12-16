<script lang="ts">
  import { TriangleAlert } from '@lucide/svelte';
  import { safeHref, type BootstrapState } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';

  interface Props {
    state: BootstrapState;
    url: string;
    reason: string;
  }

  let { state: s, url, reason }: Props = $props();
  const tr = $derived(t(s.locale));
  const reloadUrl = $derived(safeHref(url));
  const canReload = $derived(reloadUrl !== '#');
</script>

<main class="page-wrap">
  <Card>
    <h1 class="heading-row"><TriangleAlert size={20} aria-hidden="true" /> {tr.crashHeading}</h1>
    <p>{reason || 'Renderer process exited unexpectedly'}. {tr.crashIsolation}</p>
    {#if url}
      <p>{tr.crashPage} <code>{url}</code></p>
    {/if}
    <div class="actions">
      {#if canReload}
        <a class="btn-link primary" href={reloadUrl}>{tr.crashReload}</a>
      {/if}
      <a class="btn-link" href="#/newtab">{tr.backToNewtab}</a>
    </div>
    <p class="tips">{tr.crashTips}</p>
  </Card>
</main>

<style>
  .page-wrap {
    max-width: 860px;
    margin: 0 auto;
  }
  .heading-row {
    display: inline-flex;
    align-items: center;
    gap: var(--ox-space-2);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--ox-space-2);
    margin-top: var(--ox-space-4);
  }
  .btn-link {
    display: inline-flex;
    align-items: center;
    padding: 7px 12px;
    border-radius: var(--ox-radius-md);
    border: 1px solid var(--ox-border-strong);
    background: var(--ox-bg-subtle);
    color: var(--ox-text-primary);
    font-weight: 500;
  }
  .btn-link.primary {
    background: var(--ox-accent);
    border-color: var(--ox-accent);
    color: var(--ox-on-accent);
  }
  .btn-link:hover {
    text-decoration: none;
  }
  .tips {
    font-size: 12px;
    color: var(--ox-text-muted);
    margin-top: var(--ox-space-4);
  }
</style>
