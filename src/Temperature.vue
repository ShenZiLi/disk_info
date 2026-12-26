<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { type Drive, type Sample, dateTime } from './api';
import Icon from './Icon.vue';
const props = defineProps<{ d: Drive; samples: Sample[]; checked: number; error?: string }>();
const hours = ref(24);
const active = ref<number>();
const plot = ref<HTMLElement>();
const chart = computed(() => {
  const end = props.checked;
  const span = hours.value * 3600000;
  const start = end - span;
  const samples = props.samples
    .map((s) => ({ ...s, time: Date.parse(s.at) }))
    .filter((s) => Number.isFinite(s.temp) && s.time >= start && s.time <= end + 5000);
  if (props.d.temp != null && (!samples.length || samples[samples.length - 1].time < end - 60000))
    samples.push({ time: end, temp: props.d.temp, at: new Date(end).toISOString() });
  const temps = samples.map((s) => s.temp);
  const low = Math.floor(Math.min(20, ...temps.map((t) => t - 2)) / 5) * 5;
  const step = Math.ceil((Math.max(50, ...temps.map((t) => t + 2)) - low) / 15) * 5;
  const ticks = Array.from({ length: 4 }, (_, i) => low + (3 - i) * step);
  const captions = Array.from({ length: 5 }, (_, i) => {
    if (i === 4) return '现在';
    const t = new Date(start + (span * i) / 4);
    return hours.value === 24
      ? t.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', hour12: false })
      : t.getMonth() + 1 + '/' + t.getDate();
  });
  const points = samples.map((s) => ({
    ...s,
    x: Math.min(600, ((s.time - start) / span) * 600),
    y: ((ticks[0] - s.temp) / step) * 50,
  }));
  // Never draw through an overnight pause or missing telemetry.
  const groups: (typeof points)[] = [];
  points.forEach((point, i) => {
    if (!i || point.time - points[i - 1].time > 8 * 60000) groups.push([]);
    groups[groups.length - 1].push(point);
  });
  const lines = groups.map((group) => {
    const first = group[0];
    const last = group[group.length - 1];
    const line = 'M' + group.map((t) => t.x + ' ' + t.y).join(' L');
    return {
      line,
      area: line + ' L' + last.x + ' 150 H' + first.x + ' Z',
      single: group.length === 1 ? first : null,
    };
  });
  return { points, ticks, captions, lines };
});
const marker = computed(() => chart.value.points[active.value ?? chart.value.points.length - 1]);
function inspect(event: PointerEvent) {
  if (!plot.value) return;
  const rect = plot.value.getBoundingClientRect();
  const x = ((event.clientX - rect.left) / rect.width) * 600;
  let distance = Infinity;
  chart.value.points.forEach((p, i) => {
    const delta = Math.abs(p.x - x);
    if (delta < distance) {
      distance = delta;
      active.value = i;
    }
  });
  if (distance > 60) active.value = undefined;
}
watch(chart, () => (active.value = undefined));
</script>
<template>
  <section class="temperature glass">
    <div class="row">
      <h2 class="icon-title"><Icon name="temp" />硬盘温度</h2>
      <div class="period">
        <select v-model="hours" aria-label="温度趋势时段">
          <option :value="24">近 24 小时</option>
          <option :value="168">近 7 天</option></select
        ><Icon name="down" />
      </div>
    </div>
    <div class="temp-val">
      <b>{{ d.temp ?? '—' }}<span v-if="d.temp !== null">°C</span></b>
      <span v-if="error" class="sub" :title="error">历史记录不可用</span>
      <span v-else-if="d.temp === null" class="sub">未提供温度</span>
      <span v-else-if="chart.points.length < 2" class="sub">首次采样</span>
      <span v-else class="normal">已采样 {{ chart.points.length }} 次</span>
    </div>
    <div class="chart" @pointermove="inspect" @pointerleave="active = undefined">
      <div class="axis">
        <span v-for="t in chart.ticks" :key="t">{{ t }}°C</span>
      </div>
      <div class="plot" ref="plot" role="img" aria-label="温度趋势">
        <svg viewBox="0 0 600 150" preserveAspectRatio="none">
          <defs>
            <linearGradient id="fade" x2="0" y2="1">
              <stop stop-color="#308aff" stop-opacity=".36" />
              <stop offset="1" stop-color="#4eaaff" stop-opacity=".015" />
            </linearGradient>
          </defs>
          <g v-for="(group, i) in chart.lines" :key="i">
            <circle v-if="group.single" :cx="group.single.x" :cy="group.single.y" r="3" fill="var(--blue)" />
            <template v-else>
              <path :d="group.area" fill="url(#fade)" />
              <path class="curve" pathLength="1" stroke-dasharray="1" :d="group.line" />
            </template>
          </g>
        </svg>
        <template v-if="marker">
          <span class="point" :style="{ left: marker.x / 6 + '%', top: marker.y / 1.5 + '%' }"></span>
          <span
            id="tooltip"
            v-if="active !== undefined"
            :style="{
              left: 'clamp(88px,' + marker.x / 6 + '%,100% - 88px)',
              bottom: 100 - marker.y / 1.5 + '%',
            }"
            >{{ dateTime(marker.at) }}　{{ marker.temp }}°C</span
          >
        </template>
      </div>
    </div>
    <div class="chart-caption">
      <span v-for="(t, i) in chart.captions" :key="i">{{ t }}</span>
    </div>
  </section>
</template>
