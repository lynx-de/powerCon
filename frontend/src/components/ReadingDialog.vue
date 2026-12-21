<script setup lang="ts">
// Corrects the reading `entry`, or adds one to `meter`, also to one no longer in use.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { date, kindOf, parseDate, texts, toValues } from '../format'
import type { Store } from '../store'
import type { Circuit, Entry, High, Meter } from '../types'
import DateField from './DateField.vue'
import FormDialog from './FormDialog.vue'
import ValueFields from './ValueFields.vue'

const props = defineProps<{ store: Store, circuit: Circuit, meter: Meter, entry?: Entry }>()
const isOpen = defineModel<boolean>({ required: true })
const { t } = useI18n()
const kind = kindOf(props.meter.start)
const title = props.entry ? t('reading.changeTitle', { date: date(props.entry.date) }) : t('reading.createTitle', { number: props.meter.number })
const day = ref(props.entry ? date(props.entry.date) : '')
const values = ref(props.entry ? texts(props.entry.values) : [])

async function submit () {
  const fields = { date: parseDate(day.value), values: toValues(kind, values.value) }
  const { unusually_high: high } = await (props.entry
    ? props.store.change<{ unusually_high: High | null }>('reading.change', { ...fields, reading: props.entry.reading })
    : props.store.change<{ unusually_high: High | null }>('reading.create', { ...fields, meter: props.meter.id }))
  props.store.warn(props.circuit.id, high)
  props.store.toast(t('saved'))
}
</script>

<template>
  <FormDialog v-model="isOpen" :title="title" :action="t('save')" :submit="submit">
    <DateField v-model="day" :label="t('date.label')" />
    <ValueFields v-model="values" :label="t('read.meter', { number: meter.number })" :kind="kind" :ht="meter.ht" />
  </FormDialog>
</template>
