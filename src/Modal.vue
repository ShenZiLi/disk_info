<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from 'vue';
import Icon from './Icon.vue';
const props = defineProps<{ title: string; icon?: string; locked?: boolean }>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
onMounted(() => dialog.value?.showModal());
onBeforeUnmount(() => dialog.value?.close());
function close() {
  if (!props.locked) emit('close');
}
function outside(e: MouseEvent) {
  const bounds = dialog.value?.getBoundingClientRect();
  if (!bounds || e.target !== dialog.value) return;
  if (
    e.clientX < bounds.left ||
    e.clientX > bounds.right ||
    e.clientY < bounds.top ||
    e.clientY > bounds.bottom
  )
    close();
}
</script>
<template>
  <dialog class="glass panel" ref="dialog" :aria-label="title" @cancel.prevent="close" @click="outside">
    <div class="row">
      <h2 class="icon-title"><Icon v-if="icon" :name="icon" />{{ title }}</h2>
      <button type="button" class="close" :disabled="locked" :aria-label="'关闭' + title" @click="close">
        <Icon name="close" />
      </button>
    </div>
    <slot />
  </dialog>
</template>
