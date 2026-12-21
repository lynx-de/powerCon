<script setup lang="ts">
// Creates a circuit, or renames `circuit`.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Store } from '../store'
import type { Circuit } from '../types'
import FormDialog from './FormDialog.vue'

const props = defineProps<{ store: Store, circuit?: Circuit }>()
const isOpen = defineModel<boolean>({ required: true })
const { t } = useI18n()
const name = ref(props.circuit?.name ?? '')
const rules = [(v: string) => !!v?.trim() || t('required')]

async function submit () {
  if (props.circuit) {
    await props.store.change('circuit.rename', { circuit: props.circuit.id, name: name.value })
  } else {
    const { id } = await props.store.change<{ id: number }>('circuit.create', { name: name.value })
    props.store.open('circuit', id)
  }
  props.store.toast(t('saved'))
}
</script>

<template>
  <FormDialog v-model="isOpen" :title="t(circuit ? 'circuit.renameTitle' : 'circuit.createTitle')" :action="t(circuit ? 'circuit.renameDo' : 'circuit.createDo')" :submit="submit">
    <v-text-field v-model="name" :label="t('circuit.name')" :hint="t('circuit.nameHint')" persistent-hint :rules="rules" validate-on="blur" maxlength="100" autofocus autocomplete="off" />
  </FormDialog>
</template>
