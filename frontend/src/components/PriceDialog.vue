<script setup lang="ts">
// Creates a price period of `circuit`, or corrects `price`.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { cents, date, euros, parseCents, parseDate, parseEuro } from '../format'
import type { Store } from '../store'
import type { Circuit, Energy, Price } from '../types'
import DateField from './DateField.vue'
import FormDialog from './FormDialog.vue'

const props = defineProps<{ store: Store, circuit: Circuit, price?: Price }>()
const isOpen = defineModel<boolean>({ required: true })
const { t } = useI18n()
const old = props.price
/** As the newest meter counts, unless the period says otherwise. */
const isHtNt = ref(old ? 'ht' in old.energy : '1.8.1' in (props.circuit.meters.at(-1)?.start ?? {}))
const from = ref(old ? date(old.from) : '')
const normal = ref(old && 'normal' in old.energy ? cents(old.energy.normal) : '')
const ht = ref(old && 'ht' in old.energy ? cents(old.energy.ht) : '')
const nt = ref(old && 'nt' in old.energy ? cents(old.energy.nt) : '')
const base = ref(old ? euros(old.base) : '')
const required = (v: string) => !!v?.trim() || t('required')
const centRules = [required, (v: string) => parseCents(v) !== null || t('priceNumber')]
const baseRules = [required, (v: string) => parseEuro(v) !== null || t('priceNumber')]

async function submit () {
  const energy = (isHtNt.value ? { ht: parseCents(ht.value), nt: parseCents(nt.value) } : { normal: parseCents(normal.value) }) as Energy
  const fields = { from: parseDate(from.value), energy, base: parseEuro(base.value) }
  await (old
    ? props.store.change('price.change', { ...fields, price: old.id })
    : props.store.change('price.create', { ...fields, circuit: props.circuit.id }))
  props.store.toast(t('saved'))
}
</script>

<template>
  <FormDialog v-model="isOpen" :title="t(price ? 'price.changeTitle' : 'price.createTitle', { name: circuit.name })" :action="t('save')" :submit="submit">
    <DateField v-model="from" :label="t('price.from')" />
    <v-btn-toggle v-model="isHtNt" mandatory :aria-label="t('price.kind')">
      <v-btn :value="false">{{ t('price.single') }}</v-btn>
      <v-btn :value="true">{{ t('price.htnt') }}</v-btn>
    </v-btn-toggle>
    <template v-if="isHtNt">
      <v-text-field v-model="ht" :label="t('price.ht')" suffix="ct/kWh" inputmode="decimal" autocomplete="off" :rules="centRules" validate-on="blur" hide-details="auto" />
      <v-text-field v-model="nt" :label="t('price.nt')" suffix="ct/kWh" inputmode="decimal" autocomplete="off" :rules="centRules" validate-on="blur" hide-details="auto" />
    </template>
    <v-text-field v-else v-model="normal" :label="t('price.energy')" suffix="ct/kWh" inputmode="decimal" autocomplete="off" :rules="centRules" validate-on="blur" hide-details="auto" />
    <v-text-field v-model="base" :label="t('price.base')" suffix="€" inputmode="decimal" autocomplete="off" :rules="baseRules" validate-on="blur" hide-details="auto" />
  </FormDialog>
</template>
