<script setup lang="ts">
import { ref, reactive, computed, watch, onBeforeUnmount } from 'vue';
import { api, errorText, type Config } from './api';
import { config } from './store';
import Modal from './Modal.vue';
import Select from './Select.vue';

const emit = defineEmits<{ close: [] }>();
type Provider = { vendor: string; protocol: Config['protocol']; endpoint: string; models: string[] };
const providers: Provider[] = [
  {
    vendor: 'OpenAI',
    protocol: 'responses',
    endpoint: 'https://api.openai.com/v1',
    models: ['gpt-4.1-mini', 'gpt-4.1'],
  },
  {
    vendor: 'DeepSeek',
    protocol: 'chat',
    endpoint: 'https://api.deepseek.com/v1',
    models: ['deepseek-chat', 'deepseek-reasoner'],
  },
  {
    vendor: '通义千问',
    protocol: 'chat',
    endpoint: 'https://dashscope.aliyuncs.com/compatible-mode/v1',
    models: ['qwen-plus', 'qwen-max'],
  },
  {
    vendor: 'Anthropic',
    protocol: 'anthropic',
    endpoint: 'https://api.anthropic.com/v1',
    models: ['claude-sonnet-4-5', 'claude-haiku-4-5'],
  },
  {
    vendor: 'Google Gemini',
    protocol: 'gemini',
    endpoint: 'https://generativelanguage.googleapis.com/v1beta',
    models: ['gemini-2.5-flash', 'gemini-2.5-pro'],
  },
  { vendor: 'Ollama 本地', protocol: 'ollama', endpoint: 'http://localhost:11434/api', models: [] },
  { vendor: '自定义兼容接口', protocol: 'chat', endpoint: 'http://localhost:1234/v1', models: [] },
];
const protocols = {
  responses: 'OpenAI Responses',
  chat: 'OpenAI Chat Completions',
  anthropic: 'Anthropic Messages',
  gemini: 'Gemini GenerateContent',
  ollama: 'Ollama Chat',
};
const preset = (p: Provider): Config => ({
  vendor: p.vendor,
  protocol: p.protocol,
  endpoint: p.endpoint,
  model: p.models[0] ?? '',
  includeSpeed: true,
});
const draft = reactive<Config>({ ...(config.value ?? preset(providers[0])) });
const provider = computed(() => providers.find((p) => p.vendor === draft.vendor) ?? providers[6]);
const advanced = ref(provider.value === providers[6] || draft.endpoint !== provider.value.endpoint);
const secret = ref(''),
  stored = ref(false),
  clear = ref(false);
const options = ref<string[]>([]),
  manual = ref(false);
const saving = ref(false),
  looking = ref(false),
  error = ref(''),
  status = ref('');
