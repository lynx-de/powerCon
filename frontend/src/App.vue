<script setup lang="ts">
// The frame of draft B: the circuits on the left, the chosen one on the right.
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiChartPie, mdiCog, mdiCurrencyEur, mdiLightningBolt, mdiPlus } from '@mdi/js'
import AboutDialog from './components/AboutDialog.vue'
import CircuitDialog from './components/CircuitDialog.vue'
import { errorText, euro, kwh } from './format'
import AllPage from './pages/AllPage.vue'
import CircuitPage from './pages/CircuitPage.vue'
import PricesPage from './pages/PricesPage.vue'
import ReadPage from './pages/ReadPage.vue'
import SettingsPage from './pages/SettingsPage.vue'
import VersionEntry from './components/VersionEntry.vue'
import RuList from './plugins/RuList.vue'
import { createStore } from './store'
import type { Circuit } from './types'

const { t } = useI18n()
const store = createStore()
const s = store.s
const chosen = computed(() => s.circuits.find(c => c.id === s.chosen))
const isCreating = ref(false)
const dialog = ref(0)
const isAbout = ref(false)
const version = computed(() => s.releases.find(r => r.running)?.version ?? '')
function create () { dialog.value++; isCreating.value = true }

function lastYear (c: Circuit) {
  const y = c.years.years.at(-1)
  if (!y) return c.unreadable ? '' : t('nav.noYear')
  return `${y.year}: ${kwh(y.total, 0)}, ${y.cost && !y.price_missing ? euro(y.cost.total) : t(y.cost ? 'cost.partly' : 'cost.missing')}`
}

onMounted(() => {
  void store.loadSettings()
  void store.readLook()
  void store.load()
  void store.loadReleases()
  void store.searchUpdate()
  window.addEventListener('focus', store.readLook)
})
onBeforeUnmount(() => window.removeEventListener('focus', store.readLook))
</script>

<template>
  <v-app>
    <v-navigation-drawer permanent :mobile="false">
      <p class="text-title brand">powerCon</p>
      <v-list slim tag="nav" :aria-label="t('nav.circuits')">
        <RuList role="none">
          <v-list-item
            v-for="c in s.circuits" :key="c.id" :active="s.page === 'circuit' && c.id === s.chosen" :prepend-icon="mdiLightningBolt"
            :title="c.name" :subtitle="lastYear(c)" @click="store.open('circuit', c.id)"
          />
        </RuList>
        <v-list-item :prepend-icon="mdiPlus" :title="t('circuit.create')" @click="create" />
      </v-list>
      <template #append>
        <v-list slim>
          <v-list-item :active="s.page === 'all'" :prepend-icon="mdiChartPie" :title="t('all.title')" @click="store.open('all')" />
          <v-list-item :active="s.page === 'prices'" :prepend-icon="mdiCurrencyEur" :title="t('price.title')" @click="store.open('prices')" />
          <v-list-item :active="s.page === 'settings'" :prepend-icon="mdiCog" :title="t('nav.settings')" @click="store.open('settings')" />
          <VersionEntry :store="store" :version="version" @open="isAbout = true" />
        </v-list>
      </template>
    </v-navigation-drawer>
    <v-main>
      <v-alert v-if="s.isMoved" type="warning" closable :close-label="t('close')" class="ma-4" @click:close="s.isMoved = false">{{ t('storage.moved') }}</v-alert>
      <v-alert v-if="s.broken" type="error" class="ma-4">
        {{ errorText(s.broken) }} {{ t('settings.replaceHint') }}
        <template #append><v-btn variant="outlined" :disabled="s.saving" @click="store.resetSettings">{{ t('settings.replace') }}</v-btn></template>
      </v-alert>
      <v-alert v-else-if="s.error" type="error" class="ma-4">
        {{ errorText(s.error) }}
        <template v-if="s.page !== 'settings'" #append><v-btn variant="outlined" @click="store.open('settings')">{{ t('storage.openSettings') }}</v-btn></template>
      </v-alert>
      <v-alert v-if="s.switching" type="info" class="ma-4">{{ t('storage.switching') }}</v-alert>
      <v-alert v-if="s.storageFailure && s.page !== 'settings'" type="error" class="ma-4">{{ t('storage.failed') }} {{ errorText(s.storageFailure.error) }}</v-alert>
      <SettingsPage v-if="s.page === 'settings'" :store="store" />
      <!-- Kept alive: what was typed stays while looking something up. -->
      <KeepAlive :key="s.generation"><ReadPage v-if="s.page === 'read'" :store="store" /></KeepAlive>
      <template v-if="s.loaded">
        <AllPage v-if="s.page === 'all'" :store="store" />
        <PricesPage v-if="s.page === 'prices'" :store="store" />
        <CircuitPage v-if="s.page === 'circuit' && chosen" :key="chosen.id" :store="store" :circuit="chosen" />
        <div v-else-if="s.page === 'circuit' && !s.error" class="empty ru-stagger">
          <h1 class="text-title">{{ t('empty') }}</h1>
          <p class="text-body text-muted">{{ t('emptyHint') }}</p>
          <v-btn color="accent" :prepend-icon="mdiPlus" @click="create">{{ t('circuit.create') }}</v-btn>
        </div>
      </template>
    </v-main>
    <AboutDialog v-model="isAbout" :store="store" />
    <CircuitDialog v-if="dialog" :key="dialog" v-model="isCreating" :store="store" />
    <v-snackbar v-if="s.toast" :key="s.toast.id" :model-value="true" @update:model-value="s.toast = null">{{ s.toast.text }}</v-snackbar>
  </v-app>
</template>

<style scoped>
.brand { padding: var(--space-16) var(--space-16) var(--space-8); }
.empty { display: grid; place-content: center; justify-items: center; gap: var(--space-10); min-height: 100%; padding: var(--space-16); text-align: center; }
.v-list :deep(.v-list-item-title) { font-size: 14px; letter-spacing: 0; }
.v-list :deep(.v-list-item-subtitle) { font-size: 12px; letter-spacing: 0; }
</style>

<style>
.page { display: grid; gap: var(--space-16); max-width: 1100px; padding: var(--space-16); }
/* Ghost buttons have no frame; the design system's default for buttons gives them one. */
.v-btn--variant-text { border-color: transparent; }
/* The field shows the focus itself; a ring around the text inside would be a second frame. */
.v-field input:focus-visible { outline: none; }
/* The drawer cuts off a ring outside of its items. */
.v-navigation-drawer .v-list-item:focus-visible { outline-offset: -2px; }
.v-navigation-drawer .v-list-item:focus-visible::after { opacity: 0; }
.page :is(h1, h2, p), .empty :is(h1, p), .v-dialog :is(h2, p) { margin-block: 0; }
</style>
