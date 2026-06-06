<script setup lang="ts">
import { cn } from "@/lib/utils";
import { TreeItem, type TreeItemProps } from "reka-ui";
import type { HTMLAttributes } from "vue";

const props = defineProps<
  TreeItemProps<Record<string, any>> & { hasChildren?: boolean; class?: HTMLAttributes["class"] }
>();
</script>

<template>
  <TreeItem
    :class="
      cn(
        'z-10 ps-(--tree-padding) outline-hidden select-none not-last:pb-0.5 focus:z-20 data-[disabled]:pointer-events-none data-[disabled]:opacity-50',
        props.class,
      )
    "
    :style="{
      '--tree-padding': `calc(${props.level - 1} * var(--tree-indent))`,
    }"
    :data-folder="props.hasChildren ?? false"
    :value="props.value"
    :level="props.level"
    :as="props.as"
    :as-child="props.asChild"
    v-slot="slotProps"
  >
    <slot v-bind="slotProps" />
  </TreeItem>
</template>
