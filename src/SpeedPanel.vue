<script setup lang="ts">
import { computed, ref, onBeforeUnmount } from 'vue';
import {
  api,
  type Drive,
  type Progress,
  errorText,
  fmt,
  graphic,
  driveName,
  dateTime,
  speedText,
} from './api';
import { history, historyError, removal, refreshHistory, requestAI, unsaved } from './store';
import Modal from './Modal.vue';
import Icon from './Icon.vue';
import Meter from './Meter.vue';
const props = defineProps<{ d: Drive }>();
const emit = defineEmits<{ close: [] }>();
const id = props.d.id;
const speeds = computed(() => history[id]?.speeds ?? []);
const spec = computed(() => unsaved.spec[id] ?? history[id]?.spec);
const latest = computed(() => unsaved.speed[id] ?? speeds.value[0]);
const volume = ref(
  props.d.volumes.find((v) => v.freeBytes >= 2 ** 30)?.letter ?? props.d.volumes[0]?.letter ?? '',
);
const blocked = computed(() => {
  if (props.d.level === 'critical' || (props.d.pending ?? 0) > 0)
    return '检测到存储风险，已暂停写入测速。请先备份重要文件。';
  const target = props.d.volumes.find((v) => v.letter === volume.value);
  if (!target) return '没有可用的本地卷';
  if (target.freeBytes < 2 ** 30) return '可用空间不足 1 GiB';
  return '';
});
const running = ref(false),
  stopping = ref(false),
  looking = ref(false),
  closeRequested = ref(false);
const live = ref<Progress>();
const progress = computed(() => (running.value ? (live.value?.percent ?? 0) : latest.value ? 100 : 0));
const message = ref(''),
  error = ref('');
