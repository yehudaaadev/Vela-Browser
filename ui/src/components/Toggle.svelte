<script lang="ts">
  interface Props {
    checked: boolean;
    label: string;
    onchange: (next: boolean) => void;
  }

  let { checked, label, onchange }: Props = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  class="ox-toggle"
  class:checked
  onclick={() => onchange(!checked)}
>
  <span class="thumb"></span>
</button>

<style>
  .ox-toggle {
    position: relative;
    width: 40px;
    height: 22px;
    padding: 0;
    border-radius: var(--ox-radius-pill);
    border: 1px solid var(--ox-border-strong);
    background: var(--ox-bg-subtle);
    flex-shrink: 0;
  }
  .ox-toggle.checked {
    background: var(--ox-accent);
    border-color: var(--ox-accent);
  }
  .thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--ox-text-primary);
    transition: transform var(--ox-motion-fast) ease;
  }
  .ox-toggle.checked .thumb {
    transform: translateX(18px);
    background: var(--ox-on-accent);
  }
</style>
