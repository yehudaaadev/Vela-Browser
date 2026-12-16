<script lang="ts">
  interface Props {
    message: string;
  }

  let { message }: Props = $props();
</script>

<p class="ox-empty">{message}</p>

<style>
  .ox-empty {
    padding: var(--ox-space-6) var(--ox-space-4);
    text-align: center;
    color: var(--ox-text-muted);
    background: var(--ox-bg-subtle);
    border: 1px dashed var(--ox-border-subtle);
    border-radius: var(--ox-radius-md);
  }
</style>
