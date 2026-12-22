<script setup lang="ts">
// The About window: the installed version and what it and the versions before it brought.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { date } from '../format'
import type { Release } from '../types'

const props = defineProps<{ releases: Release[] }>()
const isOpen = defineModel<boolean>({ required: true })
const { t, te } = useI18n()
const isOlder = ref(false)
watch(isOpen, () => { isOlder.value = false })
const installed = computed(() => props.releases.find(r => r.running))
const older = computed(() => (installed.value ? props.releases.slice(props.releases.indexOf(installed.value) + 1) : props.releases))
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
        <section v-for="r in installed ? [installed] : []" :key="r.version" lang="en">
          <h3 class="text-title" :lang="$i18n.locale">{{ t('about.newIn', { version: r.version }) }} <span v-if="r.date" class="text-caption text-muted">{{ date(r.date) }}</span></h3>
          <template v-for="s in r.sections" :key="s.title">
            <h4 class="text-label" :lang="$i18n.locale">{{ heading(s.title) }}</h4>
            <ul class="text-body text-muted">
              <li v-for="(item, i) in s.items" :key="i"><component :is="p.tag" v-for="(p, j) in parts(item)" :key="j">{{ p.text }}</component></li>
            </ul>
          </template>
        </section>
        <v-btn v-if="installed && older.length" variant="text" :aria-expanded="isOlder" @click="isOlder = !isOlder">{{ t('about.older') }}</v-btn>
        <section v-for="r in isOlder || !installed ? older : []" :key="r.version" lang="en">
          <h3 class="text-title" :lang="$i18n.locale">{{ t('about.newIn', { version: r.version }) }} <span v-if="r.date" class="text-caption text-muted">{{ date(r.date) }}</span></h3>
          <template v-for="s in r.sections" :key="s.title">
            <h4 class="text-label" :lang="$i18n.locale">{{ heading(s.title) }}</h4>
            <ul class="text-body text-muted">
              <li v-for="(item, i) in s.items" :key="i"><component :is="p.tag" v-for="(p, j) in parts(item)" :key="j">{{ p.text }}</component></li>
            </ul>
          </template>
        </section>
      </div>
      <div class="actions"><v-btn variant="text" @click="isOpen = false">{{ t('about.close') }}</v-btn></div>
    </v-card>
  </v-dialog>
</template>

<style scoped>
.about { display: grid; gap: var(--space-12); overflow-y: auto; }
.about :is(h3, h4, ul) { margin-block: 0; }
ul { display: grid; gap: var(--space-8); padding-left: var(--space-16); }
.actions { display: flex; justify-content: flex-end; margin-top: var(--space-16); }
</style>
