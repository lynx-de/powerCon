<script setup lang="ts">
// rust-ui number change: every digit rolls like an odometer to its place, and the number lights up once
// when it changes. New digits start at 0, so a number that appears rolls up.
import { computed, nextTick, ref, watch } from 'vue'

const props = withDefaults(defineProps<{ value: number, format?: (n: number) => string }>(), {
  format: (n: number) => n.toLocaleString(document.documentElement.lang || 'de-DE'),
})
const text = computed(() => props.format(props.value))
const root = ref<HTMLElement | null>(null)
const shown = ref('')
const zero = (s: string) => s.replace(/\d/g, '0')
const isDigit = (c: string) => c >= '0' && c <= '9'
const frame = () => new Promise(resolve => requestAnimationFrame(resolve))

watch(text, async (next, prev) => {
  if (zero(shown.value) !== zero(next)) {
    shown.value = zero(next)
    await nextTick()
    await frame()
    if (next !== text.value) return // a newer value took over meanwhile
  }
  shown.value = next
  const el = root.value
  if (prev === undefined || !el) return
  el.classList.remove('ru-flash')
  void el.offsetWidth // restart the animation
  el.classList.add('ru-flash')
}, { immediate: true })
</script>

<template>
  <span ref="root" class="ru-roll">
    <span class="d-sr-only">{{ text }}</span>
    <span aria-hidden="true">
      <template v-for="(c, i) in shown" :key="i">
        <span v-if="isDigit(c)" class="ru-roll__d">
          <span class="ru-roll__s" :style="{ transform: `translateY(${-Number(c) * 10}%)`, transitionDelay: `${i * 55}ms` }"><i v-for="d in 10" :key="d">{{ d - 1 }}</i></span>
        </span>
        <span v-else>{{ c }}</span>
      </template>
    </span>
  </span>
</template>
