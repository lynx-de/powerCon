<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { run } from './api'

const { t } = useI18n()
const version = ref('')
const error = ref('')
onMounted(async () => {
  try { version.value = await run<string>('app.version') } catch (e) { error.value = String(e) }
})
</script>

<template>
  <v-app>
    <v-app-bar>
      <h1 class="text-title-lg name">powerCon</h1>
    </v-app-bar>
    <v-main>
      <div class="empty ru-stagger">
        <p class="text-title">{{ t('empty') }}</p>
        <p v-if="version" class="text-caption text-muted">{{ t('version', { version }) }}</p>
        <v-alert v-if="error" type="error">{{ t('failed', { error }) }}</v-alert>
      </div>
    </v-main>
  </v-app>
</template>

<style scoped>
.name { padding-inline: var(--space-16); }
.empty { display: grid; place-content: center; justify-items: center; gap: var(--space-10); height: 100%; }
</style>