const state = computed(() => {
  if (stopping.value) return '正在停止并清理…';
  if (running.value) return progress.value < 50 ? '正在写入…' : '正在读取…';
  if (latest.value) return '最近测速 · ' + latest.value.volume + ' · ' + dateTime(latest.value.at);
  return message.value || '准备就绪';
});
async function lookup() {
  error.value = '';
  looking.value = true;
  try {
    const result = await api.lookup(id);
    if (result.saved === false) unsaved.spec[id] = result;
    else {
      delete unsaved.spec[id];
      await refreshHistory(id);
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    looking.value = false;
  }
}
async function openSource() {
  try {
    await api.openSource(id);
  } catch (e) {
    error.value = errorText(e);
  }
}
let unsubscribe: (() => void) | undefined;
async function stop() {
  if (stopping.value || !running.value) return;
  stopping.value = true;
  try {
    await api.cancel(id);
  } catch (e) {
    error.value = errorText(e);
    stopping.value = false;
  }
}
function close() {
  if (!running.value) {
    emit('close');
    return;
  }
  closeRequested.value = true;
  stop();
}
onBeforeUnmount(() => {
  unsubscribe?.();
  if (running.value && !stopping.value) stop();
});
async function run() {
  if (blocked.value || running.value || looking.value) return;
  running.value = true;
  live.value = undefined;
  message.value = '';
  error.value = '';
  try {
    unsubscribe = await api.onProgress((event) => {
      if (event.id === id) live.value = event;
    });
    if (stopping.value) return;
    const result = await api.benchmark(id, volume.value);
    if (result.saved === false) unsaved.speed[id] = result;
    else {
      delete unsaved.speed[id];
      await refreshHistory(id);
    }
  } catch (e) {
    if (stopping.value) message.value = '已停止，未保存记录';
    else error.value = errorText(e);
  } finally {
    unsubscribe?.();
    unsubscribe = undefined;
    running.value = false;
    stopping.value = false;
    if (closeRequested.value) emit('close');
  }
}
</script>
<template>
  <Modal id="speed" :class="{ 'has-spec': !!spec }" title="硬盘测速" icon="meter" @close="close">
    <div class="speed-drive">
      <svg class="drive" viewBox="0 0 114 90" aria-hidden="true"><use :href="'#' + graphic(d)" /></svg>
      <div>
        <strong>{{ driveName(d) }} · {{ d.model }}</strong>
        <div id="speed-model">{{ d.kind }} · {{ d.size }}　/　1 GiB · 1 次</div>
      </div>
      <button id="lookup" :disabled="running || looking" @click="requestAI('lookup', lookup)">
        <Icon name="spark" /><span>{{ looking ? '查询中…' : spec ? 'AI 更新参数' : 'AI 查官方参数' }}</span>
      </button>
    </div>
    <div class="meters">
      <Meter
        v-for="field in ['read', 'write'] as const"
        :field="field"
        :key="field"
        :kind="d.kind"
        :running="running"
        :actual="running ? live?.[field] : latest?.[field]"
        :spec="spec?.spec"
      />
    </div>
    <div id="spec-info" v-if="spec">
      <div class="row">
        <span v-if="unsaved.spec[id]" :title="spec.spec.url">{{ spec.spec.source }}</span>
        <button v-else id="spec-link" :title="spec.spec.url" @click="openSource">
          {{ spec.spec.source }} ↗
        </button>
        <span id="spec-time" :class="{ 'warn-text': unsaved.spec[id] }"
          >{{ unsaved.spec[id] ? '未保存' : '已保存' }} · {{ dateTime(spec.at) }}</span
        >
        <button
          v-if="unsaved.spec[id]"
          class="delete"
          title="放弃未保存的参数"
          :disabled="looking || running"
          @click="delete unsaved.spec[id]"
        >
          <Icon name="close" />
        </button>
        <button
          v-else
          id="clear-spec"
          class="delete"
          title="清除官方参数"
          :disabled="looking || running"
          aria-label="清除官方参数"
          @click="
            removal = {
              id,
              kind: 'spec',
              recordId: '',
              description: d.model + ' · ' + d.size + '，保留全部测速记录。',
            }
          "
        >
          <Icon name="trash" />
        </button>
      </div>
      <div id="spec-note">
        <template v-if="spec.spec.transfer">传输速率 {{ speedText(spec.spec.transfer) }} · </template
        >{{ spec.spec.note || '标称为特定条件下的峰值，仅作性能参考。' }}
      </div>
    </div>
    <div class="row speed-info">
      <span id="speed-state" role="status">{{ state }}</span
      ><span id="percent">{{ fmt(progress, 0) }}%</span>
    </div>
    <div
      class="progress"
      role="progressbar"
      aria-label="测速进度"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="progress"
    >
      <div :style="{ transform: 'scaleX(' + progress / 100 + ')' }"></div>
    </div>
    <div class="error" v-if="error || historyError[id]" role="alert">{{ error || historyError[id] }}</div>
    <div class="error" v-if="!running && unsaved.speed[id]" role="alert">
      测速结果未保存，仅本次运行可见。
    </div>
    <div class="row speed-footer">
      <div id="speed-note">
        <label v-if="d.volumes.length"
          >目标卷
          <select v-model="volume" :disabled="running" aria-label="目标卷">
            <option v-for="v in d.volumes" :key="v.letter" :value="v.letter">
              {{ v.letter }} · 可用 {{ fmt(v.freeBytes / 2 ** 30) }} GiB
            </option>
          </select></label
        >
        <div :class="{ 'warn-text': blocked }">
          {{ blocked || '将写入 1 GiB 临时文件，结束后自动清理。' }}
        </div>
      </div>
      <button
        id="run-test"
        :class="{ stop: running }"
        :disabled="!!blocked || stopping || looking"
        @click="running ? stop() : run()"
      >
        {{ stopping ? '停止中…' : running ? '停止测速' : latest ? '重新测速' : '开始测速' }}
      </button>
    </div>
    <details id="speed-log" class="log">
      <summary>
        测速记录 <span>{{ speeds.length }}</span>
      </summary>
      <div v-if="!speeds.length" class="sub">该硬盘暂无记录</div>
      <div v-else>
        <div v-for="entry in speeds" :key="entry.id" class="record">
          <div>
            <strong>读取 {{ speedText(entry.read) }}　写入 {{ speedText(entry.write) }}</strong
            ><span class="when">{{ dateTime(entry.at) }} · {{ entry.volume }} · 1 GiB</span>
          </div>
          <button
            class="delete"
            title="删除记录"
            :aria-label="'删除 ' + dateTime(entry.at) + ' 的记录'"
            :disabled="running"
            @click="
              removal = {
                id,
                kind: 'speed',
                recordId: entry.id,
                description: d.model + ' · ' + dateTime(entry.at),
              }
            "
          >
            <Icon name="trash" />
          </button>
        </div>
      </div>
    </details>
  </Modal>
</template>
