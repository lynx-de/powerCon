<script setup lang="ts">
// The language, and the look where the system does not decide it.
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { run } from '../api'
import { errorText } from '../format'
import { offered } from '../look'
import StorageCard from '../components/StorageCard.vue'
import type { Store } from '../store'
import type { Settings } from '../types'

const props = defineProps<{ store: Store }>()
const { t } = useI18n()
const s = props.store.s
const can = computed(() => offered(s.system))
const dark = computed(() => (s.settings.dark === null ? 'system' : s.settings.dark ? 'dark' : 'light'))
const setLanguage = (v: string) => props.store.changeSettings({ language: v === 'system' ? null : v as Settings['language'] })
const setAccent = (v: Settings['accent']) => props.store.changeSettings({ accent: v })
const setDark = (v: string) => props.store.changeSettings({ dark: v === 'system' ? null : v === 'dark' })
const version = ref('')
onMounted(async () => { version.value = await run<string>('app.version').catch(() => '') })
</script>

<template>
  <div class="page ru-stagger">
    <h1 class="text-title-lg">{{ t('settings.title') }}</h1>
    <v-alert v-if="s.settingsError" type="error">{{ errorText(s.settingsError) }}</v-alert>
    <v-card class="pa-4">
      <h2 class="text-title">{{ t('settings.language') }}</h2>
      <v-btn-toggle :model-value="s.settings.language ?? 'system'" mandatory :aria-label="t('settings.language')" class="toggle" @update:model-value="setLanguage">
        <v-btn value="system">{{ t('settings.system') }}</v-btn>
        <v-btn value="de" lang="de">{{ t('settings.de') }}</v-btn>
        <v-btn value="en" lang="en">{{ t('settings.en') }}</v-btn>
      </v-btn-toggle>
    </v-card>
    <v-card class="pa-4">
      <h2 class="text-title">{{ t('settings.look') }}</h2>
      <div v-if="can.accent" class="choice">
        <span class="text-label">{{ t('settings.accent') }}</span>
        <v-btn-toggle :model-value="s.settings.accent ?? 'blue'" mandatory :aria-label="t('settings.accent')" @update:model-value="setAccent">
          <v-btn value="blue">{{ t('settings.blue') }}</v-btn>
          <v-btn value="orange">{{ t('settings.orange') }}</v-btn>
        </v-btn-toggle>
      </div>
      <div v-if="can.dark" class="choice">
        <span class="text-label">{{ t('settings.dark') }}</span>
        <v-btn-toggle :model-value="dark" mandatory :aria-label="t('settings.dark')" @update:model-value="setDark">
          <v-btn value="system">{{ t('settings.system') }}</v-btn>
          <v-btn value="light">{{ t('settings.light') }}</v-btn>
          <v-btn value="dark">{{ t('settings.darkOn') }}</v-btn>
        </v-btn-toggle>
      </div>
      <p class="text-caption text-muted note">{{ t(can.accent || can.dark ? 'settings.partly' : 'settings.fromSystem') }}</p>
    </v-card>
    <StorageCard :store="store" />
    <p v-if="version" class="text-caption text-muted">{{ t('version', { version }) }}</p>
  </div>
</template>

<style scoped>
.toggle, .note { margin-top: var(--space-12); }
.choice { display: flex; align-items: center; gap: var(--space-16); margin-top: var(--space-12); }
.choice > span { min-width: 140px; }
</style>
