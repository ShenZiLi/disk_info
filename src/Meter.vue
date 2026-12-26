<script setup lang="ts">
import { computed } from 'vue';
import { fmt, speedText, type Spec } from './api';
const props = defineProps<{
  field: 'read' | 'write';
  kind: string;
  running: boolean;
  actual?: number | null;
  spec?: Spec;
}>();
const limit = computed(() => props.spec?.[props.field]);
const refSpeed = computed(
  () => limit.value || (props.kind === 'HDD' ? 250 : props.kind === 'SATA SSD' ? 650 : 8000),
);
const percent = computed(() =>
  limit.value && props.actual != null && !props.running ? (props.actual / limit.value) * 100 : null,
);
const difference = computed(() => {
  if (!limit.value || props.actual == null) return '';
  const delta = props.actual - limit.value;
  return Math.abs(delta) < 0.05 ? '与标称相同' : (delta > 0 ? '高出 ' : '低于 ') + speedText(Math.abs(delta));
});
</script>
<template>
  <div class="meter" :id="field === 'read' ? 'read' : 'write-speed'">
    <div class="metric-label">{{ field === 'read' ? '顺序读取' : '顺序写入' }}</div>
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
    <div v-if="spec" class="spec-metrics">
      <template v-if="limit != null && limit > 0">
        官方上限<b>{{ speedText(limit) }}</b>
        <div class="spec-relative">
          <template v-if="percent !== null"
            ><strong>标称的 {{ percent.toFixed(1) }}%</strong><span>{{ difference }}</span></template
          >
          <template v-else>{{ running ? '测速完成后对比' : '等待测速' }}</template>
        </div>
      </template>
      <template v-else>官方未单列{{ field === 'read' ? '读取' : '写入' }}速度</template>
    </div>
  </div>
</template>
