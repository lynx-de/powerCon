<script setup lang="ts">
// The About window: the installed version and what it and the versions before it brought.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { date, errorText } from '../format'
import type { Store } from '../store'

const props = defineProps<{ store: Store }>()
const s = props.store.s
const update = computed(() => s.update)
/** The release to tell about, newer than the installed one. */
const found = computed(() => (['found', 'installing', 'failed'].includes(update.value.state) ? update.value.release : null))
const isOpen = defineModel<boolean>({ required: true })
const { t, te } = useI18n()
const isOlder = ref(false)
watch(isOpen, () => { isOlder.value = false })
const installed = computed(() => s.releases.find(r => r.running))
const older = computed(() => (installed.value ? s.releases.slice(s.releases.indexOf(installed.value) + 1) : s.releases))
const above = computed(() => [...(found.value ? [{ ...found.value, date: '' }] : []), ...(installed.value ? [installed.value] : [])])
const below = computed(() => (isOlder.value || !installed.value ? older.value : []))
const heading = (title: string) => (te(`about.sections.${title}`) ? t(`about.sections.${title}`) : title)
/** `**bold**` and `` `code` `` become elements; everything else stays text. */
const parts = (item: string) => item.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((p, i) => (
  i % 2 === 0 ? { tag: 'span', text: p } : p.startsWith('*') ? { tag: 'strong', text: p.slice(2, -2) } : { tag: 'code', text: p.slice(1, -1) }
))
</script>

<template>
  <v-dialog v-model="isOpen" scrollable max-width="640" aria-label="powerCon">
    <v-card>
      <div class="about">
        <h2 class="text-title-lg">powerCon</h2>
        <p v-if="installed" class="text-body">{{ t('about.installed', { version: installed.version }) }}</p>
        <section v-for="r in above" :key="r.version" lang="en">
          <h3 class="text-title" :lang="$i18n.locale">{{ t('about.newIn', { version: r.version }) }} <span v-if="r.date" class="text-caption text-muted">{{ date(r.date) }}</span></h3>
          <template v-for="section in r.sections" :key="section.title">
            <h4 class="text-label" :lang="$i18n.locale">{{ heading(section.title) }}</h4>
            <ul class="text-body text-muted">
              <li v-for="(item, i) in section.items" :key="i"><component :is="p.tag" v-for="(p, j) in parts(item)" :key="j">{{ p.text }}</component></li>
            </ul>
          </template>
        </section>
        <v-btn v-if="installed && older.length" variant="text" :aria-expanded="isOlder" @click="isOlder = !isOlder">{{ t('about.older') }}</v-btn>
        <section v-for="r in below" :key="r.version" lang="en">
          <h3 class="text-title" :lang="$i18n.locale">{{ t('about.newIn', { version: r.version }) }} <span v-if="r.date" class="text-caption text-muted">{{ date(r.date) }}</span></h3>
          <template v-for="section in r.sections" :key="section.title">
            <h4 class="text-label" :lang="$i18n.locale">{{ heading(section.title) }}</h4>
            <ul class="text-body text-muted">
              <li v-for="(item, i) in section.items" :key="i"><component :is="p.tag" v-for="(p, j) in parts(item)" :key="j">{{ p.text }}</component></li>
            </ul>
          </template>
        </section>
      </div>
      <div class="status text-body" role="status">
        <template v-if="update.state === 'installing'">
          <v-progress-linear :model-value="update.percent ?? 0" :indeterminate="update.percent === null" :aria-label="t('update.installing')" />
          <p>{{ update.percent === null ? t('update.installing') : t('update.downloading', { percent: update.percent }) }}</p>
        </template>
        <p v-else-if="update.state === 'installed'">{{ t('update.restart', { version: update.release?.version }) }}</p>
        <p v-else-if="update.state === 'current'">{{ t('update.current') }}</p>
        <p v-if="s.searchError">{{ errorText(s.searchError) }}</p>
        <p v-if="update.state === 'failed' && update.error">{{ errorText(update.error) }}</p>
        <p v-if="update.state === 'found' && update.blocked">{{ errorText(update.blocked) }}</p>
        <p v-if="found && (update.blocked || update.state === 'failed')" class="by-hand">{{ t('update.byHand') }} <span>{{ found.page }}</span></p>
      </div>
      <div class="actions">
        <v-btn variant="text" @click="isOpen = false">{{ t('about.close') }}</v-btn>
        <v-btn v-if="update.state === 'failed'" color="accent" @click="store.installUpdate()">{{ t('update.retry') }}</v-btn>
        <v-btn v-else-if="update.state === 'found' && !update.blocked" color="accent" @click="store.installUpdate()">{{ t('update.install', { version: update.release?.version }) }}</v-btn>
        <v-btn v-else-if="['idle', 'current', 'searching', 'found'].includes(update.state)" variant="outlined" :loading="update.state === 'searching'" @click="store.searchUpdate(true)">{{ t('update.search') }}</v-btn>
      </div>
    </v-card>
  </v-dialog>
</template>

<style scoped>
.about { display: grid; gap: var(--space-12); overflow-y: auto; }
.about :is(h3, h4, ul) { margin-block: 0; }
ul { display: grid; gap: var(--space-8); padding-left: var(--space-16); }
.actions { display: flex; justify-content: flex-end; gap: var(--space-8); margin-top: var(--space-16); }
.status { display: grid; gap: var(--space-8); margin-top: var(--space-12); }
.by-hand span { user-select: text; overflow-wrap: anywhere; }
</style>
