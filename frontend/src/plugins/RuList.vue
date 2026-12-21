<script setup lang="ts">
// rust-ui list motion around TransitionGroup: new items rise in one after another, leaving items fade out
// where they stood (pinned to their box, so a grid does not jump), the others glide to their new place.
// Every child needs a :key.
withDefaults(defineProps<{ tag?: string, variant?: 'rise' | 'slide' | 'pop' }>(), { tag: 'div', variant: 'rise' })

let entering = 0
let reset = 0
function beforeEnter (el: Element) {
  const e = el as HTMLElement
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
  e.style.transitionDelay = `calc(${Math.min(entering++, 14)} * var(--stagger-list))`
  cancelAnimationFrame(reset)
  reset = requestAnimationFrame(() => { entering = 0 })
}
function afterEnter (el: Element) {
  (el as HTMLElement).style.transitionDelay = ''
}
/** Boxes of all items before the first one of an update is pinned: pinning one moves the others. */
let boxes: Map<Element, Record<'left' | 'top' | 'width' | 'height', string>> | null = null
function beforeLeave (el: Element) {
  const e = el as HTMLElement
  if (!boxes) {
    boxes = new Map([...e.parentElement?.children ?? []].map(c => {
      const { offsetLeft, offsetTop, offsetWidth, offsetHeight } = c as HTMLElement
      return [c, { left: `${offsetLeft}px`, top: `${offsetTop}px`, width: `${offsetWidth}px`, height: `${offsetHeight}px` }]
    }))
    queueMicrotask(() => { boxes = null })
  }
  Object.assign(e.style, boxes.get(e), { transitionDelay: '' })
}
function leaveCancelled (el: Element) {
  Object.assign((el as HTMLElement).style, { left: '', top: '', width: '', height: '' })
}
</script>

<template>
  <TransitionGroup
    :tag="tag" name="ru-list" :class="['ru-list', `ru-list--${variant}`]"
    @before-enter="beforeEnter" @after-enter="afterEnter" @enter-cancelled="afterEnter" @before-leave="beforeLeave" @leave-cancelled="leaveCancelled"
  >
    <slot />
  </TransitionGroup>
</template>
