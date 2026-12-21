<script setup lang="ts">
// One stacked bar per reading year (D5). The totals are in the table below; the split is in the label and the hover text.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

export interface Bar { name: string, text: string, title: string, parts: { key: 'normal' | 'ht' | 'nt' | 'base', value: number }[] }

const props = defineProps<{ bars: Bar[], label: string }>()
const { t } = useI18n()
const sum = (b: Bar) => b.parts.reduce((n, p) => n + p.value, 0)
const max = computed(() => Math.max(1, ...props.bars.map(sum)))
const shown = computed(() => (['ht', 'nt', 'normal', 'base'] as const).filter(k => props.bars.some(b => b.parts.some(p => p.key === k && p.value > 0))))
</script>

<template>
  <figure class="bars" role="img" :aria-label="`${label}. ${bars.map(b => `${b.name}: ${b.text}, ${b.title}`).join('; ')}`">
    <div class="chart">
      <div v-for="b in bars" :key="b.name" class="col" :title="`${b.name}: ${b.text}, ${b.title}`">
        <span class="text-caption text-muted">{{ b.text }}</span>
        <div class="plot">
          <i v-for="p in b.parts" :key="p.key" :class="p.key" :style="{ height: `${(p.value / max) * 100}%` }" />
        </div>
        <span class="text-caption">{{ b.name }}</span>
      </div>
    </div>
    <figcaption class="legend text-caption text-muted">
      <span v-for="k in shown" :key="k"><i :class="k" />{{ t(`tariff.${k}`) }}</span>
    </figcaption>
  </figure>
</template>

<style scoped>
.bars { margin: var(--space-12) 0 0; }
.chart { display: flex; align-items: flex-end; gap: var(--space-10); height: 220px; }
.col { flex: 1; max-width: 120px; height: 100%; display: flex; flex-direction: column; align-items: center; gap: var(--space-8); }
.plot { flex: 1; width: 60%; display: flex; flex-direction: column-reverse; }
.plot i { display: block; }
.ht { background: var(--primary); }
.normal { background: color-mix(in srgb, var(--primary) 70%, transparent); }
.nt { background: color-mix(in srgb, var(--primary) 40%, transparent); }
.base { background: color-mix(in srgb, currentColor 30%, transparent); }
.legend { display: flex; flex-wrap: wrap; gap: var(--space-16); margin-top: var(--space-10); }
.legend i { display: inline-block; width: 10px; height: 10px; margin-right: var(--space-8); }
</style>
