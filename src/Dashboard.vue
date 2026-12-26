<script setup lang="ts">
import { computed, ref, shallowRef, watch, onMounted, onBeforeUnmount, nextTick } from 'vue';
import { fmt, reducedMotion, hoursText, type Drive, type Metric, type Sample } from './api';
import { historyError, hoursUnit, toggleHours } from './store';
import Modal from './Modal.vue';
import Icon from './Icon.vue';
import Temperature from './Temperature.vue';
const props = defineProps<{ d: Drive; checked: number; samples: Sample[] }>();
defineEmits<{ elevate: [] }>();
const about = ref(false);
const open = ref(false);
const detail = ref<HTMLElement>();
const score = ref(0);
const dash = computed(() => Math.max(0, score.value - 2.65) + ' 100');
const alert = computed(() => props.d.level === 'warn' || props.d.level === 'critical');
const headline = computed(() => {
  const count = props.d.metrics.filter((m) => attention(m)).length;
  if (alert.value) return count ? count + ' 项需关注，建议先备份' : '建议先备份重要数据';
  if (props.d.level === 'unknown') return props.d.reason;
  return '上次检测　' + new Date(props.checked).toLocaleTimeString('zh-CN', { hour12: false });
});
const secondary = computed(() => {
  const d = props.d;
  if (d.kind === 'HDD' && d.pending !== null)
    return { name: '待处理扇区', value: d.pending, unit: '个', icon: 'info' };
  if (d.writtenTb !== null) return { name: '累计写入', value: d.writtenTb, unit: 'TB', icon: 'write' };
  return { name: '通电次数', value: d.cycles, unit: '次', icon: 'refresh' };
});
// Power-on time follows one app-wide switch; every hours figure toggles together.
const hours = computed(() => hoursText(props.d.hours, hoursUnit.value));
const rowHours = (row: Metric) => row.key === 'Power On Hours';
const metricValue = (row: Metric) => (rowHours(row) ? hours.value : row.value);
function attention(row: Metric) {
  return row.status === '需关注' || row.status === '危险';
}
const ordered = computed(() =>
  [...props.d.metrics].sort((a, b) => Number(attention(b)) - Number(attention(a))),
);
const active = shallowRef<Metric | null>(null);
const anchor = ref<HTMLElement>();
const hint = ref<HTMLElement>();
function hide() {
  active.value = null;
  anchor.value = undefined;
}
function place() {
  const tip = hint.value;
  if (!tip || !anchor.value) return;
  const box = anchor.value.getBoundingClientRect();
  if (box.bottom < 0 || box.top > innerHeight) {
    hide();
    return;
  }
  const x = box.left + box.width / 2,
    y = box.top + box.height / 2;
  const w = tip.offsetWidth,
    h = tip.offsetHeight;
  const right = box.right + w + 28 <= innerWidth;
  const below = box.bottom + h + 24 <= innerHeight;
  const left = right ? box.right + 12 : Math.max(14, Math.min(innerWidth - w - 14, x - w / 2));
  const top = right
    ? Math.max(12, Math.min(innerHeight - h - 12, y - h / 2))
    : below
      ? box.bottom + 12
      : box.top - h - 12;
  tip.style.left = left + 'px';
  tip.style.top = Math.max(8, top) + 'px';
  tip.style.setProperty('--arrow', (right ? -6 : Math.max(14, Math.min(w - 26, x - left - 6))) + 'px');
  tip.style.setProperty(
    '--top',
    (right ? Math.max(14, Math.min(h - 26, y - top - 6)) : below ? -6 : h - 6) + 'px',
  );
}
function explain(row: Metric, e: MouseEvent) {
  if (active.value === row) {
    hide();
    return;
  }
  anchor.value = e.currentTarget as HTMLElement;
  active.value = row;
  nextTick(place);
}
function outside(e: MouseEvent) {
  if (e.target instanceof Element && !e.target.closest('.question,#hint')) hide();
}
function keypress(e: KeyboardEvent) {
  if (e.key === 'Escape' || e.key === 'Tab') hide();
}
let timer: number;
function toggle() {
  open.value = !open.value;
  clearTimeout(timer);
  if (open.value)
    timer = window.setTimeout(
      () => {
        detail.value?.scrollIntoView({ block: 'nearest', behavior: reducedMotion() ? 'instant' : 'smooth' });
      },
      reducedMotion() ? 0 : 470,
    );
}
let frame: number;
watch(
  () => [props.d.id, props.d.score],
  () => {
    cancelAnimationFrame(frame);
    const target = props.d.score ?? 0,
      start = performance.now();
    function step(now: number) {
      const t = reducedMotion() ? 1 : Math.min(1, Math.max(0, now - start) / 900);
      score.value = target * (1 - (1 - t) ** 3.5);
      if (t < 1) frame = requestAnimationFrame(step);
    }
    step(start);
  },
  { immediate: true },
);
watch(() => props.d, hide);
onMounted(() => {
  document.addEventListener('click', outside);
  document.addEventListener('keydown', keypress);
  window.addEventListener('scroll', place);
  window.addEventListener('resize', place);
});
onBeforeUnmount(() => {
  cancelAnimationFrame(frame);
  clearTimeout(timer);
  document.removeEventListener('click', outside);
  document.removeEventListener('keydown', keypress);
  window.removeEventListener('scroll', place);
  window.removeEventListener('resize', place);
});
</script>
<template>
  <div class="board" :key="d.id">
    <section class="score glass" :class="[d.level, { caution: alert }]">
      <div class="row">
        <h2 class="icon-title"><Icon name="shield" />健康评分</h2>
        <button class="help" aria-label="评分依据" title="评分依据" @click="about = true">
          <Icon name="info" />
        </button>
      </div>
      <div class="gauge">
        <svg class="dial" viewBox="0 0 300 300" aria-hidden="true">
          <defs>
            <linearGradient id="rim" x1=".05" y1=".95" x2=".98" y2=".2">
              <stop stop-color="var(--a)" />
              <stop offset=".49" stop-color="var(--b)" />
              <stop offset="1" stop-color="var(--c)" />
            </linearGradient>
            <radialGradient id="polish">
              <stop offset=".825" stop-color="#002448" stop-opacity=".16" />
              <stop offset=".86" stop-color="#fff" stop-opacity=".03" />
              <stop offset=".92" stop-color="#fff" stop-opacity=".09" />
              <stop offset=".965" stop-color="#fff" stop-opacity=".4" />
              <stop offset=".98" stop-color="#fff" stop-opacity=".07" />
              <stop offset="1" stop-color="#053140" stop-opacity=".09" />
            </radialGradient>
            <mask id="shine">
              <circle
                class="arc"
                :stroke-dasharray="dash"
                cx="150"
                cy="150"
                r="118"
                fill="none"
                stroke="white"
                stroke-width="21"
                pathLength="100"
                stroke-linecap="round"
                transform="rotate(-90 150 150)"
              />
            </mask>
          </defs>
          <g id="ticks">
            <path
              v-for="n in 100"
              :key="n"
              :d="n % 5 ? 'M150 3v5' : 'M150 3v10'"
              :stroke-width="n % 5 ? 1 : 1.65"
              :transform="'rotate(' + n * 3.6 + ' 150 150)'"
            />
          </g>
          <circle cx="150" cy="150" r="118" stroke="var(--track)" stroke-width="20" fill="none" />
          <g v-if="d.score !== null" class="ring">
            <circle
              class="arc"
              :stroke-dasharray="dash"
              cx="150"
              cy="150"
              r="118"
              fill="none"
              stroke="url(#rim)"
              stroke-width="20"
              stroke-linecap="round"
              pathLength="100"
              transform="rotate(-90 150 150)"
            />
            <circle cx="150" cy="150" r="128" fill="url(#polish)" mask="url(#shine)" />
          </g>
        </svg>

        <div class="reading">
          <div class="value" :class="{ hundred: d.score === 100 }">
            <span id="points">{{ d.score === null ? '—' : Math.round(score) }}</span
            ><small v-if="d.score !== null">分</small>
          </div>
          <div class="state"><Icon :name="d.level === 'good' ? 'shield' : 'info'" />{{ d.state }}</div>
        </div>
      </div>
      <div class="model" :title="d.model + ' · ' + d.reason">
        <strong id="model">{{ d.model }}</strong>
        <div id="time" role="status">{{ headline }}</div>
        <button class="link" v-if="/权限|管理员/.test(d.reason)" @click="$emit('elevate')">
          以管理员身份重启
        </button>
      </div>
    </section>
    <div class="stats">
      <Temperature :d="d" :samples="samples" :checked="checked" :error="historyError[d.id]" />
      <section class="fact glass">
        <h2 class="metric-label"><Icon name="clock" />通电时间</h2>
        <button
          class="fact-val toggle"
          id="hours"
          :disabled="d.hours === null"
          :title="hoursUnit === 'hours' ? '点击换算为天' : '点击换算回小时'"
          :aria-pressed="hoursUnit === 'days'"
          @click="toggleHours"
        >
          {{ hours }}
        </button>
      </section>
      <section class="fact glass">
        <h2 class="metric-label"><Icon :name="secondary.icon" />{{ secondary.name }}</h2>
        <div class="fact-val" id="total" :class="{ 'warn-text': (d.pending ?? 0) > 0 }">
          {{ fmt(secondary.value, secondary.unit === 'TB' ? 1 : 2)
          }}<small v-if="secondary.value !== null">{{ secondary.unit }}</small>
        </div>
      </section>
    </div>
  </div>
  <section class="detail glass" ref="detail">
    <button class="detail-button" :aria-expanded="open" @click="toggle" aria-controls="params">
      <span class="icon-title"><Icon name="terminal" />专业参数<small>S.M.A.R.T.</small></span
      ><Icon name="down" />
    </button>
    <div id="params" class="expand" :class="{ open }" :inert="!open">
      <div class="table-wrap">
        <table v-if="ordered.length" aria-label="硬盘专业参数">
          <thead>
            <tr>
              <th>检测项</th>
              <th>字段</th>
              <th>读数</th>
              <th>状态</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="m in ordered" :key="m.key + m.name" :class="{ attention: attention(m) }">
              <td>
                {{ m.name
                }}<button
                  class="question"
                  :aria-label="'解释' + m.name"
                  :aria-expanded="active === m"
                  :aria-describedby="active === m ? 'hint' : undefined"
                  @click="explain(m, $event)"
                ></button>
              </td>
              <td>{{ m.key }}</td>
              <td>
                <button
                  v-if="rowHours(m)"
                  class="link toggle"
                  :disabled="d.hours === null"
                  :title="hoursUnit === 'hours' ? '点击换算为天' : '点击换算回小时'"
                  :aria-pressed="hoursUnit === 'days'"
                  @click="toggleHours"
                >
                  {{ metricValue(m) }}
                </button>
                <template v-else>{{ metricValue(m) }}</template>
              </td>
              <td :class="{ muted: m.status === '—' }">{{ m.status }}</td>
            </tr>
          </tbody>
        </table>
        <p v-else class="sub">{{ d.reason || '无法读取专业参数' }}</p>
      </div>
    </div>
  </section>
  <Teleport to="body"
    ><div id="hint" ref="hint" role="tooltip" v-if="active">
      <strong>{{ active.name }}</strong
      >{{ active.help || active.key }}
      <div class="sub">当前读数　{{ metricValue(active) }}</div>
    </div></Teleport
  >
  <Modal v-if="about" title="评分依据" icon="shield" @close="about = false"
    ><p>{{ d.reason }}</p>
    <p>评分反映当前可读指标，无法预测硬盘还能用多久。</p></Modal
  >
</template>
