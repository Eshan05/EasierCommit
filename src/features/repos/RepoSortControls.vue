<script setup lang="ts">
import { Icon } from '@iconify/vue'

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
const sortOrder = (k: SortKey) => ws.sorts.findIndex((s) => s.k === k) + 1

function sortIcon(opt: { k: SortKey; icon: string }): string {
  const sort = activeSort(opt.k)
  if (opt.k === 'name' && sort?.dir === -1) return 'carbon:sorting-z-to-a'
  if (opt.k === 'changes' && sort?.dir === -1) return 'carbon:sort-descending'
  return opt.icon
}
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
      v-for="(opt, i) in SORTS"
      :key="opt.k"
      :title="`${opt.label}  (press ${i + 1})`"
      :aria-pressed="!!activeSort(opt.k)"
      variant="ghost"
      size="xs"
      class="h-6 shrink-0 rounded-none border-0 border-b px-1.5 text-[11px] text-muted-foreground hover:bg-accent hover:text-foreground"
      :class="activeSort(opt.k) ? 'border-primary bg-primary/10 text-foreground' : 'border-transparent'"
      @click="ws.cycleSort(opt.k)"
    >
      <span
        v-if="activeSort(opt.k) && ws.sorts.length > 1"
        class="flex size-3 items-center justify-center rounded-full bg-primary/80 text-[8px] font-semibold text-primary-foreground tabular-nums"
      >
        {{ sortOrder(opt.k) }}
      </span>
      <Icon :icon="sortIcon(opt)" class="size-3.5" aria-hidden="true" />
    </Button>
  </ButtonGroup>
</template>
