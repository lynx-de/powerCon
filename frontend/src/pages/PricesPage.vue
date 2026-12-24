<script setup lang="ts">
// The price periods of one circuit at a time (D4).
import { computed, nextTick, ref, shallowRef, watch, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiDelete, mdiDotsVertical, mdiPencil, mdiPlus } from '@mdi/js'
import FormDialog from '../components/FormDialog.vue'
import PriceDialog from '../components/PriceDialog.vue'
import { cents, date, dayBefore, errorText, euros } from '../format'
import type { Store } from '../store'
import type { Price } from '../types'

const props = defineProps<{ store: Store }>()
const { t } = useI18n()
const s = props.store.s
const chosen = ref(s.chosen)
const circuit = computed(() => s.circuits.find(c => c.id === chosen.value) ?? s.circuits[0])
const rows = computed(() => (circuit.value?.prices ?? []).map((p, i, all) => {
  const next = all[i + 1]
  return { ...p, until: next ? date(dayBefore(next.from)) : t('price.open') }
}).reverse())

const dialog = shallowRef<{ key: number, view: Component, props: object, text?: string } | null>(null)
const isOpen = ref(false)
/** The button of the row menu a dialog was opened from; the focus goes back to it. */
let opener: HTMLElement | null = null
watch(isOpen, async open => { if (!open) { await nextTick(); opener?.focus() } })
function show (view: Component, given: object, text?: string) {
  opener = document.querySelector<HTMLElement>('[aria-haspopup="menu"][aria-expanded="true"]')
  dialog.value = { key: (dialog.value?.key ?? 0) + 1, view, props: given, text }
  isOpen.value = true
}
const edit = (price?: Price) => show(PriceDialog, { store: props.store, circuit: circuit.value, price })
function remove (p: Price) {
  const submit = async () => { await props.store.change('price.delete', { price: p.id }); props.store.toast(t('deleted')) }
  show(FormDialog, { title: t('price.deleteTitle', { date: date(p.from) }), action: t('circuit.deleteDo'), danger: true, submit }, t('price.deleteText'))
}
</script>

<template>
  <div class="page ru-stagger">
    <header class="head">
      <h1 class="text-title-lg">{{ t('price.title') }}</h1>
      <v-spacer />
      <v-btn v-if="circuit && !circuit.unreadable" color="accent" :prepend-icon="mdiPlus" @click="edit()">{{ t('price.create') }}</v-btn>
    </header>
    <p v-if="!circuit" class="text-body text-muted">{{ t('price.noCircuit') }}</p>
    <template v-else>
      <v-select :model-value="circuit.id" :items="s.circuits" item-title="name" item-value="id" :label="t('price.circuit')" hide-details class="pick" @update:model-value="chosen = $event" />
      <v-alert v-if="circuit.error" type="error">{{ errorText(circuit.error) }}</v-alert>
      <v-card v-if="rows.length || !circuit.error" class="pa-4">
        <p v-if="!rows.length" class="text-body text-muted">{{ t('price.none') }}</p>
        <v-table v-else class="plain">
          <thead>
            <tr>
              <th scope="col">{{ t('price.from') }}</th>
              <th scope="col">{{ t('price.until') }}</th>
              <th scope="col" class="text-right">{{ t('price.ht') }} ct/kWh</th>
              <th scope="col" class="text-right">{{ t('price.nt') }} ct/kWh</th>
              <th scope="col" class="text-right">{{ t('price.energy') }} ct/kWh</th>
              <th scope="col" class="text-right">{{ t('price.base') }} €</th>
              <th scope="col"><span class="d-sr-only">{{ t('reading.actions') }}</span></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="p in rows" :key="p.id">
              <td>{{ date(p.from) }}</td>
              <td>{{ p.until }}</td>
              <td class="text-right">{{ 'ht' in p.energy ? cents(p.energy.ht) : '' }}</td>
              <td class="text-right">{{ 'nt' in p.energy ? cents(p.energy.nt) : '' }}</td>
              <td class="text-right">{{ 'normal' in p.energy ? cents(p.energy.normal) : '' }}</td>
              <td class="text-right">{{ euros(p.base) }}</td>
              <td class="text-right">
                <v-btn icon variant="text" size="small" density="comfortable" :aria-label="t('price.more', { date: date(p.from) })">
                  <v-icon :icon="mdiDotsVertical" />
                  <v-menu activator="parent">
                    <v-list role="menu">
                      <v-list-item role="menuitem" :prepend-icon="mdiPencil" :title="t('price.change')" @click="edit(p)" />
                      <v-divider />
                      <v-list-item role="menuitem" :prepend-icon="mdiDelete" :title="t('price.delete')" @click="remove(p)" />
                    </v-list>
                  </v-menu>
                </v-btn>
              </td>
            </tr>
          </tbody>
        </v-table>
      </v-card>
    </template>
    <component :is="dialog.view" v-if="dialog" :key="dialog.key" v-model="isOpen" v-bind="dialog.props">
      <p v-if="dialog.text">{{ dialog.text }}</p>
    </component>
  </div>
</template>

<style scoped>
.head { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-10); }
.pick { max-width: 320px; }
.plain { border: 0; box-shadow: none; }
/* A narrow window scrolls the table sideways; the row menu stays in sight. */
.plain :is(th, td):last-child { position: sticky; right: 0; background: rgb(var(--v-theme-surface)); }
</style>
