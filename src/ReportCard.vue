<script setup lang="ts">
import { type Analysis, dateTime } from './api';
defineProps<{ item: Analysis }>();
// New reports are numbered points. Plain text from earlier versions is shown unchanged.
const sections = (item: Analysis) =>
  (
    [
      ['健康分析', item.report.finding],
      ['优化建议', item.report.advice],
    ] as const
  ).map(([title, section]) => ({ title, section }));
</script>
<template>
  <div class="advice">
    <section v-for="part in sections(item)" :key="part.title">
      <h3>{{ part.title }}</h3>
      <ol v-if="Array.isArray(part.section)" class="points">
        <li v-for="(point, n) in part.section" :key="n">
          <strong>{{ point.title }}</strong>
          <span>{{ point.detail }}</span>
        </li>
      </ol>
      <div v-else>{{ part.section }}</div>
    </section>
    <span class="when">{{ item.snapshot }}</span>
    <span class="when">{{ item.service }} · {{ dateTime(item.at) }}</span>
  </div>
</template>
