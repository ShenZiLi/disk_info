<script setup lang="ts">
import { ref, shallowRef, computed, nextTick, onMounted, onBeforeUnmount } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { api, errorText, graphic, driveName, reducedMotion, type Drive } from './api';
import { history, config, consent, removal, refreshHistory, showSettings } from './store';
import Icon from './Icon.vue';
import Modal from './Modal.vue';
import Dashboard from './Dashboard.vue';
import SpeedPanel from './SpeedPanel.vue';
import ComparePanel from './ComparePanel.vue';
import AnalysisPanel from './AnalysisPanel.vue';
import SettingsPanel from './SettingsPanel.vue';

const drives = shallowRef<Drive[]>([]);
const selected = ref('');
const current = computed(() => drives.value.find((d) => d.id === selected.value));
const uac = ref(false);
async function restart() {
  uac.value = false;
  try {
    await api.elevate();
  } catch (e) {
    notify(errorText(e));
  }
}
const scanBusy = ref(false),
  checked = ref(0),
  scanError = ref('');
const manual = ref(''),
  toast = ref(''),
  busyRemove = ref(false),
  removeError = ref('');
const compare = ref(false),
  ai = ref(false),
  speed = shallowRef<Drive | null>(null);
const consentInfo = computed(() =>
  consent.value?.task === 'analyze'
    ? '发送型号、容量、健康指标' +
      (config.value?.includeSpeed ? '及最近测速结果' : '') +
      '，生成诊断和优化建议。'
    : '仅发送型号、容量和接口，用于查找厂商顺序读写规格。',
);
const dark = ref(false);
try {
  dark.value = localStorage.getItem('theme') === 'dark';
} catch {
  /* Theme remains session-only. */
}
function applyTheme() {
  document.documentElement.dataset.theme = dark.value ? 'dark' : 'light';
}
applyTheme();
function changeTheme(value: boolean) {
  if (value === dark.value) return;
  const switchTheme = () => {
    dark.value = value;
    applyTheme();
    try {
      localStorage.setItem('theme', value ? 'dark' : 'light');
    } catch {
      /* Session-only. */
    }
  };
  if (!reducedMotion() && document.startViewTransition) document.startViewTransition(switchTheme);
  else switchTheme();
}
let toastTimer: number, scanTimer: number;
function notify(text: string) {
  toast.value = text;
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => (toast.value = ''), 3000);
}
function glow(e: PointerEvent) {
  if (reducedMotion() || e.pointerType === 'touch' || !(e.target instanceof Element)) return;
  const card = e.target.closest<HTMLElement>('.glass:not(dialog)');
  if (!card) return;
  const box = card.getBoundingClientRect();
  card.style.setProperty('--x', e.clientX - box.left + 'px');
  card.style.setProperty('--y', e.clientY - box.top + 'px');
}
const strip = ref<HTMLElement>();
const canBack = ref(false),
  canForward = ref(false);
