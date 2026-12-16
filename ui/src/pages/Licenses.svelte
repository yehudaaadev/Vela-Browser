<script lang="ts">
  import { onMount } from 'svelte';
  import { Info } from '@lucide/svelte';
  import { fetchLicenses, type BootstrapState } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';

  interface Props {
    state: BootstrapState;
  }

  let { state: s }: Props = $props();
  let notices = $state('');
  const tr = $derived(t(s.locale));

  onMount(() => {
    fetchLicenses()
      .then((text) => {
        notices = text;
      })
      .catch(() => {});
  });
</script>

<main class="page-wrap">
  <Card>
    <div class="page-head">
      <h1 class="heading-row"><Info size={20} aria-hidden="true" /> {tr.licensesHeading}</h1>
      <a href="#/about">{tr.backToAbout}</a>
    </div>
    <pre class="notices">{notices}</pre>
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
  .notices {
    white-space: pre-wrap;
    font-family: var(--ox-font-mono);
    font-size: 12px;
    background: var(--ox-bg-subtle);
    padding: var(--ox-space-4);
    border-radius: var(--ox-radius-md);
    border: 1px solid var(--ox-border-subtle);
    overflow-x: auto;
  }
</style>
