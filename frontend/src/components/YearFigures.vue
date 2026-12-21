<script setup lang="ts">
// The figures of one reading year: consumption, cost, average per day and NT share.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { change, euro, kwh, percent, yearName } from '../format'
import type { Totals } from '../types'

const props = defineProps<{ year: Totals }>()
const { t } = useI18n()
const delta = (permille: number | null) => (permille === null ? '' : t('years.changeFrom', { change: change(permille) }))
const figures = computed(() => {
  const y = props.year
  const marks = [y.price_missing && y.cost ? t('cost.partly') : '', y.calculated ? t('cost.isCalculated') : ''].filter(Boolean)
  return [
    { label: t('years.used'), value: kwh(y.total, 0), note: delta(y.change) },
    { label: t('cost.withBase'), value: y.cost ? euro(y.cost.total) : t('cost.missing'), note: marks.join(', ') || delta(y.cost_change) },
    { label: t('cost.perDay'), value: kwh(y.per_day), note: y.cost_per_day === null ? '' : [t('cost.aDay', { cost: euro(y.cost_per_day) }), ...marks].join(', ') },
    ...(y.nt_share === null ? [] : [{ label: t('cost.ntShare'), value: percent(y.nt_share), note: kwh(y.nt, 0) }]),
  ]
})
</script>

<template>
  <section :aria-label="t('years.figures', { year: yearName(year) })">
    <p class="text-caption text-muted">{{ t('years.figures', { year: yearName(year) }) }}</p>
    <div class="figures">
      <v-card v-for="f in figures" :key="f.label" class="pa-4">
        <p class="text-label text-muted">{{ f.label }}</p>
        <p class="text-title-lg">{{ f.value }}</p>
        <p class="text-caption text-muted">{{ f.note }}</p>
      </v-card>
    </div>
  </section>
</template>

<style scoped>
.figures { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: var(--space-16); margin-top: var(--space-8); }
</style>
