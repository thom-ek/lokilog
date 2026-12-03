<script lang="ts">
  import { onMount } from "svelte";
  import uPlot from "uplot";
  import "uplot/dist/uPlot.min.css";
  import { i18n, intlLocale, t, tn } from "#lib/i18n/index.svelte.ts";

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

  // uPlot's default time axis is 12h with US dates; Polish uses 24h and day-first dates.
  // Columns: tick increment, default, then the suffix shown when the year/month/day/hour/minute/second
  // changes from the previous tick (null = none), mode 1 = only on change.
  const [S, M, H, D] = [1, 60, 3600, 86400];
  const PL_TIME_AXIS: uPlot.Axis.Values = [
    [365 * D, "{YYYY}", null, null, null, null, null, null, 1],
    [28 * D, "{MMM}", "\n{YYYY}", null, null, null, null, null, 1],
    [D, "{D}.{MM}", "\n{YYYY}", null, null, null, null, null, 1],
    [H, "{HH}:{mm}", "\n{D}.{MM}.{YYYY}", null, "\n{D}.{MM}", null, null, null, 1],
    [M, "{HH}:{mm}", "\n{D}.{MM}.{YYYY}", null, "\n{D}.{MM}", null, null, null, 1],
    [S, ":{ss}", "\n{D}.{MM}.{YYYY} {HH}:{mm}", null, "\n{D}.{MM} {HH}:{mm}", null, "\n{HH}:{mm}", null, 1],
    [S / 1000, ":{ss}.{fff}", "\n{D}.{MM}.{YYYY} {HH}:{mm}", null, "\n{D}.{MM} {HH}:{mm}", null, "\n{HH}:{mm}", null, 1],
  ];

  /** Month and weekday names for uPlot's date templates, in the UI language. */
  function dateNames(locale: string): uPlot.DateNames {
    const names = (opts: Intl.DateTimeFormatOptions, dates: Date[]) =>
      dates.map((d) => new Intl.DateTimeFormat(locale, opts).format(d));
    const months = Array.from({ length: 12 }, (_, i) => new Date(2000, i, 1));
    const days = Array.from({ length: 7 }, (_, i) => new Date(2000, 0, 2 + i)); // 2000-01-02 is a Sunday
    return {
      MMMM: names({ month: "long" }, months),
      MMM: names({ month: "short" }, months),
      WWWW: names({ weekday: "long" }, days),
      WWW: names({ weekday: "short" }, days),
    };
  }

  function build() {
    plot?.destroy();
    if (!host || width === 0) return;
    const bars = uPlot.paths.bars!({ size: [0.9, 40], align: 1 });
    const names = dateNames(intlLocale());
    plot = new uPlot(
      {
        width,
        height: 90,
        padding: [6, 8, 0, 0],
        legend: { show: false },
        fmtDate: (tpl) => uPlot.fmtDate(tpl, names),
        cursor: { drag: { x: true, y: false, setScale: false }, points: { show: false } },
        scales: { x: { time: true, range: () => [from / 1000, to / 1000] } },
        axes: [
          {
            stroke: css("--text-dim"),
            grid: { show: false },
            ticks: { size: 3 },
            size: 24,
            font: "11px system-ui",
            values: i18n.locale === "pl" ? PL_TIME_AXIS : undefined,
          },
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
    // Rebuild on data, range, width or language change.
    void [points, stepS, from, to, width, i18n.locale];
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
