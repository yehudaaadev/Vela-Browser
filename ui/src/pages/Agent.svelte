<script lang="ts">
  import { onMount } from 'svelte';
  import { Bot } from '@lucide/svelte';
  import { fetchAgentLog, postApi, type BootstrapState } from '../lib/api';
  import { t } from '../lib/i18n';
  import Card from '../components/Card.svelte';

  interface Props {
    state: BootstrapState;
    onReload: () => Promise<void>;
  }

  let { state: s, onReload }: Props = $props();
  let entries = $state<string[]>([]);
  let mcpConnected = $state(false);
  const tr = $derived(t(s.locale));

  async function loadLog() {
    entries = await fetchAgentLog();
  }

  async function runOp(op: string) {
    await postApi(`agent/action?op=${encodeURIComponent(op)}`);
    if (op === 'register_mcp') {
      mcpConnected = true;
    }
    setTimeout(async () => {
      await onReload();
      await loadLog();
    }, 150);
  }

  onMount(() => {
    loadLog().catch(() => {});
  });
</script>

<main class="page-wrap">
  <Card>
    <div class="page-head">
      <h1 class="heading-row"><Bot size={20} aria-hidden="true" /> {tr.agentHeading}</h1>
      <a href="#/newtab">{tr.backToNewtab}</a>
    </div>
    <p>{tr.agentDesc}</p>

    <div class="status-row">
      <span class="pill" class:active={s.agent_on}>
        <Bot size={13} aria-hidden="true" />
        {#if s.agent_on}
          Running on 127.0.0.1:{s.agent_port}
        {:else}
          Off (default)
        {/if}
      </span>
    </div>

    <div class="ag-actions">
      <button type="button" class="primary" onclick={() => runOp('toggle')}>
        {s.agent_on ? tr.agentDisable : tr.agentEnable}
      </button>
      <button type="button" onclick={() => runOp('copy_token')}>{tr.agentCopyToken}</button>
      <button type="button" onclick={() => runOp('pause')}>
        {s.agent_task_paused ? tr.agentResume : tr.agentPause}
      </button>
      <button type="button" onclick={() => runOp('stop')}>{tr.agentStopTask}</button>
      <button type="button" class="danger" onclick={() => runOp('kill')}>{tr.agentKill}</button>
      <button type="button" onclick={() => runOp('register_mcp')}>
        {mcpConnected ? 'Connected to AI Clients' : 'Auto-Connect AI Clients'}
      </button>
    </div>

    <h2>{tr.agentMcpHeading}</h2>
    <p>
      Point Claude Code, Cursor, or any MCP client to <code>oxyn-mcp-stdio.exe</code> (or Streamable
      HTTP at <code>http://127.0.0.1:{s.agent_port}/mcp</code> with Bearer token).
    </p>
    <pre class="code-block">{`{
  "mcpServers": {
    "oxyn": { "command": "oxyn-mcp-stdio.exe" }
  }
}`}</pre>

    <h2>{tr.agentDomainsHeading}</h2>
    {#if s.agent_allowed_domains.length === 0}
      <p>{tr.agentDomainsEmpty}</p>
    {:else}
      <ul class="pill-list">
        {#each s.agent_allowed_domains as d (d)}
          <li class="pill">{d}</li>
        {/each}
      </ul>
    {/if}

    <h2>{tr.agentAuditHeading}</h2>
    {#if entries.length === 0}
      <p>{tr.agentAuditEmpty}</p>
    {:else}
      <ul class="audit-list">
        {#each [...entries].reverse() as line, i (`${i}-${line}`)}
          <li class="audit-line"><code>{line}</code></li>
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
    margin-bottom: var(--ox-space-2);
  }
  .heading-row {
    display: inline-flex;
    align-items: center;
    gap: var(--ox-space-2);
    margin: 0;
  }
  .status-row {
    margin: var(--ox-space-3) 0;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: var(--ox-radius-pill);
    border: 1px solid var(--ox-border-subtle);
    background: var(--ox-bg-subtle);
    font-size: 12px;
    font-weight: 500;
  }
  .pill.active {
    border-color: var(--ox-agent-accent);
    background: var(--ox-agent-tint);
    color: var(--ox-agent-accent);
  }
  .ag-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--ox-space-2);
    margin: var(--ox-space-4) 0;
  }
  .code-block {
    background: var(--ox-bg-subtle);
    border: 1px solid var(--ox-border-subtle);
    border-radius: var(--ox-radius-md);
    padding: var(--ox-space-3);
    overflow: auto;
    font-family: var(--ox-font-mono);
    font-size: 12px;
  }
  .pill-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .audit-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .audit-line {
    padding: 6px 0;
    border-bottom: 1px solid var(--ox-border-subtle);
    word-break: break-all;
    font-size: 12px;
  }
</style>
