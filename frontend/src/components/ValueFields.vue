<script setup lang="ts">
// One field in kWh per register of a meter. The model is the typed texts; `toValues` reads them.
import { useI18n } from 'vue-i18n'
import { parseKwh, registerName, registers } from '../format'
import type { HtRegister, Kind } from '../types'

const props = defineProps<{ label: string, kind: Kind, ht: HtRegister }>()
const texts = defineModel<string[]>({ required: true })
const { t } = useI18n()
const rules = [(v: string) => !!v?.trim() || t('required'), (v: string) => parseKwh(v) !== null || t('number')]
function set (at: number, text: string) {
  texts.value = registers(props.kind).map((_, i) => (i === at ? text : texts.value[i] ?? ''))
}
</script>

<template>
  <v-text-field
    v-for="(r, i) in registers(kind)" :key="r" :model-value="texts[i] ?? ''" :label="`${label}, ${registerName(r, ht)}`" suffix="kWh"
    inputmode="decimal" autocomplete="off" :rules="rules" validate-on="blur" hide-details="auto" @update:model-value="set(i, $event)"
  />
</template>
