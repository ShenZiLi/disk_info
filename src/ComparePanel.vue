<script setup lang="ts">
import { computed, ref } from 'vue';
import { type Drive, fmt, graphic, driveName, dateTime } from './api';
import { history, historyError } from './store';
import Modal from './Modal.vue';
import Icon from './Icon.vue';
const props = defineProps<{ drives: Drive[]; selected: Drive }>();
defineEmits<{ close: []; speed: [Drive] }>();
const ids = ref([props.selected.id, props.drives.find((d) => d.id !== props.selected.id)?.id ?? '']);
const pair = computed(() => ids.value.map((id) => props.drives.find((d) => d.id === id)!));
const latest = computed(() => pair.value.map((d) => history[d.id]?.speeds[0]));
const labels = [
  { label: '类型 / 容量', read: (d: Drive) => d.kind + ' · ' + d.size },
  { label: '当前温度', read: (d: Drive) => (d.temp == null ? '—' : d.temp + ' °C') },
  { label: '通电时间', read: (d: Drive) => (d.hours == null ? '—' : fmt(d.hours) + ' 小时') },
  { label: '通电次数', read: (d: Drive) => fmt(d.cycles) },
  { label: '累计写入', read: (d: Drive) => (d.writtenTb == null ? '—' : fmt(d.writtenTb, 2) + ' TB') },
];
const fields = ['read', 'write'] as const;
function peak(field: 'read' | 'write') {
  return latest.value.every(Boolean) ? Math.max(...latest.value.map((v) => v?.[field] ?? 0)) : 0;
}
function alertLabel(d: Drive) {
  const count = d.metrics.filter((m) => m.status === '需关注' || m.status === '危险').length;
  if (count) return count + ' 项需关注';
  if (d.level === 'unknown') return '数据不足';
  return d.level === 'good' ? '未见异常' : '建议备份';
}
</script>
<template>
  <Modal title="双盘对比" id="compare" icon="pair-icon" @close="$emit('close')">
    <div class="pair-head">
      <template v-for="(d, index) in pair" :key="index">
        <button v-if="index" id="swap" aria-label="交换左右硬盘" title="交换左右硬盘" @click="ids.reverse()">
          <Icon name="swap-icon" />
        </button>
        <div class="pair-choice">
          <svg class="drive" viewBox="0 0 114 90" aria-hidden="true"><use :href="'#' + graphic(d)" /></svg>
          <div>
            <div class="pick">
              <select v-model="ids[index]" :aria-label="index ? '右侧硬盘' : '左侧硬盘'">
                <option
                  v-for="(option, n) in drives"
                  :key="option.id"
                  :value="option.id"
                  :disabled="option.id === ids[1 - index]"
                >
                  {{ option.volumes.length ? driveName(option) : '硬盘 ' + (n + 1) }}
                </option></select
              ><Icon name="down" />
            </div>
            <div class="sub">{{ d.model }}</div>
          </div>
        </div>
      </template>
    </div>
    <div id="comparison" aria-live="polite" :key="ids.join(':')">
      <div class="pair-line pair-score">
        <template v-for="(d, index) in pair" :key="d.id">
          <span v-if="index">健康评分</span>
          <div class="pair-grade" :class="d.level" :title="d.reason">
            <div class="pair-ring">
              <svg viewBox="0 0 80 80" aria-hidden="true">
                <circle cx="40" cy="40" r="36" stroke="var(--track)" stroke-width="6" fill="none" />
                <circle
                  v-if="d.score"
                  cx="40"
                  cy="40"
                  r="36"
                  stroke="currentColor"
                  stroke-width="6"
                  stroke-linecap="round"
                  fill="none"
                  pathLength="100"
                  :stroke-dasharray="d.score + ' 100'"
                />
              </svg>
              <b>{{ d.score ?? '—' }}</b>
            </div>
            <div>
              {{ d.state }}<small>{{ alertLabel(d) }}</small>
            </div>
          </div>
        </template>
      </div>
      <div v-for="item in labels" :key="item.label" class="pair-line">
        <template v-for="(d, i) in pair" :key="d.id">
          <span v-if="i">{{ item.label }}</span>
          <div>{{ item.read(d) }}</div>
        </template>
      </div>
      <div v-for="field in fields" :key="field" class="pair-line pair-speed">
        <template v-for="(speed, i) in latest" :key="i">
          <span v-if="i">{{ field === 'read' ? '顺序读取' : '顺序写入' }}</span>
          <div v-if="speed">
            {{ fmt(speed[field]) }} <small>MB/s</small>
            <i v-if="peak(field)" :style="{ '--ratio': (speed[field] / peak(field)) * 100 + '%' }"></i>
          </div>
          <div class="none" v-else>{{ historyError[ids[i]] ? '读取失败' : '未测速' }}</div>
        </template>
      </div>
    </div>
    <div class="pair-line pair-actions">
      <template v-for="(d, i) in pair" :key="d.id">
        <span v-if="i">最近测速</span>
        <button @click="$emit('speed', d)" aria-haspopup="dialog" :aria-label="driveName(d) + ' 测速'">
          {{ latest[i] ? '查看测速' : '去测速' }}<small v-if="latest[i]">{{ dateTime(latest[i].at) }}</small>
        </button>
      </template>
    </div>
  </Modal>
</template>
