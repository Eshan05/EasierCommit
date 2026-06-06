<script setup lang="ts">
import { computed } from 'vue'
import type { MaterialIcon } from 'vscode-material-icons'
import { fileIconUrl, namedIconUrl } from './icons'

const props = defineProps<{ path?: string; name?: MaterialIcon; size?: number }>()

const url = computed(() =>
  props.name ? namedIconUrl(props.name) : fileIconUrl(props.path ?? ''),
)
const px = computed(() => `${props.size ?? 16}px`)
</script>

<template>
  <img
    :src="url"
    alt=""
    draggable="false"
    class="shrink-0 select-none"
    :style="{ width: px, height: px }"
  />
</template>
