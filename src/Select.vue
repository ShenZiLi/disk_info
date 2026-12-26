<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue';
import Icon from './Icon.vue';

export interface Option {
  value: string | number;
  label: string;
  disabled?: boolean;
}
const props = defineProps<{
  modelValue: string | number;
  options: Option[];
  label: string;
  id?: string;
  disabled?: boolean;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: string | number] }>();
// A styled listbox instead of the native popup. Focus stays on the trigger.
const open = ref(false),
  up = ref(false),
  active = ref(0);
const root = ref<HTMLElement>(),
  trigger = ref<HTMLButtonElement>(),
  menu = ref<HTMLElement>();
const uid = useId();
const current = computed(() => props.options.find((o) => o.value === props.modelValue));
function reveal() {
  menu.value
    ?.querySelector('[data-active="true"]')
    ?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
}
function show() {
  open.value = true;
  const index = props.options.findIndex((o) => o.value === props.modelValue);
  active.value = index < 0 ? Math.max(0, props.options.findIndex((o) => !o.disabled)) : index;
  nextTick(() => {
    const box = trigger.value?.getBoundingClientRect(),
      list = menu.value;
    if (!box || !list) return;
    // Open upwards when the dialog or window ends right below the trigger.
    const bound = root.value?.closest('dialog')?.getBoundingClientRect().bottom ?? innerHeight;
    up.value = box.bottom + list.offsetHeight > bound - 8 && box.top - list.offsetHeight > 8;
    reveal();
  });
}
function close(focus = true) {
  open.value = false;
  if (focus) trigger.value?.focus();
}
function choose(option: Option | undefined) {
  if (!option || option.disabled) return;
  emit('update:modelValue', option.value);
  close();
}
function move(delta: number) {
  const count = props.options.length;
  for (let step = 1; step <= count; step++) {
    const n = (active.value + delta * step + count * step) % count;
    if (!props.options[n].disabled) {
      active.value = n;
      reveal();
      return;
    }
  }
}
function key(e: KeyboardEvent) {
  if (!open.value) {
    if (['Enter', ' ', 'ArrowDown', 'ArrowUp'].includes(e.key)) {
      e.preventDefault();
      show();
    }
  } else if (['ArrowDown', 'ArrowRight'].includes(e.key)) move(1);
  else if (['ArrowUp', 'ArrowLeft'].includes(e.key)) move(-1);
  else if (e.key === 'Home') active.value = 0;
  else if (e.key === 'End') active.value = props.options.length - 1;
  else if (e.key === 'Enter' || e.key === ' ') choose(props.options[active.value]);
  else if (e.key === 'Escape') close();
  else if (e.key === 'Tab') close(false);
  else return;
  e.preventDefault();
}
function outside(e: PointerEvent) {
  if (e.target instanceof Node && !root.value?.contains(e.target)) close(false);
}
watch(open, (value) =>
  value
    ? document.addEventListener('pointerdown', outside, true)
    : document.removeEventListener('pointerdown', outside, true),
);
watch(
  () => props.disabled,
  (value) => value && close(false),
);
onBeforeUnmount(() => document.removeEventListener('pointerdown', outside, true));
</script>
<template>
  <div class="select" ref="root" :class="{ open, up }" @keydown="key">
    <button
      ref="trigger"
      type="button"
      class="select-trigger"
      :id="id"
      role="combobox"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-controls="uid + '-list'"
      :aria-label="label"
      :aria-activedescendant="open ? uid + '-' + active : undefined"
      :disabled="disabled"
      @click="open ? close() : show()"
    >
      <span :class="{ placeholder: !current }">{{ current?.label ?? '' }}</span>
    </button>
    <Icon name="down" class="select-arrow" />
    <ul
      ref="menu"
      v-if="open"
      class="select-menu"
      :id="uid + '-list'"
      role="listbox"
      :aria-label="label"
    >
      <li
        v-for="(o, n) in options"
        :key="o.value"
        role="option"
        :aria-selected="o.value === modelValue"
        :aria-disabled="o.disabled || undefined"
        :data-active="n === active"
        :class="{ chosen: o.value === modelValue }"
        @pointermove="active = n"
        @click="choose(o)"
      >
        <span>{{ o.label }}</span>
        <Icon v-if="o.value === modelValue" name="check" />
      </li>
    </ul>
  </div>
</template>
