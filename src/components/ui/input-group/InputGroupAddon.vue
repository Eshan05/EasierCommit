<script setup lang="ts">
import type { HTMLAttributes } from "vue"
import { inject } from "vue"
import type { InputGroupVariants } from "."
import { cn } from "@/lib/utils"
import { inputGroupAddonVariants } from "."
import { inputGroupContextKey } from "./context"

const props = withDefaults(defineProps<{
  align?: InputGroupVariants["align"]
  class?: HTMLAttributes["class"]
}>(), {
  align: "inline-start",
})

const inputGroup = inject(inputGroupContextKey, null)

function handleInputGroupAddonClick(e: MouseEvent) {
  const target = e.target as HTMLElement | null
  if (target && target.closest("button")) {
    return
  }
  inputGroup?.focusControl()
}
</script>

<template>
  <div
    role="group"
    data-slot="input-group-addon"
    :data-align="props.align"
    :class="cn(inputGroupAddonVariants({ align: props.align }), props.class)"
    @click="handleInputGroupAddonClick"
  >
    <slot />
  </div>
</template>
