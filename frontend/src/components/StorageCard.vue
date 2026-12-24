<script setup lang="ts">
// Where the data is: the local file or a database server. The password goes to the keychain, never back here.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { run, toAppError } from '../api'
import { errorText } from '../format'
import type { Store } from '../store'
import type { AppError, Server } from '../types'

const props = defineProps<{ store: Store }>()
const { t } = useI18n()
const s = props.store.s
const kind = ref<'local' | Server['kind']>('local')
const host = ref('')
const port = ref('')
const database = ref('')
const user = ref('')
const password = ref('')
const tls = ref<Server['tls']>('verify')
const busy = ref(false)
const error = ref<AppError | null>(null)
const checked = ref(false)
const form = ref<{ validate: () => Promise<{ valid: boolean }> } | null>(null)

function fill (server: Server | null) {
  kind.value = server?.kind ?? 'local'
  host.value = server?.host ?? ''
  port.value = server?.port?.toString() ?? ''
  database.value = server?.database ?? ''
  user.value = server?.user ?? ''
  tls.value = server?.tls ?? 'verify'
  password.value = ''
}
// Settings may be opened while a change is on its way or after it failed: then they show where it was to go.
fill((s.switching ?? s.storageFailure ?? s.settings).server)
// The password typed for it is gone, so an answer now could not connect; the button asks again.
if (s.storageFailure?.error.code === 'local_data') s.storageFailure = null
watch(() => JSON.stringify(s.settings.server), () => fill(s.settings.server))
watch([kind, host, port, database, user, password, tls], () => { checked.value = false; error.value = null; s.storageFailure = null })
const failure = computed(() => error.value ?? s.storageFailure?.error)
/** The server is empty and this computer has data: a question, not an error. */
const question = computed(() => (failure.value?.code === 'local_data' ? failure.value : null))
const shown = computed(() => (question.value ? null : failure.value))
const usualPort = computed(() => (kind.value === 'postgres' ? 5432 : 3306))
const required = (v: string) => !!v?.trim() || t('required')
const portRule = (v: string) => !v.trim() || (/^\d+$/.test(v.trim()) && Number(v) >= 1 && Number(v) <= 65535) || t('storage.portInvalid')

function params () {
  if (kind.value === 'local') return { server: null }
  const server: Server = { kind: kind.value, host: host.value.trim(), port: port.value.trim() ? Number(port.value) : null, database: database.value.trim(), user: user.value.trim(), tls: tls.value }
  return password.value ? { server, password: password.value } : { server }
}

/** Runs `step` when the form is valid; shows its error. */
async function attempt (step: () => Promise<void>) {
  if (kind.value !== 'local' && !(await form.value?.validate())?.valid) return
  busy.value = true
  error.value = null
  s.storageFailure = null
  try { await step() } catch (e) { error.value = toAppError(e) } finally { busy.value = false }
}
const check = () => attempt(async () => { await run('storage.check', params()); checked.value = true })
const use = (local?: 'copy' | 'leave') => attempt(async () => {
  if (!await props.store.changeStorage({ ...params(), local })) return
  password.value = ''
  props.store.toast(t(local === 'copy' ? 'storage.copied' : 'storage.used'))
})
</script>

<template>
  <v-card class="pa-4">
    <h2 class="text-title">{{ t('storage.title') }}</h2>
    <v-btn-toggle v-model="kind" mandatory :aria-label="t('storage.title')" class="toggle">
      <v-btn value="local">{{ t('storage.local') }}</v-btn>
      <v-btn value="postgres">{{ t('storage.postgres') }}</v-btn>
      <v-btn value="mysql">{{ t('storage.mysql') }}</v-btn>
    </v-btn-toggle>
    <v-form v-if="kind !== 'local'" ref="form" class="fields" @submit.prevent="check">
      <div class="row">
        <v-text-field v-model="host" :label="t('storage.host')" autocomplete="off" spellcheck="false" :rules="[required]" validate-on="blur" hide-details="auto" />
        <v-text-field v-model="port" :label="t('storage.port')" :placeholder="String(usualPort)" inputmode="numeric" autocomplete="off" :rules="[portRule]" validate-on="blur" hide-details="auto" class="port" />
      </div>
      <v-text-field v-model="database" :label="t('storage.database')" :hint="t('storage.databaseHint')" autocomplete="off" spellcheck="false" :rules="[required]" validate-on="blur" hide-details="auto" />
      <v-text-field v-model="user" :label="t('storage.user')" autocomplete="off" spellcheck="false" :rules="[required]" validate-on="blur" hide-details="auto" />
      <v-text-field v-model="password" :label="t('storage.password')" :hint="t('storage.passwordHint')" persistent-hint type="password" autocomplete="new-password" hide-details="auto" />
      <v-radio-group v-model="tls" :label="t('storage.tls')" hide-details>
        <v-radio value="verify" :label="t('storage.verify')" />
        <v-radio value="unchecked" :label="t('storage.unchecked')" />
        <v-radio value="off" :label="t('storage.off')" />
      </v-radio-group>
      <v-alert v-if="tls !== 'verify'" type="warning" density="compact">{{ t(tls === 'off' ? 'storage.offWarning' : 'storage.uncheckedWarning') }}</v-alert>
    </v-form>
    <p class="text-caption text-muted note">{{ t('storage.note') }}</p>
    <v-alert v-if="shown" type="error" class="note">{{ errorText(shown) }}</v-alert>
    <v-alert v-else-if="checked" type="success" class="note">{{ t('storage.checked') }}</v-alert>
    <div class="actions">
      <v-btn v-if="kind !== 'local'" variant="outlined" :loading="busy || !!s.switching" @click="check">{{ t('storage.check') }}</v-btn>
      <v-btn color="accent" :loading="busy || !!s.switching" :disabled="s.saving" @click="use()">{{ t('storage.use') }}</v-btn>
    </div>
    <v-dialog :model-value="!!question" :aria-label="t('storage.takeTitle')" @update:model-value="s.storageFailure = null">
      <v-card v-if="question">
        <h2 class="text-title-lg">{{ t('storage.takeTitle') }}</h2>
        <p class="note">{{ errorText(question) }}</p>
        <p class="note">{{ t('storage.takeNote') }}</p>
        <div class="actions end">
          <v-btn variant="text" @click="s.storageFailure = null">{{ t('cancel') }}</v-btn>
          <v-btn variant="outlined" @click="use('leave')">{{ t('storage.leave') }}</v-btn>
          <v-btn color="primary" @click="use('copy')">{{ t('storage.copy') }}</v-btn>
        </div>
      </v-card>
    </v-dialog>
  </v-card>
</template>

<style scoped>
.toggle, .note, .fields { margin-top: var(--space-12); }
.fields { display: grid; gap: var(--space-12); max-width: 560px; }
.row { display: flex; gap: var(--space-12); }
.port { flex: 0 0 140px; }
.actions { display: flex; gap: var(--space-12); margin-top: var(--space-16); }
.end { flex-wrap: wrap; justify-content: flex-end; }
</style>
