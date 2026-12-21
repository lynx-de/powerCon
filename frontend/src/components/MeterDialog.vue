<script setup lang="ts">
// Adds a meter, corrects `meter`, or replaces it (`replace`): then the end of the old and the start of the new one.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { date, kindOf, parseDate, texts, today, toValues } from '../format'
import type { Store } from '../store'
import type { Circuit, High, HtRegister, Kind, Meter } from '../types'
import DateField from './DateField.vue'
import FormDialog from './FormDialog.vue'
import ValueFields from './ValueFields.vue'

const props = defineProps<{ store: Store, circuit: Circuit, meter?: Meter, replace?: boolean }>()
const isOpen = defineModel<boolean>({ required: true })
const { t } = useI18n()

const old = props.replace ? undefined : props.meter
const number = ref(old?.number ?? '')
const kind = ref<Kind>(props.meter ? kindOf(props.meter.start) : 'normal')
const ht = ref<HtRegister>(props.meter?.ht ?? '1.8.1')
/** Of the installation, or of the replacement. */
const day = ref(date(old?.installed ?? today()))
const start = ref(old ? texts(old.start) : [])
// Next to a meter in use only an earlier one can be added.
const isRemoved = ref(!props.replace && (old ? old.removed !== null : props.circuit.meters.some(m => !m.removed)))
const removedOn = ref(old?.removed ? date(old.removed.date) : '')
const end = ref(old?.removed ? texts(old.removed.values) : [])
const rules = [(v: string) => !!v?.trim() || t('required')]

async function submit () {
  const fields = { number: number.value, ht: ht.value, start: toValues(kind.value, start.value) }
  if (props.replace && props.meter) {
    const { unusually_high: high } = await props.store.change<{ unusually_high: High | null }>('meter.replace', {
      ...fields, circuit: props.circuit.id, date: parseDate(day.value), end: toValues(kindOf(props.meter.start), end.value),
    })
    props.store.warn(props.circuit.id, high)
    props.store.toast(t('meter.replaced'))
    return
  }
  const removed = isRemoved.value ? { date: parseDate(removedOn.value), values: toValues(kind.value, end.value) } : null
  const all = { ...fields, installed: parseDate(day.value), removed }
  if (old) await props.store.change('meter.change', { ...all, meter: old.id })
  else await props.store.change('meter.create', { ...all, circuit: props.circuit.id })
  props.store.toast(t('saved'))
}
const title = props.meter ? t(props.replace ? 'meter.replaceTitle' : 'meter.changeTitle', { number: props.meter.number }) : t('meter.createTitle')
const action = t(props.replace ? 'meter.replaceDo' : old ? 'save' : 'meter.createDo')
</script>

<template>
  <FormDialog v-model="isOpen" :title="title" :action="action" :submit="submit">
    <template v-if="replace && meter">
      <DateField v-model="day" :label="t('meter.replacedOn')" />
      <ValueFields v-model="end" :label="t('meter.endOld')" :kind="kindOf(meter.start)" :ht="meter.ht" />
    </template>
    <v-text-field v-model="number" :label="t(replace ? 'meter.newNumber' : 'meter.number')" :rules="rules" validate-on="blur" hide-details="auto" maxlength="100" autocomplete="off" />
    <div class="choice">
      <span class="text-label">{{ t('kind.label') }}</span>
      <v-btn-toggle v-model="kind" mandatory :aria-label="t('kind.label')">
        <v-btn value="normal">{{ t('kind.normal') }}</v-btn>
        <v-btn value="htnt">{{ t('kind.htnt') }}</v-btn>
      </v-btn-toggle>
    </div>
    <div v-if="kind === 'htnt'" class="choice ru-swap">
      <span class="text-label">{{ t('kind.ht') }}</span>
      <v-btn-toggle v-model="ht" mandatory :aria-label="t('kind.ht')">
        <v-btn value="1.8.1">1.8.1</v-btn>
        <v-btn value="1.8.2">1.8.2</v-btn>
      </v-btn-toggle>
    </div>
    <DateField v-if="!replace" v-model="day" :label="t('meter.installed')" />
    <ValueFields v-model="start" :label="t(replace ? 'meter.startNew' : 'meter.start')" :kind="kind" :ht="ht" />
    <template v-if="!replace">
      <v-checkbox v-model="isRemoved" :label="t('meter.removed')" hide-details />
      <template v-if="isRemoved">
        <DateField v-model="removedOn" :label="t('meter.removedOn')" />
        <ValueFields v-model="end" :label="t('meter.end')" :kind="kind" :ht="ht" />
      </template>
    </template>
  </FormDialog>
</template>

<style scoped>
.choice { display: flex; align-items: center; justify-content: space-between; gap: var(--space-10); }
</style>
