<script setup lang="ts">
// The frame of every dialog: a question, the fields, Cancel and the action. It stays open while the core refuses.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { toAppError } from '../api'
import { errorText } from '../format'
import type { AppError } from '../types'

const props = defineProps<{ title: string, action: string, danger?: boolean, submit: () => Promise<unknown> }>()
const isOpen = defineModel<boolean>({ required: true })
const { t } = useI18n()
const form = ref<{ validate: () => Promise<{ valid: boolean, errors: { id: string | number }[] }> } | null>(null)
const error = ref<AppError | null>(null)
const isBusy = ref(false)

async function send () {
  if (isBusy.value) return
  isBusy.value = true
  error.value = null
  try {
    const { valid, errors } = await form.value?.validate() ?? { valid: false, errors: [] }
    if (!valid) { document.getElementById(String(errors[0]?.id))?.focus(); return }
    await props.submit()
    isOpen.value = false
  } catch (e) { error.value = toAppError(e) } finally { isBusy.value = false }
}
</script>

<template>
  <v-dialog v-model="isOpen" :aria-label="title">
    <v-card>
      <v-form ref="form" @submit.prevent="send" @input="error = null">
        <h2 class="text-title-lg">{{ title }}</h2>
        <div class="fields">
          <slot />
          <v-alert v-if="error" type="error" class="ru-swap">{{ errorText(error) }}</v-alert>
        </div>
        <div class="actions">
          <v-btn variant="text" @click="isOpen = false">{{ t('cancel') }}</v-btn>
          <v-btn type="submit" :color="danger ? 'error' : 'primary'" :loading="isBusy">{{ action }}</v-btn>
        </div>
      </v-form>
    </v-card>
  </v-dialog>
</template>

<style scoped>
.fields { display: grid; gap: var(--space-14); margin-block: var(--space-16) var(--space-22); }
.actions { display: flex; justify-content: flex-end; gap: var(--space-10); }
</style>
