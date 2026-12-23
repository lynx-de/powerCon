<script setup lang="ts">
// The last entries of the menu: the installed version, and what the update is doing. A click opens the dialog.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiDownload, mdiInformationOutline } from '@mdi/js'
import type { Store } from '../store'

const props = defineProps<{ store: Store, version: string }>()
const emit = defineEmits<{ open: [] }>()
const { t } = useI18n()
const s = props.store.s
const offered = computed(() => s.update.state === 'found' && !s.update.blocked)
const title = computed(() => {
  if (offered.value) return t('update.install', { version: s.update.release?.version })
  if (['installing', 'installed', 'failed'].includes(s.update.state)) return t(`update.${s.update.state}`)
  return t('version', { version: props.version })
})
const isBusy = computed(() => s.update.state === 'searching' || s.update.state === 'installing')
function click () {
  if (offered.value) void props.store.installUpdate()
  emit('open')
}
</script>

<template>
  <v-list-item v-if="offered || ['installing', 'installed', 'failed'].includes(s.update.state)" :prepend-icon="mdiInformationOutline" :title="t('version', { version })" @click="emit('open')" />
  <v-list-item class="update" :class="{ 'text-accent': offered }" :prepend-icon="offered ? mdiDownload : mdiInformationOutline" :title="title" :aria-busy="isBusy" @click="click">
    <template v-if="isBusy" #append><v-progress-circular indeterminate size="16" width="2" aria-hidden="true" /></template>
  </v-list-item>
</template>

<style scoped>
/* "Update wird installiert…" does not fit on one line beside the spinner. */
.update :deep(.v-list-item-title) { white-space: normal; }
</style>
