<script setup lang="ts">
// Everything about one circuit (draft B): its meters as a timeline, its readings and its reading years.
import { computed, nextTick, ref, shallowRef, watch, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiDelete, mdiDotsVertical, mdiPencil, mdiPlus, mdiSwapHorizontal } from '@mdi/js'
import CircuitDialog from '../components/CircuitDialog.vue'
import FormDialog from '../components/FormDialog.vue'
import MeterDialog from '../components/MeterDialog.vue'
import ReadingDialog from '../components/ReadingDialog.vue'
import YearFigures from '../components/YearFigures.vue'
import YearsView from '../components/YearsView.vue'
import { date, errorText, highText, kindOf, kwh, period, reading, registerName, registers, valueOf } from '../format'
import type { Store } from '../store'
import type { Circuit, Entry, Meter, Register, Values } from '../types'

const props = defineProps<{ store: Store, circuit: Circuit }>()
const { t } = useI18n()
const s = props.store.s
const tab = ref('years')

const active = computed(() => props.circuit.meters.find(m => !m.removed))
/** "Ablesen" is about all circuits. */
const canRead = computed(() => s.circuits.some(c => c.meters.some(m => !m.removed)))
const newest = computed(() => active.value ?? props.circuit.meters.at(-1))
const entries = computed(() => [...props.circuit.entries].reverse())
const newestYear = computed(() => props.circuit.years.years.at(-1))
const columns = computed(() => (['1.8.0', '1.8.1', '1.8.2'] as Register[]).filter(r => props.circuit.entries.some(e => r in e.values)))
const meterOf = (e: Entry) => props.circuit.meters.find(m => m.id === e.meter)
/** With HT or NT where all meters of the circuit agree on it. */
function columnName (r: Register) {
  const hts = new Set(props.circuit.meters.filter(m => r in m.start).map(m => m.ht))
  const [ht] = hts
  return hts.size === 1 && ht ? registerName(r, ht) : r
}
const cell = (e: Entry, r: Register) => { const wh = valueOf(e.values, r); return wh === undefined ? '' : reading(wh) }
const values = (v: Values, m: Meter) => registers(kindOf(v)).map(r => `${registerName(r, m.ht)}: ${reading(valueOf(v, r) ?? 0)}`).join(', ')

/** One dialog at a time; `text` is the body of a question without fields. */
const dialog = shallowRef<{ key: number, view: Component, props: object, text?: string } | null>(null)
const isOpen = ref(false)
/** The button of the row menu a dialog was opened from; the focus goes back to it. */
let opener: HTMLElement | null = null
watch(isOpen, async open => { if (!open) { await nextTick(); opener?.focus() } })
function show (view: Component, given: object = {}, text?: string) {
  opener = document.querySelector<HTMLElement>('[aria-haspopup="menu"][aria-expanded="true"]')
  dialog.value = { key: (dialog.value?.key ?? 0) + 1, view, props: view === FormDialog ? given : { store: props.store, circuit: props.circuit, ...given }, text }
  isOpen.value = true
}
function askDelete (title: string, text: string, id: string, params: object) {
  const submit = async () => { await props.store.change(id, params); props.store.toast(t('deleted')) }
  show(FormDialog, { title, action: t('circuit.deleteDo'), danger: true, submit }, text)
}
function deleteCircuit () {
  const { id, name, meters } = props.circuit
  const readings = meters.reduce((n, m) => n + m.readings.length, 0)
  const text = [props.circuit.unreadable ? t('circuit.deleteUnreadable') : t('circuit.deleteText', { meters: t('circuit.meters', meters.length), readings: t('circuit.readings', readings) })]
  // With data that cannot be read the prices are unknown: say that they go too.
  if (props.circuit.error && !props.circuit.unreadable) text.push(t('circuit.deleteAllPrices'))
  else if (props.circuit.prices.length) text.push(t('circuit.deletePrices', props.circuit.prices.length))
  askDelete(t('circuit.deleteTitle', { name }), text.join(' '), 'circuit.delete', { circuit: id, confirm: true })
}
function deleteMeter (m: Meter) {
  askDelete(t('meter.deleteTitle', { number: m.number }), t('meter.deleteText', { readings: t('circuit.readings', m.readings.length) }), 'meter.delete', { meter: m.id, confirm: true })
}
function deleteReading (e: Entry) {
  askDelete(t('reading.deleteTitle', { date: date(e.date) }), t('reading.deleteText'), 'reading.delete', { reading: e.reading })
}
</script>