function updateNav() {
  const s = strip.value;
  canBack.value = !!s && s.scrollLeft > 2;
  canForward.value = !!s && s.scrollLeft + s.clientWidth < s.scrollWidth - 2;
}
function page(direction: number) {
  const s = strip.value;
  if (!s) return;
  const cards = s.querySelectorAll('button');
  if (cards.length < 2) return;
  const stride = cards[1].offsetLeft - cards[0].offsetLeft;
  const visible = Math.max(1, Math.round(s.clientWidth / stride));
  s.scrollBy({ left: stride * visible * direction, behavior: reducedMotion() ? 'instant' : 'smooth' });
}
function pick(drive: Drive) {
  selected.value = drive.id;
  nextTick(() =>
    strip.value
      ?.querySelector('[aria-pressed=true]')
      ?.scrollIntoView({
        block: 'nearest',
        inline: 'nearest',
        behavior: reducedMotion() ? 'instant' : 'smooth',
      }),
  );
}
async function scan() {
  if (scanBusy.value || document.querySelector('dialog[open]')) return;
  scanBusy.value = true;
  scanError.value = '';
  try {
    if (!isTauri()) throw new Error('请使用 DiskLens 桌面应用读取本机硬盘。');
    const result = await api.scan();
    drives.value = result;
    checked.value = Date.now();
    if (!current.value)
      selected.value =
        result.find((d) => d.volumes.some((v) => v.letter === 'C:'))?.id ?? result[0]?.id ?? '';
    await nextTick();
    if (current.value) pick(current.value);
    updateNav();
    await Promise.all(result.map((d) => refreshHistory(d.id)));
  } catch (e) {
    scanError.value = errorText(e);
  } finally {
    scanBusy.value = false;
  }
}
onMounted(() => {
  if (isTauri())
    api
      .config()
      .then((value) => (config.value = value))
      .catch((e) => notify(errorText(e)));
  scan();
  scanTimer = window.setInterval(scan, 300000);
  window.addEventListener('resize', updateNav);
});
onBeforeUnmount(() => {
  clearTimeout(toastTimer);
  clearInterval(scanTimer);
  window.removeEventListener('resize', updateNav);
});
async function copy() {
  const d = current.value;
  if (!d) return;
  try {
    await api.copy(d.id);
    notify('已复制健康信息，可粘贴至网页版 AI');
  } catch {
    try {
      manual.value = await api.diagnostic(d.id);
      await nextTick();
      document.querySelector('textarea')?.select();
    } catch (e) {
      notify(errorText(e));
    }
  }
}
async function confirmRemove() {
  const request = removal.value;
  if (!request) return;
  busyRemove.value = true;
  removeError.value = '';
  try {
    await api.deleteRecord(request.id, request.kind, request.recordId);
    await refreshHistory(request.id);
    removal.value = null;
  } catch (e) {
    removeError.value = errorText(e);
  } finally {
    busyRemove.value = false;
  }
}
function confirmSend() {
  const action = consent.value?.run;
  consent.value = null;
  action?.();
}
</script>
<template>
  <main :class="{ busy: scanBusy }" @pointermove="glow">
    <header>
      <div class="brand">
        <svg class="logo" viewBox="0 0 44 44" aria-hidden="true">
          <rect width="44" height="44" rx="13" fill="url(#blue)" />
          <rect x="1" y="1" width="42" height="42" rx="12" fill="none" stroke="#ffffff5e" />
          <g fill="none" stroke="white" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 19a13.4 13.4 0 0 1 26-1M10 27a13.2 13.2 0 0 0 25-1" />
            <path d="M6 23h9l4-7.5 5.5 13 3.5-7H38" />
          </g></svg
        >DiskLens<span class="tag" v-if="drives.length">{{ drives.length }} 块硬盘</span>
      </div>
      <div class="action">
        <div class="themes" role="group" aria-label="外观">
          <button
            title="浅色模式"
            aria-label="浅色模式"
            :aria-pressed="!dark"
            data-mode="light"
            @click="changeTheme(false)"
          >
            <Icon name="sun" />
          </button>
          <button
            title="深色模式"
            aria-label="深色模式"
            :aria-pressed="dark"
            data-mode="dark"
            @click="changeTheme(true)"
          >
            <Icon name="moon" />
          </button>
        </div>
        <button
          class="icon-btn glass"
          id="settings-launch"
          title="AI 设置"
          aria-label="AI 设置"
          @click="showSettings = true"
        >
          <Icon name="config" />
        </button>
        <button
          class="icon-btn glass"
          id="copy-health"
          title="复制健康信息"
          aria-label="复制健康信息"
          :disabled="!current || scanBusy"
          @click="copy"
        >
          <Icon name="copy" />
        </button>
        <button
          class="speed-launch glass"
          id="compare-launch"
          title="双盘对比"
          aria-label="双盘对比"
          :disabled="drives.length < 2 || scanBusy"
          @click="compare = true"
        >
          <Icon name="pair-icon" /><span>双盘对比</span>
        </button>
        <button
          class="speed-launch glass"
          id="ai-launch"
          title="AI 分析"
          aria-label="AI 分析"
          :disabled="!current || scanBusy"
          @click="ai = true"
        >
          <Icon name="spark" /><span>AI 分析</span>
        </button>
        <button
          class="speed-launch glass"
          title="硬盘测速"
          aria-label="硬盘测速"
          aria-controls="speed"
          :disabled="!current || scanBusy"
          @click="speed = current ?? null"
        >
          <Icon name="meter" /><span>硬盘测速</span>
        </button>
        <button
          class="scan"
          title="重新检测所有硬盘"
          aria-label="重新检测"
          :disabled="scanBusy"
          @click="scan"
        >
          <Icon name="refresh" /><span>{{ scanBusy ? '检测中' : '重新检测' }}</span>
        </button>
      </div>
    </header>
    <div v-if="!current" class="empty glass" role="status">
      <Icon :name="scanBusy ? 'refresh' : 'info'" />
      <h2>{{ scanBusy ? '正在读取硬盘信息' : scanError ? '检测未完成' : '未发现硬盘' }}</h2>
      <div v-if="scanError">{{ scanError }}</div>
      <button class="primary" v-if="!scanBusy" @click="scan">重新检测</button>
      <button v-if="/权限|管理员/.test(scanError)" class="link" @click="uac = true">以管理员身份重启</button>
    </div>
    <template v-else>
      <div class="error" v-if="scanError">保留上次检测结果 · {{ scanError }}</div>
      <div class="device-nav">
        <button
          v-if="drives.length > 3"
          class="page-control glass"
          :disabled="!canBack"
          @click="page(-1)"
          aria-label="上一组硬盘"
        >
          <Icon name="down" />
        </button>
        <nav
          class="devices"
          ref="strip"
          :style="{ '--count': Math.min(3, drives.length) }"
          aria-label="选择硬盘"
          @scroll="updateNav"
        >
          <button
            v-for="d in drives"
            :key="d.id"
            class="device glass"
            :class="d.level"
            :title="d.model + ' · ' + d.state"
            :aria-pressed="selected === d.id"
            @click="pick(d)"
          >
            <svg class="drive" viewBox="0 0 114 90" aria-hidden="true"><use :href="'#' + graphic(d)" /></svg>
            <span class="device-name"
              ><strong>{{ d.volumes.length ? driveName(d) : d.model }}</strong
              ><small>{{ d.kind }} · {{ d.size }}</small></span
            >
            <span class="status" :class="d.level" :aria-label="d.state" :title="d.state"
              ><Icon :name="d.level === 'good' ? 'check' : d.level === 'unknown' ? 'info' : 'warning'"
            /></span>
          </button>
        </nav>
        <button
          v-if="drives.length > 3"
          class="page-control forward glass"
          :disabled="!canForward"
          @click="page(1)"
          aria-label="下一组硬盘"
        >
          <Icon name="down" />
        </button>
      </div>
      <Dashboard
        :d="current"
        :checked="checked"
        :samples="history[current.id]?.temps || []"
        @elevate="uac = true"
      />
    </template>
  </main>
  <div v-if="toast" id="toast" role="status">{{ toast }}</div>
  <Modal v-if="uac" title="以管理员身份重启" icon="shield" @close="uac = false">
    <p>Windows 将弹出用户账户控制（UAC）授权提示。授权后应用会重新启动，再次尝试读取健康信息。</p>
    <div class="buttons">
      <button @click="uac = false">取消</button
      ><button class="primary" @click="restart">重启并请求权限</button>
    </div>
  </Modal>
  <Modal v-if="manual" title="请手动复制健康信息" @close="manual = ''">
    <textarea rows="14" readonly :value="manual"></textarea>
  </Modal>
  <ComparePanel
    v-if="compare && current"
    :drives="drives"
    :selected="current"
    @speed="speed = $event"
    @close="compare = false"
  />
  <SpeedPanel v-if="speed" :d="speed" @close="speed = null" />
  <AnalysisPanel v-if="ai && current" :d="current" @close="ai = false" />
  <SettingsPanel v-if="showSettings" @close="showSettings = false" />
  <Modal v-if="consent && config" title="确认发送至 AI 服务" icon="spark" @close="consent = null">
    <p>
      {{ config.vendor }} · {{ config.model }}<br /><small>{{ config.endpoint }}</small>
    </p>
    <p>{{ consentInfo }}服务商可能按用量计费。</p>
    <div class="buttons">
      <button @click="consent = null">取消</button
      ><button id="send" class="primary" @click="confirmSend">确认发送</button>
    </div>
  </Modal>
  <Modal
    v-if="removal"
    id="remove"
    :locked="busyRemove"
    :title="removal.kind === 'spec' ? '清除官方参数？' : '删除这条记录？'"
    @close="
      removal = null;
      removeError = '';
    "
  >
    <p>{{ removal.description }}</p>
    <p v-if="removeError" class="error">{{ removeError }}</p>
    <div class="buttons">
      <button
        :disabled="busyRemove"
        @click="
          removal = null;
          removeError = '';
        "
      >
        取消</button
      ><button :disabled="busyRemove" id="confirm-remove" class="primary" @click="confirmRemove">
        确认删除
      </button>
    </div>
  </Modal>
</template>
