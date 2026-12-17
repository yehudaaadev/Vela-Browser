<script lang="ts">
  import { onMount } from 'svelte';
  import { History } from '@lucide/svelte';
  import { fetchHistory, postApi, safeHref, type BootstrapState, type HistoryItem } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';
  import EmptyState from '../components/EmptyState.svelte';

  interface Props {
    state: BootstrapState;
    initialQuery?: string;
    onReload: () => Promise<void>;
  }

  let { state: s, initialQuery = '', onReload }: Props = $props();
  let query = $state('');
  $effect(() => { query = initialQuery; });
  let enabled = $state(true);
  let items = $state<HistoryItem[]>([]);
  const tr = $derived(t(s.locale));

  async function load(q = query) {
    const res = await fetchHistory(q);
    enabled = res.enabled;
    items = res.items;
  }

  async function onSearch(e: SubmitEvent) {
    e.preventDefault();
    await load(query.trim());
  }

  async function toggleHistory() {
    await postApi(`history/toggle?enabled=${enabled ? 'false' : 'true'}`);
    await onReload();
    await load();
  }

  async function clearRange(range: '1h' | '24h' | '7d' | 'all') {
    await postApi(`history/clear?range=${range}`);
    await load();
  }

  onMount(() => {
    load(initialQuery).catch(() => {});
  });
</script>

<main class="page-wrap">
  <Card>
    <div class="page-head">
      <h1 class="heading-row"><History size={20} aria-hidden="true" /> {tr.navHistory}</h1>
      <a href="#/newtab">{tr.backToNewtab}</a>
    </div>

    <form class="toolbar" onsubmit={onSearch}>
      <label class="sr-only" for="hist-search">{tr.historySearchPlaceholder}</label>
      <input
        id="hist-search"
        type="search"
        bind:value={query}
        placeholder={tr.historySearchPlaceholder}
      />
      <button type="submit" class="primary">{tr.historySearchBtn}</button>
      <button type="button" onclick={toggleHistory}>
        {enabled ? tr.historyDisable : tr.historyEnable}
      </button>
    </form>

    <div class="clear-bar">
      <span class="clear-label">{tr.historyClearLabel}</span>
      <button type="button" onclick={() => clearRange('1h')}>{tr.historyClear1h}</button>
      <button type="button" onclick={() => clearRange('24h')}>{tr.historyClear24h}</button>
      <button type="button" onclick={() => clearRange('7d')}>{tr.historyClear7d}</button>
      <button type="button" class="danger" onclick={() => clearRange('all')}>{tr.historyClearAll}</button>
    </div>

    {#if items.length === 0}
      <EmptyState message={tr.emptyHistory} />
    {:else}
      <ul class="item-list">
        {#each items as h, i (`${h.url}-${h.visited_at}-${i}`)}
          <li class="item-row">
            <a href={safeHref(h.url)}>{h.title || h.url}</a>
            <span class="item-url">{h.url}</span>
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
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--ox-space-2);
    margin-bottom: var(--ox-space-3);
  }
  .toolbar input {
    flex: 1;
    min-width: 220px;
  }
  .clear-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--ox-space-2);
    margin-bottom: var(--ox-space-4);
  }
  .clear-label {
    color: var(--ox-text-secondary);
    font-size: 12px;
  }
  .item-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .item-row {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--ox-space-3) 0;
    border-top: 1px solid var(--ox-border-subtle);
  }
  .item-url {
    font-size: 12px;
    color: var(--ox-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
