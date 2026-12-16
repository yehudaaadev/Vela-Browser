<script lang="ts">
  import { onMount } from 'svelte';
  import { Bookmark } from '@lucide/svelte';
  import { fetchBookmarks, postApi, safeHref, type BookmarkItem, type BootstrapState } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';
  import EmptyState from '../components/EmptyState.svelte';

  interface Props {
    state: BootstrapState;
  }

  let { state: s }: Props = $props();
  let items = $state<BookmarkItem[]>([]);
  let importInput = $state<HTMLInputElement | null>(null);
  let statusMsg = $state('');
  const tr = $derived(t(s.locale));

  let selectedFolder = $state('');
  const folders = $derived(
    Array.from(new Set(items.map((b) => (b.folder ?? '').trim()).filter(Boolean)))
  );
  const visibleItems = $derived(
    selectedFolder ? items.filter((b) => (b.folder ?? '').trim() === selectedFolder) : items
  );

  async function load() {
    items = await fetchBookmarks();
  }

  async function removeItem(id: number) {
    await postApi(`bookmarks/remove?id=${encodeURIComponent(String(id))}`);
    await load();
  }

  async function importHtml() {
    const file = importInput?.files?.[0];
    if (!file) return;
    const text = await file.text();
    const res = await postApi('bookmarks/import', text);
    if (res.ok) {
      const data = await res.json().catch(() => ({}));
      statusMsg = typeof data.added === 'number' ? `Imported ${data.added} bookmarks.` : '';
    }
    await load();
  }

  onMount(() => {
    load().catch(() => {});
  });
</script>

<main class="page-wrap">
  <Card>
    <div class="page-head">
      <h1 class="heading-row"><Bookmark size={20} aria-hidden="true" /> {tr.navBookmarks}</h1>
      <a href="#/newtab">{tr.backToNewtab}</a>
    </div>

    <div class="import-bar">
      <label for="bm-import-file">{tr.bookmarksImportLabel}</label>
      <input id="bm-import-file" type="file" accept=".html,.htm" bind:this={importInput} />
      <button type="button" onclick={importHtml}>{tr.bookmarksImportBtn}</button>
    </div>

    {#if statusMsg}
      <p class="status-note" role="status">{statusMsg}</p>
    {/if}

    {#if items.length === 0}
      <EmptyState message={tr.emptyBookmarks} />
    {:else}
      {#if folders.length > 0}
        <div class="folder-chips" role="tablist" aria-label="Bookmark folders">
          <button
            type="button"
            class="chip"
            class:active={selectedFolder === ''}
            onclick={() => (selectedFolder = '')}
          >
            {tr.bookmarksAllFolders} ({items.length})
          </button>
          {#each folders as folder (folder)}
            <button
              type="button"
              class="chip"
              class:active={selectedFolder === folder}
              onclick={() => (selectedFolder = folder)}
            >
              {folder}
            </button>
          {/each}
        </div>
      {/if}
      <ul class="item-list">
        {#each visibleItems as b (b.id)}
          <li class="item-row">
            <div class="item-meta">
              <div class="bm-title-row">
                <a href={safeHref(b.url)}>{b.title || b.url}</a>
                {#if b.folder}
                  <span class="folder-badge">{b.folder}</span>
                {/if}
              </div>
              <span class="item-url">{b.url}</span>
            </div>
            <button
              type="button"
              aria-label={`${tr.btnRemove} ${b.title || b.url}`}
              onclick={() => removeItem(b.id)}
            >
              {tr.btnRemove}
            </button>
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
  .import-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--ox-space-2);
    margin-bottom: var(--ox-space-4);
    padding: var(--ox-space-3);
    border-radius: var(--ox-radius-md);
    background: var(--ox-bg-subtle);
  }
  .status-note {
    font-size: 12px;
    color: var(--ox-success);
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
  .item-url {
    font-size: 12px;
    color: var(--ox-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .folder-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: var(--ox-space-3) 0;
  }
  .chip {
    font-size: 12px;
    padding: 4px 10px;
    border-radius: 999px;
  }
  .chip.active {
    background: var(--ox-accent);
    color: var(--ox-on-accent);
    border-color: var(--ox-accent);
  }
  .bm-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .folder-badge {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--ox-bg-subtle);
    border: 1px solid var(--ox-border-subtle);
    color: var(--ox-text-muted);
  }
</style>
