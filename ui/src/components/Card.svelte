<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    children: Snippet;
  }

  let { children }: Props = $props();
</script>

<section class="ox-card">
  {@render children()}
</section>

<style>
  .ox-card {
    background: var(--ox-bg-surface);
    border: 1px solid var(--ox-border-subtle);
    border-radius: var(--ox-radius-lg);
    padding: var(--ox-space-6);
    box-shadow: var(--ox-shadow-sm);
  }
</style>