<template>
  <div class="page ru-stagger">
    <header class="head">
      <h1 class="text-title-lg">{{ circuit.name }}</h1>
      <v-chip v-if="newest">{{ t(`kind.${kindOf(newest.start)}`) }}: {{ registers(kindOf(newest.start)).map(r => registerName(r, newest!.ht)).join(', ') }}</v-chip>
      <v-btn icon variant="text" size="small" density="comfortable" :aria-label="t('circuit.more')">
        <v-icon :icon="mdiDotsVertical" />
        <v-menu activator="parent">
          <v-list role="menu">
            <v-list-item role="menuitem" :prepend-icon="mdiPencil" :title="t('circuit.rename')" @click="show(CircuitDialog)" />
            <v-list-item v-if="active" role="menuitem" :prepend-icon="mdiPlus" :title="t('meter.createEarlier')" @click="show(MeterDialog)" />
            <v-divider />
            <v-list-item role="menuitem" :prepend-icon="mdiDelete" :title="t('circuit.delete')" @click="deleteCircuit" />
          </v-list>
        </v-menu>
      </v-btn>
      <v-spacer />
      <v-btn v-if="active" :prepend-icon="mdiSwapHorizontal" @click="show(MeterDialog, { meter: active, replace: true })">{{ t('meter.replace') }}</v-btn>
      <v-btn v-else-if="!circuit.unreadable" :prepend-icon="mdiPlus" @click="show(MeterDialog)">{{ t('meter.create') }}</v-btn>
      <v-btn v-if="canRead" color="accent" :prepend-icon="mdiPencil" @click="store.open('read')">{{ t('read.open') }}</v-btn>
    </header>

    <v-alert v-if="circuit.error" type="error">{{ errorText(circuit.error) }}</v-alert>
    <v-alert v-if="s.high?.circuit === circuit.id" type="warning" closable :close-label="t('close')" @click:close="s.high = null">{{ highText(s.high.high) }}</v-alert>

    <YearFigures v-if="newestYear" :year="newestYear" />

    <v-card v-if="!circuit.unreadable" class="pa-4">
      <h2 class="text-title">{{ t('meter.title') }}</h2>
      <p v-if="!circuit.meters.length" class="text-body text-muted">{{ t('meter.none') }}</p>
      <ol v-else class="timeline">
        <li v-for="m in circuit.meters" :key="m.id" :class="{ active: !m.removed }">
          <div class="meter">
            <span class="text-body-strong name">{{ m.number }}</span>
            <v-chip v-if="!m.removed">{{ t('meter.active') }}</v-chip>
            <v-btn icon variant="text" size="small" density="comfortable" :aria-label="t('meter.more', { number: m.number })">
              <v-icon :icon="mdiDotsVertical" />
              <v-menu activator="parent">
                <v-list role="menu">
                  <v-list-item role="menuitem" :prepend-icon="mdiPlus" :title="t('reading.create')" @click="show(ReadingDialog, { meter: m })" />
                  <v-list-item role="menuitem" :prepend-icon="mdiPencil" :title="t('meter.change')" @click="show(MeterDialog, { meter: m })" />
                  <v-divider />
                  <v-list-item role="menuitem" :prepend-icon="mdiDelete" :title="t('meter.delete')" @click="deleteMeter(m)" />
                </v-list>
              </v-menu>
            </v-btn>
          </div>
          <p class="text-caption text-muted">{{ m.removed ? period(m.installed, m.removed.date) : t('meter.from', { from: date(m.installed) }) }}</p>
          <p v-if="m.removed" class="text-caption text-muted">{{ t('meter.end') }} {{ values(m.removed.values, m) }}</p>
        </li>
      </ol>
      <p v-if="circuit.meters.length > 1" class="text-caption text-muted">{{ t('meter.across') }}</p>
    </v-card>

    <v-card v-if="circuit.meters.length && !circuit.error" class="pa-4">
      <v-tabs v-model="tab">
        <v-tab value="years">{{ t('years.tab') }}</v-tab>
        <v-tab value="readings">{{ t('reading.tab') }}</v-tab>
      </v-tabs>
      <v-table v-if="tab === 'readings'" class="ru-swap plain">
        <thead>
          <tr>
            <th scope="col">{{ t('reading.date') }}</th>
            <th scope="col">{{ t('reading.meter') }}</th>
            <th v-for="r in columns" :key="r" scope="col" class="text-right">{{ columnName(r) }}</th>
            <th scope="col" class="text-right">{{ t('reading.used') }}</th>
            <th scope="col"><span class="d-sr-only">{{ t('reading.actions') }}</span></th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="e in entries" :key="`${e.kind}${e.meter}-${e.reading}`">
            <td>{{ date(e.date) }}</td>
            <td>{{ meterOf(e)?.number }}</td>
            <td v-for="r in columns" :key="r" class="text-right">{{ cell(e, r) }}</td>
            <td class="text-right">{{ e.used === null ? '' : kwh(e.used) }}</td>
            <td class="text-right">
              <v-chip v-if="e.kind !== 'reading'">{{ t(`reading.${e.kind}`) }}</v-chip>
              <v-btn v-else icon variant="text" size="small" density="comfortable" :aria-label="t('reading.more', { date: date(e.date) })">
                <v-icon :icon="mdiDotsVertical" />
                <v-menu activator="parent">
                  <v-list role="menu">
                    <v-list-item role="menuitem" :prepend-icon="mdiPencil" :title="t('reading.change')" @click="show(ReadingDialog, { meter: meterOf(e), entry: e })" />
                    <v-divider />
                    <v-list-item role="menuitem" :prepend-icon="mdiDelete" :title="t('reading.delete')" @click="deleteReading(e)" />
                  </v-list>
                </v-menu>
              </v-btn>
            </td>
          </tr>
        </tbody>
      </v-table>
      <div v-else class="ru-swap">
        <YearsView v-if="circuit.years.years.length" :years="circuit.years.years" />
        <p v-else class="text-body text-muted note">{{ t('years.none') }}</p>
        <p v-if="circuit.years.open_since" class="text-caption text-muted note">{{ t('years.open', { date: date(circuit.years.open_since) }) }}</p>
      </div>
    </v-card>

    <component :is="dialog.view" v-if="dialog" :key="dialog.key" v-model="isOpen" v-bind="dialog.props">
      <p v-if="dialog.text">{{ dialog.text }}</p>
    </component>
  </div>
</template>

<style scoped>
.head { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-10); }
.head h1 { overflow-wrap: anywhere; }
.timeline { display: flex; flex-wrap: wrap; gap: var(--space-16); list-style: none; padding: 0; margin-block: var(--space-12); }
.timeline li { flex: 1 1 220px; border-top: 2px solid var(--line); padding-top: var(--space-8); }
.timeline li.active { border-color: var(--primary-text); }
.meter { display: flex; align-items: center; gap: var(--space-8); }
.name { overflow-wrap: anywhere; }
/* Inside a card: no second surface. */
.plain { border: 0; box-shadow: none; margin-top: var(--space-8); }
.note { margin-top: var(--space-12); }
</style>
