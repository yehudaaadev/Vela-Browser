<script lang="ts">
  import { Keyboard } from '@lucide/svelte';
  import type { BootstrapState } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';

  interface Props {
    state: BootstrapState;
  }

  let { state: s }: Props = $props();
  const tr = $derived(t(s.locale));

  const shortcuts: ReadonlyArray<[string, string]> = [
    ['Ctrl+B', 'Toggle Vela Rail sidebar (expand / collapse)'],
    ['Ctrl+K', 'Open Floating Command Bar (URL, search, tabs)'],
    ['Ctrl+T', 'Open a new tab'],
    ['Ctrl+W', 'Close current tab'],
    ['Ctrl+Shift+T', 'Reopen last closed tab'],
    ['Ctrl+Shift+A', 'Search open and recently closed tabs'],
    ['Ctrl+Tab / Ctrl+1..9', 'Switch between open tabs'],
    ['Ctrl+Shift+P', 'Pin or unpin active tab'],
    ['Ctrl+L', 'Focus address bar'],
    ['Ctrl+D', 'Bookmark current page'],
    ['Ctrl+P', 'Print current page'],
    ['Ctrl+Shift+S', 'Save current page as PDF'],
    ['Ctrl+F / Esc', 'Find in page / close find bar'],
    ['F5', 'Reload current page'],
    ['F6 / Shift+F6', 'Cycle keyboard focus across chrome and page'],
    ['F11', 'Toggle fullscreen'],
    ['Ctrl+Shift+N', 'Open Private Window (agent disabled)'],
    ['Ctrl+Shift+E', 'Toggle tracker blocker on current site'],
    ['Ctrl+Shift+K', 'AI Agent Kill Switch (immediate stop)'],
    ['Ctrl+/', 'Open this keyboard shortcuts guide']
  ];
</script>

<main class="page-wrap">
  <Card>
    <div class="page-head">
      <h1 class="heading-row"><Keyboard size={20} aria-hidden="true" /> {tr.shortcutsHeading}</h1>
      <a href="#/newtab">{tr.backToNewtab}</a>
    </div>
    <p>{tr.shortcutsDesc}</p>

    <table class="shortcut-table">
      <caption class="sr-only">{tr.shortcutsHeading}</caption>
      <thead>
        <tr>
          <th scope="col">Action</th>
          <th scope="col" class="key-col">Shortcut</th>
        </tr>
      </thead>
      <tbody>
        {#each shortcuts as [keys, action] (keys)}
          <tr>
            <td>{action}</td>
            <td class="key-col"><code>{keys}</code></td>
          </tr>
        {/each}
      </tbody>
    </table>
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
    margin-bottom: var(--ox-space-2);
  }
  .heading-row {
    display: inline-flex;
    align-items: center;
    gap: var(--ox-space-2);
    margin: 0;
  }
  .shortcut-table {
    width: 100%;
    border-collapse: collapse;
    margin-top: var(--ox-space-4);
  }
  .shortcut-table th,
  .shortcut-table td {
    text-align: left;
    padding: 10px 0;
    border-top: 1px solid var(--ox-border-subtle);
  }
  .shortcut-table thead th {
    border-top: none;
    color: var(--ox-text-muted);
    font-size: 12px;
    font-weight: 600;
  }
  .key-col {
    text-align: right;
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
