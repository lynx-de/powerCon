<script setup lang="ts">
// A date, typed day first or picked. The model is the typed text; `parseDate` reads it.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiCalendar } from '@mdi/js'
import { date, isoDate, parseDate } from '../format'

defineProps<{ label: string }>()
const text = defineModel<string>({ required: true })
const { t } = useI18n()
const isOpen = ref(false)
const picked = computed(() => {
  const [y, m, d] = parseDate(text.value)?.split('-').map(Number) ?? []
  return y && m && d ? new Date(y, m - 1, d) : null
})
function pick (day: unknown) {
  if (day instanceof Date) text.value = date(isoDate(day))
  isOpen.value = false
}
const rules = [(v: string) => parseDate(v ?? '') !== null || t('date.invalid')]
</script>

<template>
  <v-text-field v-model="text" :label="label" :placeholder="t('date.placeholder')" persistent-placeholder :rules="rules" validate-on="blur" hide-details="auto" autocomplete="off">
    <template #append-inner>
      <v-btn icon variant="text" size="small" density="comfortable" :aria-label="t('date.pick')">
        <v-icon :icon="mdiCalendar" />
        <!-- Beside the field: below it, it would cover the buttons of a dialog. -->
        <v-menu v-model="isOpen" activator="parent" location="end center" :close-on-content-click="false">
          <v-date-picker :model-value="picked" first-day-of-week="1" hide-header show-adjacent-months @update:model-value="pick" />
        </v-menu>
      </v-btn>
    </template>
  </v-text-field>
</template>
