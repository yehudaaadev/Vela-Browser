<script lang="ts">
  import { TriangleAlert } from '@lucide/svelte';
  import { postApi, type BootstrapState } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';

  interface Props {
    state: BootstrapState;
    url: string;
    host: string;
  }

  let { state: s, url, host }: Props = $props();
  const tr = $derived(t(s.locale));
  const canProceed = $derived(/^http:\/\//i.test(url.trim()));

  async function proceed() {
    if (!canProceed) return;
    await postApi(`https/bypass?host=${encodeURIComponent(host)}`);
    window.location.href = url;
  }
</script>

<main class="page-wrap">
  <Card>
    <h1 class="heading-row"><TriangleAlert size={20} aria-hidden="true" /> {tr.httpsHeading}</h1>
    <p>{tr.httpsIntro} {#if host}(<code>{host}</code>){/if}</p>
    {#if url}
      <p>{tr.httpsTarget} <code>{url}</code></p>
    {/if}
    <div class="actions">
      <button type="button" class="primary" onclick={() => window.history.back()}>
        {tr.btnGoBack}
      </button>
      {#if canProceed}
        <button type="button" onclick={proceed}>{tr.httpsProceed}</button>
      {/if}
    </div>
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
</style>
