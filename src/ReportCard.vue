<script setup lang="ts">
import { type Analysis, dateTime } from './api';
defineProps<{ item: Analysis }>();
</script>
<template>
  <div class="advice">
    <h3>健康分析</h3>
    <div>{{ item.report.finding }}</div>
    <h3>优化建议</h3>
    <div>{{ item.report.advice }}</div>
    <span class="when">{{ item.snapshot }}</span>
    <span class="when">{{ item.service }} · {{ dateTime(item.at) }}</span>
  </div>
</template>
