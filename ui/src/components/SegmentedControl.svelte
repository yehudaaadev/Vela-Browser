<script lang="ts">
  interface Option {
    value: string;
    label: string;
  }

  interface Props {
    options: Option[];
    value: string;
    ariaLabel: string;
    onchange: (val: string) => void;
  }

  let { options, value, ariaLabel, onchange }: Props = $props();
</script>

<div class="ox-seg" role="radiogroup" aria-label={ariaLabel}>
  {#each options as opt (opt.value)}
    <button
      type="button"
      role="radio"
      aria-checked={value === opt.value}
      class="seg-btn"
      class:active={value === opt.value}
      onclick={() => onchange(opt.value)}
    >
      {opt.label}
    </button>
  {/each}
</div>

<style>
  .ox-seg {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    background: var(--ox-bg-subtle);
    border: 1px solid var(--ox-border-subtle);
    border-radius: var(--ox-radius-md);
  }
  .seg-btn {
    border: none;
    background: transparent;
    padding: 5px 12px;
    border-radius: var(--ox-radius-sm);
    color: var(--ox-text-secondary);
  }
  .seg-btn.active {
    background: var(--ox-bg-surface);
    color: var(--ox-text-primary);
    box-shadow: var(--ox-shadow-sm);
  }
</style>
