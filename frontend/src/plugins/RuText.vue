<script setup lang="ts">
// rust-ui text change: the old words leave upwards, the new ones come in from below.
defineProps<{ text: string | number }>()
</script>

<template>
  <span class="ru-text"><Transition name="ru-text"><span :key="text">{{ text }}</span></Transition></span>
</template>