const key = computed(() => (clear.value ? '' : secret.value.trim() || null));
const local = computed(() => /^http[s]?:\/\/(localhost|127\.0\.0\.1|\[::1\])([:/]|$)/i.test(draft.endpoint));
const choice = computed<string | number>({
  get: () => (manual.value ? '' : draft.model),
  set: (value) => {
    manual.value = !value;
    draft.model = String(value);
  },
});
let request = 0;
function selectProvider() {
  const saved = config.value?.vendor === draft.vendor ? config.value : null;
  Object.assign(draft, saved ?? { ...preset(provider.value), includeSpeed: draft.includeSpeed });
  advanced.value = provider.value === providers[6] || draft.endpoint !== provider.value.endpoint;
}
function resetOptions() {
  options.value = [...new Set([...provider.value.models, draft.model].filter(Boolean))];
  manual.value = !draft.model;
}
resetOptions();
watch(
  () => [draft.vendor, draft.protocol, draft.endpoint],
  async (_, previous) => {
    const revision = ++request;
    clear.value = false;
    secret.value = '';
    stored.value = false;
    error.value = '';
    status.value = '';
    looking.value = false;
    if (previous) resetOptions();
    try {
      const result = await api.hasKey({ ...draft });
      if (request === revision) stored.value = result;
    } catch (e) {
      if (revision === request) error.value = errorText(e);
    }
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  request++;
  secret.value = '';
});
async function discover() {
  const revision = ++request;
  looking.value = true;
  error.value = '';
  status.value = '';
  try {
    const models = await api.models({ ...draft }, key.value);
    if (revision !== request) return;
    if (!models.length) throw new Error('没有可用模型，请手动填写模型 ID。');
    options.value = [...new Set(models)];
    if (!models.includes(draft.model)) draft.model = models[0];
    manual.value = false;
    status.value = '已检测到 ' + options.value.length + ' 个模型';
  } catch (e) {
    if (revision === request) error.value = errorText(e);
  } finally {
    if (revision === request) looking.value = false;
  }
}
async function save() {
  if (looking.value || saving.value) return;
  saving.value = true;
  error.value = '';
  try {
    const data = { ...draft, model: draft.model.trim() };
    if (!data.model) throw new Error('请先检测模型或输入模型 ID。');
    await api.saveConfig(data, key.value);
    config.value = data;
    emit('close');
  } catch (e) {
    error.value = errorText(e);
  } finally {
    saving.value = false;
  }
}
</script>
<template>
  <Modal title="AI 设置" icon="config" id="settings" :locked="saving" @close="emit('close')">
    <form id="ai-form" autocomplete="off" @submit.prevent="save">
      <div class="field">
        服务商<Select
          id="provider"
          v-model="draft.vendor"
          label="服务商"
          :options="providers.map((p) => ({ value: p.vendor, label: p.vendor }))"
          :disabled="saving"
          @update:model-value="selectProvider"
        />
      </div>
      <label v-if="draft.protocol !== 'ollama' || !local" id="secret-field"
        >API Key<input
          type="password"
          id="secret"
          v-model="secret"
          :disabled="clear || saving || looking"
          autocomplete="new-password"
          :placeholder="stored ? '已保存，留空保持不变' : local ? '本地服务可留空' : '请输入 API Key'"
      /></label>
      <label v-if="stored" class="option"
        ><input type="checkbox" v-model="clear" :disabled="saving || looking" />保存时删除此接口的密钥</label
      >
      <div class="model-picker">
        <div class="field">
          模型<Select
            id="model-select"
            v-model="choice"
            label="模型"
            :options="
              [...options.map((id) => ({ value: id, label: id })), { value: '', label: '手动输入模型 ID' }]
            "
            :disabled="looking || saving"
          />
        </div>
        <button id="discover" type="button" :disabled="looking || saving" @click="discover">
          {{ looking ? '检测中…' : '检测模型' }}
        </button>
      </div>
      <input
        v-if="manual"
        v-model="draft.model"
        :disabled="looking || saving"
        id="model-id"
        type="text"
        required
        aria-label="自定义模型 ID"
        placeholder="填写模型 ID"
      />
      <details id="advanced" :open="advanced" @toggle="advanced = ($event.target as HTMLDetailsElement).open">
        <summary>高级设置</summary>
        <div class="field">
          接口协议<Select
            id="protocol"
            v-model="draft.protocol"
            label="接口协议"
            :options="Object.entries(protocols).map(([value, name]) => ({ value, label: name }))"
            :disabled="saving"
          />
        </div>
        <label
          >接口地址<input id="endpoint" type="url" required v-model.trim="draft.endpoint" :disabled="saving"
        /></label>
        <label class="option"
          ><input
            type="checkbox"
            id="attach-speed"
            v-model="draft.includeSpeed"
            :disabled="saving"
          />分析时附带最近一次测速结果</label
        >
      </details>
      <div role="status" id="config-status" :class="error ? 'error' : 'sub'">{{ error || status }}</div>
      <div class="row">
        <span class="sub">密钥保存在 Windows 凭据管理器</span
        ><button id="save-settings" :disabled="looking || saving" type="submit" class="primary">
          {{ saving ? '保存中…' : '保存设置' }}
        </button>
      </div>
    </form>
  </Modal>
</template>
