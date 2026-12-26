import { reactive, ref } from 'vue';
import {
  api,
  errorText,
  type Config,
  type History,
  type RecordKind,
  type Analysis,
  type Speed,
  type SavedSpec,
} from './api';

export const history = reactive<Record<string, History>>({});
// A failed write must not hide the current reading or put an unsaved item in the history list.
export const unsaved = {
  speed: reactive<Record<string, Speed>>({}),
  ai: reactive<Record<string, Analysis>>({}),
  spec: reactive<Record<string, SavedSpec>>({}),
};
export const config = ref<Config | null>(null);
export const historyError = reactive<Record<string, string>>({});
const revisions = new Map<string, number>();
export async function refreshHistory(id: string) {
  const revision = (revisions.get(id) ?? 0) + 1;
  revisions.set(id, revision);
  try {
    const next = await api.history(id);
    if (revisions.get(id) !== revision) return;
    history[id] = next;
    historyError[id] = '';
  } catch (e) {
    if (revisions.get(id) === revision) historyError[id] = errorText(e);
  }
}

export interface RemoveRequest {
  id: string;
  kind: RecordKind;
  recordId: string;
  description: string;
}
export const removal = ref<RemoveRequest | null>(null);
export const consent = ref<{ task: 'analyze' | 'lookup'; run: () => void } | null>(null);
export const showSettings = ref(false);
// One switch for every power-on time in the app; remembered across restarts.
export const hoursUnit = ref<'hours' | 'days'>(readPref('hoursUnit', 'days') ? 'days' : 'hours');
export function toggleHours() {
  hoursUnit.value = hoursUnit.value === 'hours' ? 'days' : 'hours';
  try {
    localStorage.setItem('hoursUnit', hoursUnit.value);
  } catch {
    /* Session-only. */
  }
}
function readPref(name: string, value: string): boolean {
  try {
    return localStorage.getItem(name) === value;
  } catch {
    return false;
  }
}
export function requestAI(task: 'analyze' | 'lookup', run: () => void) {
  if (!config.value) {
    showSettings.value = true;
    return;
  }
  consent.value = { task, run };
}
