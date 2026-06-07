<script setup lang="ts">
import { Icon } from '@iconify/vue'
import { computed } from 'vue'

import { Button } from '@/components/ui/button'
import {
  ButtonGroup,
  ButtonGroupText,
} from '@/components/ui/button-group'
import { type SortKey, useWorkspaceStore } from '@/stores/workspace'

const ws = useWorkspaceStore()

const SORTS: { k: SortKey; icon: string; label: string }[] = [
  { k: 'name', icon: 'carbon:sorting-a-to-z', label: 'Name' },
  { k: 'extension', icon: 'carbon:base-document-set', label: 'Extension' },
  { k: 'nesting', icon: 'carbon:tree-view-alt', label: 'Folder depth' },
  { k: 'modified', icon: 'carbon:time-plot', label: 'Last edited' },
  { k: 'loc', icon: 'ph:list-numbers', label: 'Total lines' },
  { k: 'changes', icon: 'carbon:sort-ascending', label: 'Lines changed' },
]

const activeSort = (k: SortKey) => ws.sorts.find((s) => s.k === k)

function sortIcon(opt: { k: SortKey; icon: string }, dir?: 1 | -1): string {
  const sort = dir === undefined ? activeSort(opt.k) : { dir }
  if (opt.k === 'name' && sort?.dir === -1) return 'carbon:sorting-z-to-a'
  if (opt.k === 'changes' && sort?.dir === -1) return 'carbon:sort-descending'
  return opt.icon
}

function sortBorder(order: number): string {
  if (order === 1) return 'border-b-2 border-emerald-500'
  if (order === 2) return 'border-b-2 border-primary'
  if (order === 3) return 'border-b-2 border-amber-500'
  if (order >= 4) return 'border-b-2 border-fuchsia-500'
  return 'border-transparent'
}

const sortButtons = computed(() =>
  SORTS.map((opt, index) => {
    const sort = activeSort(opt.k)
    const dir = sort?.dir ?? null
    const order = sort ? ws.sorts.findIndex((s) => s.k === opt.k) + 1 : 0
    const directionLabel = dir === 1 ? 'ascending' : dir === -1 ? 'descending' : null

    return {
      key: opt.k,
      label: opt.label,
      icon: sortIcon(opt, dir ?? undefined),
      active: !!sort,
      order,
      borderClass: sort?.dir ? sortBorder(order) : 'border-transparent',
      iconClass: order === 1 ? 'text-emerald-500' : '',
      directionIcon: dir === 1 ? 'carbon:arrow-up' : dir === -1 ? 'carbon:arrow-down' : null,
      directionLabel,
      title: directionLabel
        ? `${opt.label} ${directionLabel}  (press ${index + 1})`
        : `${opt.label}  (press ${index + 1})`,
    }
  }),
)
</script>

<template>
  <ButtonGroup
    v-if="ws.repos.length"
    class="min-w-0 max-w-full overflow-hidden rounded-md border border-border bg-muted/30"
  >
    <ButtonGroupText
      class="h-6 shrink-0 rounded-none border-0 bg-transparent px-2 text-[10px] text-muted-foreground"
    >
      Sort
    </ButtonGroupText>
    <Button
      v-for="button in sortButtons"
      :key="button.key"
      :title="button.title"
      :aria-label="button.title"
      :aria-pressed="button.active"
      variant="ghost"
      size="xs"
      class="h-6 shrink-0 rounded-none border-0 border-b px-1.5 text-[11px] text-muted-foreground hover:bg-accent hover:text-foreground"
      :class="[
        button.borderClass,
      ]"
      @click="ws.cycleSort(button.key)"
    >
      <Icon :icon="button.icon" class="size-3.5" :class="button.iconClass" aria-hidden="true" />
      <span
        v-if="button.directionIcon"
        class="flex size-3 items-center justify-center rounded-sm bg-background/70 text-primary"
      >
        <Icon
          :icon="button.directionIcon"
          class="size-2.5"
          :aria-label="button.directionLabel === 'ascending' ? 'Ascending' : 'Descending'"
        />
      </span>
    </Button>
  </ButtonGroup>
</template>
