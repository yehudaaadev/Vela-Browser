<script lang="ts">
  import { onMount } from 'svelte';
  import { Download } from '@lucide/svelte';
  import { fetchDownloads, postApi, type BootstrapState, type DownloadItem } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';
  import EmptyState from '../components/EmptyState.svelte';

  interface Props {
    state: BootstrapState;
  }

  let { state: s }: Props = $props();
  let items = $state<DownloadItem[]>([]);
  const tr = $derived(t(s.locale));

  async function load() {
    items = await fetchDownloads();
  }

  function formatStatus(d: DownloadItem): string {
    if (d.status === 'InProgress' && d.total_bytes > 0) {
      const pct = Math.min(100, Math.round((d.received_bytes / d.total_bytes) * 100));
      return `In progress (${pct}%)`;
    }
    return d.status;
  }

  async function action(kind: 'cancel' | 'open' | 'folder', id: number) {
    await postApi(`downloads/${kind}?id=${encodeURIComponent(String(id))}`);
    if (kind === 'cancel') {
      await load();
    }
  }

  onMount(() => {
    load().catch(() => {});
  });
</script>

<main class="page-wrap">
  <Card>
    <div class="page-head">
      <h1 class="heading-row"><Download size={20} aria-hidden="true" /> {tr.navDownloads}</h1>
      <a href="#/newtab">{tr.backToNewtab}</a>
    </div>

    {#if items.length === 0}
      <EmptyState message={tr.emptyDownloads} />
    {:else}
      <ul class="item-list">
        {#each items as d (d.id)}
          <li class="item-row">
            <div class="item-meta">
              <strong>{d.file_name}</strong>
              <span class="item-sub">{formatStatus(d)} · {d.url}</span>
            </div>
            <div class="item-actions">
              {#if d.status === 'InProgress'}
                <button
                  type="button"
                  aria-label={`${tr.btnCancel} ${d.file_name}`}
                  onclick={() => action('cancel', d.id)}
                >
                  {tr.btnCancel}
                </button>
              {:else if d.status === 'Completed'}
                <button
                  type="button"
                  aria-label={`${tr.btnOpenFile} ${d.file_name}`}
                  onclick={() => action('open', d.id)}
                >
                  {tr.btnOpenFile}
                </button>
                <button
                  type="button"
                  aria-label={`${tr.btnShowFolder} ${d.file_name}`}
                  onclick={() => action('folder', d.id)}
                >
                  {tr.btnShowFolder}
                </button>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    {/if}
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
    margin-bottom: var(--ox-space-4);
  }
  .heading-row {
    display: inline-flex;
    align-items: center;
    gap: var(--ox-space-2);
    margin: 0;
  }
  .item-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .item-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--ox-space-3);
    padding: var(--ox-space-3) 0;
    border-top: 1px solid var(--ox-border-subtle);
  }
  .item-meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item-sub {
    font-size: 12px;
    color: var(--ox-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item-actions {
    display: flex;
    gap: var(--ox-space-2);
    flex-shrink: 0;
  }
</style>
