<script setup lang="ts">
// "Ablesen": all active meters on one page. The core checks while typing (reading.check); nothing is calculated here.
import { computed, onActivated, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiAlertCircleOutline, mdiAlertOutline, mdiCheck } from '@mdi/js'
import { run, toAppError } from '../api'
import DateField from '../components/DateField.vue'
import { date, errorText, highText, kindOf, kwh, last, parseDate, parseKwh, reading, registerName, registers, today, toValues, valueOf } from '../format'
import RuText from '../plugins/RuText.vue'
import type { Store } from '../store'
import type { AppError, Check, Meter } from '../types'

const props = defineProps<{ store: Store }>()
const { t } = useI18n()
const s = props.store.s

const day = ref(date(today()))
const typed = reactive<Record<number, string[]>>({})
type Message = { tone: 'ok' | 'warning' | 'error' | 'hint', text: string }
const messages = reactive<Record<number, Message | undefined>>({})
const isChecking = ref(false)
const failed = ref<AppError | null>(null)
// The page is kept alive, also over midnight.
onActivated(() => { if (!Object.keys(typed).length) day.value = date(today()) })

const rows = computed(() => s.circuits.flatMap(c => c.meters.filter(m => !m.removed).map(meter => ({ circuit: c, meter }))))
const unreadable = computed(() => s.circuits.flatMap(c => (c.unreadable && c.error ? [{ ...c.error, args: { ...c.error.args, circuit: c.name } }] : [])))
const textsOf = (m: Meter) => registers(kindOf(m.start)).map((_, i) => typed[m.id]?.[i] ?? '')
function type (m: Meter, at: number, text: string) { typed[m.id] = textsOf(m).map((old, i) => (i === at ? text : old)) }

async function check (m: Meter): Promise<Message | undefined> {
  const texts = textsOf(m)
  if (texts.every(x => !x.trim())) return undefined
  if (texts.some(x => x.trim() && parseKwh(x) === null)) return { tone: 'error', text: t('number') }
  const values = toValues(kindOf(m.start), texts)
  if (!values) return { tone: 'hint', text: t('read.both') }
  const on = parseDate(day.value)
  if (!on) return { tone: 'error', text: t('date.invalid') }
  try {
    const { since_last: since, unusually_high: high } = await run<Check>('reading.check', { meter: m.id, date: on, values })
    if (high) return { tone: 'warning', text: highText(high) }
    return { tone: 'ok', text: since ? t('read.ok', { total: kwh(since.total), from: date(since.from), perDay: kwh(since.per_day) }) : '' }
  } catch (e) {
    const error = toAppError(e)
    if (error.code === 'switched') void props.store.reopen()
    return { tone: 'error', text: errorText(error) }
  }
}

let timer: ReturnType<typeof setTimeout> | undefined
let round = 0
async function checkAll () {
  const own = ++round
  const all = await Promise.all(rows.value.map(async ({ meter }) => [meter.id, await check(meter)] as const))
  if (own !== round) return // something else was typed meanwhile
  for (const [id, message] of all) messages[id] = message
  isChecking.value = false
}
// After a short pause, so that a value half typed is not called too low.
watch([typed, day, rows], () => {
  round++
  isChecking.value = true
  clearTimeout(timer)
  timer = setTimeout(checkAll, 300)
}, { deep: true })
onBeforeUnmount(() => clearTimeout(timer))

const ready = computed(() => rows.value.filter(({ meter }) => ['ok', 'warning'].includes(messages[meter.id]?.tone ?? '')))

async function save () {
  // Not while a new storage connects: the ids of the later readings would meet the new database.
  if (s.switching || s.saving) return
  s.saving = true
  failed.value = null
  let saved = 0
  const on = parseDate(day.value)
  const { generation } = s
  for (const { meter } of ready.value) {
    // The ids of the rest belong to the storage before.
    if (s.generation !== generation) break
    const values = toValues(kindOf(meter.start), textsOf(meter))
    try {
      await run('reading.create', { meter: meter.id, date: on, values })
      delete typed[meter.id]
      saved++
    } catch (e) { // what was typed stays
      const error = toAppError(e)
      if (error.code === 'switched') await props.store.reopen()
      failed.value ??= error
    }
  }
  await props.store.load()
  s.saving = false
  if (saved) props.store.toast(t('read.saved', saved))
}
const icons = { ok: mdiCheck, warning: mdiAlertOutline, error: mdiAlertCircleOutline, hint: undefined }
</script>

<template>
  <form class="page ru-stagger" @submit.prevent="save">
    <header class="head">
      <h1 class="text-title-lg">{{ t('read.title') }}</h1>
      <v-spacer />
      <DateField v-model="day" :label="t('read.date')" class="day" />
      <v-btn type="submit" color="accent" :prepend-icon="mdiCheck" :disabled="!ready.length || isChecking || !!s.switching" :loading="s.saving">
        <RuText :text="t('read.save', ready.length)" />
      </v-btn>
    </header>
    <v-alert v-if="failed" type="error">{{ errorText(failed) }}</v-alert>
    <v-alert v-for="e in unreadable" :key="e.args.circuit" type="error">{{ errorText(e) }}</v-alert>
    <p v-if="!rows.length && !unreadable.length" class="text-body text-muted">{{ t('read.none') }}</p>
    <v-card v-for="{ circuit, meter } in rows" :key="meter.id" class="pa-4" role="group" :aria-label="circuit.name">
      <div class="title">
        <h2 class="text-title">{{ circuit.name }}</h2>
        <span class="text-caption text-muted">{{ t('read.meter', { number: meter.number }) }}</span>
      </div>
      <div class="fields">
        <v-text-field
          v-for="(r, i) in registers(kindOf(meter.start))" :key="r" :model-value="textsOf(meter)[i]" :label="registerName(r, meter.ht)" suffix="kWh"
          inputmode="decimal" autocomplete="off" persistent-hint :disabled="s.saving" :error="messages[meter.id]?.tone === 'error'"
          :hint="t('read.last', { value: reading(valueOf(last(meter).values, r) ?? 0), date: date(last(meter).date) })" @update:model-value="type(meter, i, $event)"
        />
      </div>
      <p class="message text-small" :class="messages[meter.id]?.tone" aria-live="polite">
        <template v-if="messages[meter.id]"><v-icon v-if="icons[messages[meter.id]!.tone]" :icon="icons[messages[meter.id]!.tone]" size="18" /> {{ messages[meter.id]!.text }}</template>
      </p>
    </v-card>
  </form>
</template>

<style scoped>
.head { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-10); }
.day { flex: 0 0 190px; }
.title { display: flex; align-items: baseline; gap: var(--space-10); margin-bottom: var(--space-12); }
.fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: var(--space-16); max-width: 640px; }
.message { min-height: 1.5em; margin-top: var(--space-8); color: var(--muted); }
.message.ok { color: var(--primary-text); }
.message.warning { color: var(--accent-text); }
.message.error { color: var(--danger); }
</style>
