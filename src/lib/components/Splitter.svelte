<script lang="ts">
  import { t } from "#lib/i18n/index.svelte.ts";

  interface Props {
    /** Width of the panel to the left of the splitter. */
    width: number;
    min: number;
    max: number;
    onResize: (width: number) => void;
    /** Double-click action, e.g. restoring the default width. */
    onReset: () => void;
  }
  let { width, min, max, onResize, onReset }: Props = $props();

  let dragging = $state(false);

  function start(e: PointerEvent) {
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    const startX = e.clientX;
    const startW = width;
    handle.setPointerCapture(e.pointerId);
    dragging = true;
    const move = (ev: PointerEvent) => onResize(Math.min(max, Math.max(min, Math.round(startW + ev.clientX - startX))));
    const up = () => {
      dragging = false;
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", up);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="splitter" class:dragging title={t("splitter.title")} onpointerdown={start} ondblclick={onReset}></div>

<style>
  .splitter {
    width: 5px;
    margin: 0 -2px;
    flex-shrink: 0;
    z-index: 5;
    cursor: col-resize;
    touch-action: none;
  }
  .splitter:hover,
  .splitter.dragging {
    background: var(--accent);
  }
  .dragging {
    user-select: none;
  }
</style>
