<script setup lang="ts">
import { computed, ref } from 'vue';
import { type Drive, api, errorText, driveName, graphic, dateTime } from './api';
import {
  config,
  showSettings,
  history,
  historyError,
  removal,
  refreshHistory,
  requestAI,
  unsaved,
} from './store';
import Modal from './Modal.vue';
import Icon from './Icon.vue';
import ReportCard from './ReportCard.vue';
const props = defineProps<{ d: Drive }>();
defineEmits<{ close: [] }>();
const list = computed(() => history[props.d.id]?.analyses ?? []);
const current = computed(() => unsaved.ai[props.d.id] ?? list.value[0]);
const busy = ref(false),
  error = ref('');
async function analyze() {
  const id = props.d.id;
  busy.value = true;
  error.value = '';
  try {
    const result = await api.analyze(id);
    if (result.saved === false) unsaved.ai[id] = result;
    else {
      delete unsaved.ai[id];
      await refreshHistory(id);
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <Modal title="AI 分析" id="ai" icon="spark" @close="$emit('close')">
    <div class="speed-drive">
      <svg class="drive" viewBox="0 0 114 90" aria-hidden="true"><use :href="'#' + graphic(d)" /></svg>
      <div>
        <strong>{{ driveName(d) }} · {{ d.model }}</strong>
        <div class="sub">
          {{ d.score === null ? '' : d.score + ' 分 · ' }}{{ d.state
          }}<template v-if="d.temp !== null"> · {{ d.temp }} °C</template>
        </div>
      </div>
    </div>
    <div class="row ai-toolbar">
      <button id="choose-model" :disabled="busy" title="AI 设置" @click="showSettings = true">
        <span>{{ config ? config.vendor + ' · ' + config.model : '配置 AI 服务' }}</span
        ><Icon name="config" />
      </button>
      <button class="primary" id="analyze" :disabled="busy" @click="requestAI('analyze', analyze)">
        {{ busy ? '分析中…' : current ? '重新分析' : '开始分析' }}
      </button>
    </div>
    <p role="status" v-if="busy" class="sub">正在生成报告，关闭后可在分析记录中查看结果。</p>
    <div class="error" role="alert" v-if="error || historyError[d.id]">{{ error || historyError[d.id] }}</div>
    <div class="error" role="alert" v-if="unsaved.ai[d.id]">报告未保存，仅本次运行可见。</div>
    <ReportCard id="report" v-if="current" :key="current.id" :item="current" />
    <details class="log" id="ai-log">
      <summary>
        分析记录 <span>{{ list.length }}</span>
      </summary>
      <div v-if="!list.length" class="sub">该硬盘暂无记录</div>
      <div v-else>
        <div class="record" v-for="entry in list" :key="entry.id">
          <details>
            <summary>{{ entry.service }} · {{ dateTime(entry.at) }}</summary>
            <ReportCard :item="entry" />
          </details>
          <button
            class="delete"
            title="删除记录"
            :aria-label="'删除 ' + dateTime(entry.at) + ' 的记录'"
            @click="
              removal = {
                id: d.id,
                kind: 'ai',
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
