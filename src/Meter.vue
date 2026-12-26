<script setup lang="ts">
import { computed } from 'vue';
import { fmt } from './api';
const props = defineProps<{
  field: 'read' | 'write';
  kind: string;
  running: boolean;
  actual?: number | null;
}>();
// Dial full scale in MB/s for 4 KiB queue-depth-1 rates: [read, write] per interface.
const SCALE: Record<string, [number, number]> = {
  HDD: [2.5, 2.5],
  'SATA SSD': [60, 140],
};
const refSpeed = computed(
  () => (SCALE[props.kind] ?? [100, 250])[props.field === 'read' ? 0 : 1],
);
</script>
<template>
  <div class="meter" :id="field === 'read' ? 'read' : 'write-speed'">
    <div class="metric-label">{{ field === 'read' ? '随机读取' : '随机写入' }}</div>
    <div class="speed-gauge">
      <svg viewBox="0 0 220 146" aria-hidden="true">
        <defs>
          <linearGradient :id="'arc-speed-' + field">
            <stop stop-color="var(--start)" />
            <stop offset="1" stop-color="var(--stroke)" />
          </linearGradient>
        </defs>
        <g fill="none" stroke-linecap="round">
          <path d="M20 118A91 91 0 1 1 200 118" stroke="var(--track)" stroke-width="14" />
          <path
            v-if="actual"
            class="speed-line"
            pathLength="100"
            d="M20 118A91 91 0 1 1 200 118"
            :stroke="'url(#arc-speed-' + field + ')'"
            stroke-width="14"
            :stroke-dasharray="Math.min(100, (actual * 100) / refSpeed) + ' 100'"
          />
        </g>
      </svg>
      <div class="speed-reading">
        <b>{{ fmt(actual) }}</b
        ><small>MB/s</small>
      </div>
    </div>
  </div>
</template>
