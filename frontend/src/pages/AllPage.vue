<script setup lang="ts">
// All circuits added up, and how the newest year is distributed over them.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import YearFigures from '../components/YearFigures.vue'
import YearsView from '../components/YearsView.vue'
import { errorText, euro, kwh, percent, yearName } from '../format'
import type { Store } from '../store'

const props = defineProps<{ store: Store }>()
const { t } = useI18n()
const s = props.store.s
const newest = computed(() => s.totals.at(-1))
</script>

<template>
  <div class="page ru-stagger">
    <h1 class="text-title-lg">{{ t('all.title') }}</h1>
    <v-alert v-if="s.totalsError" type="error">{{ errorText(s.totalsError) }}</v-alert>
    <p v-else-if="!newest" class="text-body text-muted">{{ t('years.none') }}</p>
    <template v-else>
      <YearFigures :year="newest" />
      <v-card class="pa-4">
        <h2 class="text-title">{{ t('all.distribution', { year: yearName(newest) }) }}</h2>
        <ul class="parts">
          <li v-for="p in newest.circuits" :key="p.circuit">
            <div class="line">
              <span class="text-body-strong">{{ p.name }}</span>
              <span>{{ kwh(p.total, 0) }}<template v-if="p.share !== null"> · {{ percent(p.share) }}</template> · {{ p.cost === null ? t('cost.missing') : euro(p.cost) }}<template v-if="p.cost !== null && p.price_missing"> ({{ t('cost.partly') }})</template></span>
            </div>
            <div class="bar" aria-hidden="true"><i :style="{ width: `${(p.share ?? 0) / 10}%` }" /></div>
          </li>
        </ul>
      </v-card>
      <v-card class="pa-4">
        <h2 class="text-title">{{ t('years.tab') }}</h2>
        <YearsView :years="s.totals" />
      </v-card>
    </template>
  </div>
</template>

<style scoped>
.parts { list-style: none; padding: 0; margin: var(--space-12) 0 0; display: grid; gap: var(--space-14); }
.line { display: flex; flex-wrap: wrap; justify-content: space-between; gap: var(--space-8); }
.bar { height: 6px; background: var(--primary-soft); margin-top: var(--space-8); }
.bar i { display: block; height: 100%; background: var(--primary); }
</style>
