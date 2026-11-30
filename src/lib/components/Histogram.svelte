<script lang="ts">
  import { onMount } from "svelte";
  import uPlot from "uplot";
  import "uplot/dist/uPlot.min.css";
  import { t, tn } from "#lib/i18n/index.svelte.ts";

  interface Props {
    /** `[unix seconds, count]` points. */
    points: [number, number][];
    stepS: number;
    from: number;
    to: number;
    /** Called with an epoch-ms range selected by dragging. */
    onSelect: (from: number, to: number) => void;
  }
  let { points, stepS, from, to, onSelect }: Props = $props();

  let host: HTMLDivElement;
  let plot: uPlot | undefined;
  let width = $state(0);

  function css(name: string) {
    return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  }

  function build() {
    plot?.destroy();
    if (!host || width === 0) return;
    const bars = uPlot.paths.bars!({ size: [0.9, 40], align: 1 });
    plot = new uPlot(
      {
        width,
        height: 90,
        padding: [6, 8, 0, 0],
        legend: { show: false },
        cursor: { drag: { x: true, y: false, setScale: false }, points: { show: false } },
        scales: { x: { time: true, range: () => [from / 1000, to / 1000] } },
        axes: [
          { stroke: css("--text-dim"), grid: { show: false }, ticks: { size: 3 }, size: 24, font: "11px system-ui" },
          {
            stroke: css("--text-dim"),
            grid: { stroke: css("--border"), width: 1 },
            ticks: { show: false },
            size: 40,
            font: "11px system-ui",
            splits: (u) => {
              const max = u.scales.y.max ?? 0;
              return max > 0 ? [0, Math.round(max / 2), Math.round(max)] : [0];
            },
          },
        ],
        series: [{}, { paths: bars, fill: css("--accent"), stroke: css("--accent"), points: { show: false } }],
        hooks: {
          setSelect: [
            (u) => {
              if (u.select.width < 3) return;
              const a = u.posToVal(u.select.left, "x") * 1000;
              const b = u.posToVal(u.select.left + u.select.width, "x") * 1000;
              u.setSelect({ left: 0, top: 0, width: 0, height: 0 }, false);
              onSelect(Math.round(a), Math.round(b));
            },
          ],
        },
      },
      [points.map((p) => p[0]), points.map((p) => p[1])],
      host,
    );
  }

  onMount(() => {
    const ro = new ResizeObserver(([e]) => (width = Math.floor(e.contentRect.width)));
    ro.observe(host);
    return () => {
      ro.disconnect();
      plot?.destroy();
    };
  });

  $effect(() => {
    // Rebuild on data, range or width change.
    void [points, stepS, from, to, width];
    build();
  });

  const total = $derived(points.reduce((s, p) => s + p[1], 0));
</script>

<div class="histogram">
  <div class="plot" bind:this={host}></div>
  <div class="caption">
    {t("histogram.caption", {
      lines: tn("lines", total),
      step: stepS < 60 ? `${stepS}s` : stepS < 3600 ? `${stepS / 60}m` : `${stepS / 3600}h`,
    })}
  </div>
</div>

<style>
  .histogram {
    padding: 4px 8px 2px;
    border-bottom: 1px solid var(--border);
  }
  .plot {
    width: 100%;
    height: 90px;
  }
  .plot :global(.u-select) {
    background: var(--accent-soft);
  }
  .caption {
    font-size: 11px;
    color: var(--text-dim);
    text-align: right;
  }
</style>
