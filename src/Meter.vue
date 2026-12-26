<script setup lang="ts">
import { computed } from 'vue';
import { fmt } from './api';
const props = defineProps<{
  field: 'read' | 'write' | 'seqRead' | 'seqWrite';
  kind: string;
  running: boolean;
  actual?: number | null;
}>();
const LABEL: Record<typeof props.field, string> = {
  read: '随机读取',
  write: '随机写入',
  seqRead: '连续读取',
  seqWrite: '连续写入',
};
// Dial full scale in MB/s: 4 KiB queue-depth-1 rates and 1 MiB sequential rates.
const RANDOM_SCALE: Record<string, [number, number]> = {
  HDD: [2.5, 2.5],
  'SATA SSD': [60, 140],
};
const SEQ_SCALE: Record<string, [number, number]> = {
  HDD: [180, 180],
  'SATA SSD': [560, 530],
};
const refSpeed = computed(() => {
  const sequential = props.field.startsWith('seq');
  const table = sequential ? SEQ_SCALE : RANDOM_SCALE;
  const pair = table[props.kind] ?? (sequential ? [3500, 3500] : [100, 250]);
  return pair[props.field.endsWith('Write') ? 1 : 0];
});
</script>
<template>
  <div class="meter" :class="{ write: field === 'write' || field === 'seqWrite' }">
    <div class="metric-label">{{ LABEL[field] }}</div>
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
