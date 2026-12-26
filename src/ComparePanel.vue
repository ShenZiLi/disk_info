<script setup lang="ts">
import { computed, ref } from 'vue';
import { type Drive, type Speed, fmt, graphic, driveName, dateTime, hoursText } from './api';
import { history, historyError, hoursUnit } from './store';
import Modal from './Modal.vue';
import Icon from './Icon.vue';
import Select from './Select.vue';
const props = defineProps<{ drives: Drive[]; selected: Drive }>();
defineEmits<{ close: []; speed: [Drive] }>();
const ids = ref([props.selected.id, props.drives.find((d) => d.id !== props.selected.id)?.id ?? '']);
const pair = computed(() => ids.value.map((id) => props.drives.find((d) => d.id === id)!));
const latest = computed(() => pair.value.map((d) => history[d.id]?.speeds[0]));
const labels = [
  { label: '类型 / 容量', read: (d: Drive) => d.kind + ' · ' + d.size },
  { label: '当前温度', read: (d: Drive) => (d.temp == null ? '—' : d.temp + ' °C') },
  {
    label: '通电时间',
    read: (d: Drive) => hoursText(d.hours, hoursUnit.value),
  },
  { label: '通电次数', read: (d: Drive) => fmt(d.cycles) },
  { label: '累计写入', read: (d: Drive) => (d.writtenTb == null ? '—' : fmt(d.writtenTb, 1) + ' TB') },
];
type SpeedField = 'read' | 'write' | 'seqRead' | 'seqWrite';
// Older runs stored only one pair: sequential runs kept their values in read/write.
function value(speed: Speed | undefined, field: SpeedField): number | null {
  if (!speed) return null;
  if (field === 'read' || field === 'write') return speed[field];
  if (speed.seqRead != null && speed.seqWrite != null) return field === 'seqRead' ? speed.seqRead : speed.seqWrite;
  if (speed.mode === 'sequential') return field === 'seqRead' ? speed.read : speed.write;
  return null;
}
const speedRows = [
  {
    label: '随机读写',
    fields: [
      { key: 'read', name: '读取' },
      { key: 'write', name: '写入' },
    ] as const,
  },
  {
    label: '连续读写',
    fields: [
      { key: 'seqRead', name: '读取' },
      { key: 'seqWrite', name: '写入' },
    ] as const,
  },
];
function peak(field: SpeedField) {
  const values = latest.value.map((speed) => value(speed, field));
  return values.every((v) => v != null) ? Math.max(...(values as number[])) : 0;
}
function missingText(index: number, field: SpeedField) {
  if (!latest.value[index]) return historyError[ids.value[index]] ? '读取失败' : '未测速';
  if (field === 'seqRead' || field === 'seqWrite') return latest.value[index]?.mode === 'random' ? '仅随机' : '未测';
  return latest.value[index]?.mode === 'sequential' ? '仅顺序' : '未测';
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
              <Select
                v-model="ids[index]"
                class="pick"
                :label="index ? '右侧硬盘' : '左侧硬盘'"
                :options="drives.map((option, n) => ({ value: option.id, label: option.volumes.length ? driveName(option) : '硬盘 ' + (n + 1), disabled: option.id === ids[1 - index] }))"
              />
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
      <div v-for="row in speedRows" :key="row.label" class="pair-line pair-speed">
        <template v-for="(speed, i) in latest" :key="i">
          <span v-if="i">{{ row.label }}</span>
          <div class="speed-pair">
            <div
              v-for="part in row.fields"
              :key="part.key"
              class="speed-item"
              :class="{ write: part.key === 'write' || part.key === 'seqWrite' }"
            >
              <span class="speed-name">{{ part.name }}</span>
              <template v-if="value(speed, part.key) != null">
                <b>{{ fmt(value(speed, part.key)) }} <small>MB/s</small></b>
                <i
                  v-if="peak(part.key)"
                  :style="{ '--ratio': ((value(speed, part.key) ?? 0) / peak(part.key)) * 100 + '%' }"
                ></i>
              </template>
              <template v-else>
                <b class="none">{{ missingText(i, part.key) }}</b>
                <i class="empty"></i>
              </template>
            </div>
          </div>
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
