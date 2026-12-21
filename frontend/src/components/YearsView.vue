<script setup lang="ts">
// Reading years as bars, in kWh or euro, and as a table; for one circuit and for all of them.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { change, euro, kwh, period, yearName } from '../format'
import type { TotalYear, Year } from '../types'
import YearBars, { type Bar } from './YearBars.vue'

const props = defineProps<{ years: (Year | TotalYear)[] }>()
const { t } = useI18n()
const unit = ref<'kwh' | 'euro'>('kwh')
const newestFirst = computed(() => [...props.years].reverse())
const isCalculated = computed(() => props.years.some(y => y.calculated))
const isMissing = computed(() => props.years.some(y => y.price_missing))
const money = (y: Year | TotalYear) => (y.cost === null ? t('cost.missing') : `${euro(y.cost.total)}${y.price_missing ? ` (${t('cost.partly')})` : ''}${y.calculated ? ' *' : ''}`)
const delta = (permille: number | null) => (permille === null ? '' : change(permille))
const incomplete = (y: Year | TotalYear) => ('incomplete' in y ? y.incomplete : y.per_365_days === null)
const bars = computed<Bar[]>(() => props.years.map((y) => {
  if (unit.value === 'kwh') return { name: yearName(y), text: kwh(y.total, 0), title: (['ht', 'nt', 'normal'] as const).filter(k => y[k] > 0).map(k => `${t(`tariff.${k}`)} ${kwh(y[k])}`).join(', '), parts: (['ht', 'nt', 'normal'] as const).map(key => ({ key, value: y[key] })) }
  const c = y.cost
  const text = !c ? t('cost.missing') : y.price_missing ? `${euro(c.total)} (${t('cost.partly')})` : euro(c.total)
  const split = c ? (['ht', 'nt', 'normal', 'base'] as const).filter(k => c[k] > 0).map(k => `${t(`tariff.${k}`)} ${euro(c[k])}`).join(', ') : ''
  return { name: yearName(y), text, title: split, parts: c ? (['ht', 'nt', 'normal', 'base'] as const).map(key => ({ key, value: c[key] })) : [] }
}))
</script>

<template>
  <v-btn-toggle v-model="unit" mandatory :aria-label="t('years.unit')" class="unit">
    <v-btn value="kwh">kWh</v-btn>
    <v-btn value="euro">€</v-btn>
  </v-btn-toggle>
  <YearBars :bars="bars" :label="t(unit === 'kwh' ? 'years.usedChart' : 'years.costChart')" />
  <v-table class="plain">
    <thead>
      <tr>
        <th scope="col">{{ t('years.year') }}</th>
        <th v-if="years.some(y => 'from' in y)" scope="col">{{ t('years.period') }}</th>
        <th scope="col" class="text-right">{{ t('years.used') }}</th>
        <th v-if="years.some(y => y.ht + y.nt > 0)" scope="col" class="text-right">{{ t('tariff.ht') }} / {{ t('tariff.nt') }}</th>
        <th scope="col" class="text-right">{{ t('years.perDay') }}</th>
        <th v-if="years.some(y => 'from' in y)" scope="col" class="text-right">{{ t('years.per365') }}</th>
        <th scope="col" class="text-right">{{ t('years.change') }}</th>
        <th scope="col" class="text-right">{{ t('cost.title') }}</th>
        <th scope="col" class="text-right">{{ t('cost.change') }}</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="y in newestFirst" :key="yearName(y)">
        <td>{{ yearName(y) }}<template v-if="'incomplete' in y && incomplete(y)"> ({{ t('years.incomplete') }})</template></td>
        <td v-if="'from' in y">{{ period(y.from, y.to) }}</td>
        <td class="text-right">{{ kwh(y.total) }}</td>
        <td v-if="years.some(x => x.ht + x.nt > 0)" class="text-right">{{ y.ht + y.nt > 0 ? `${kwh(y.ht)} / ${kwh(y.nt)}` : '' }}</td>
        <td class="text-right">{{ kwh(y.per_day) }}</td>
        <td v-if="'from' in y" class="text-right">{{ y.per_365_days === null ? t('years.incomplete') : kwh(y.per_365_days) }}</td>
        <td class="text-right">{{ delta(y.change) }}</td>
        <td class="text-right">{{ money(y) }}</td>
        <td class="text-right">{{ delta(y.cost_change) }}</td>
      </tr>
    </tbody>
  </v-table>
  <p v-if="isCalculated" class="text-caption text-muted note">* {{ t('cost.calculated') }}</p>
  <v-alert v-if="isMissing" type="warning" class="note">{{ t('cost.addPrice') }}</v-alert>
</template>

<style scoped>
.unit { margin-top: var(--space-12); }
.plain { border: 0; box-shadow: none; margin-top: var(--space-8); }
.plain :deep(td) { white-space: nowrap; }
.note { margin-top: var(--space-12); }
</style>
