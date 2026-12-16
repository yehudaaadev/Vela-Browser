<script lang="ts">
  import { TriangleAlert } from '@lucide/svelte';
  import { safeHref, type BootstrapState } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';

  interface Props {
    state: BootstrapState;
    kind: string;
    url: string;
    detail: string;
  }

  let { state: s, kind, url, detail }: Props = $props();
  const tr = $derived(t(s.locale));

  const copy = $derived.by(() => {
    switch (kind) {
      case 'offline':
        return {
          heading: 'You appear to be offline',
          summary:
            'Vela could not reach the network. Check your Wi-Fi or Ethernet connection and try again.',
          cert: false
        };
      case 'dns':
        return {
          heading: "This site can't be reached",
          summary:
            'The domain name could not be resolved. Check the spelling of the address or your DNS settings.',
          cert: false
        };
      case 'cert':
        return {
          heading: 'Your connection is not private',
          summary:
            "The site's TLS certificate could not be verified. Attackers may be trying to intercept your connection.",
          cert: true
        };
      case 'policy':
        return {
          heading: 'Navigation blocked by Vela security policy',
          summary: 'This request was blocked to protect your session or local privacy boundaries.',
          cert: false
        };
      default:
        return {
          heading: 'Unable to load this page',
          summary: 'An unexpected network or page error interrupted loading.',
          cert: false
        };
    }
  });

  const retryUrl = $derived(safeHref(url));
  const canRetry = $derived(retryUrl !== '#');
</script>

<main class="page-wrap">
  <Card>
    <h1 class="heading-row"><TriangleAlert size={20} aria-hidden="true" /> {copy.heading}</h1>
    <p>{copy.summary}</p>
    {#if url}
      <p>Address: <code>{url}</code></p>
    {/if}
    {#if detail}
      <p class="detail">Details: <code>{detail}</code></p>
    {/if}

    <div class="actions">
      <button type="button" onclick={() => window.history.back()}>{tr.btnGoBack}</button>
      {#if canRetry}
        <a class="btn-link primary" href={retryUrl}>{tr.btnTryAgain}</a>
      {/if}
      <a class="btn-link" href="#/newtab">{tr.backToNewtab}</a>
    </div>

    {#if copy.cert}
      <details class="advanced">
        <summary>Advanced (not recommended)</summary>
        <p class="cert-warn">
          <strong>Warning:</strong> Certificate errors usually indicate a misconfigured server,
          captive portal, or active man-in-the-middle attack. Vela does not allow blind
          click-through bypasses for invalid TLS certificates.
        </p>
      </details>
    {/if}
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
  .detail {
    font-size: 12px;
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
    background: var(--ox-bg-hover);
  }
  .btn-link.primary:hover {
    background: var(--ox-accent);
  }
  .advanced {
    margin-top: var(--ox-space-4);
  }
  .advanced summary {
    cursor: pointer;
    color: var(--ox-text-secondary);
  }
  .cert-warn {
    margin-top: var(--ox-space-2);
    color: var(--ox-danger);
  }
</style>
