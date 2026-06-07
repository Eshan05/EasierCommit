<script setup lang="ts">
import { computed } from 'vue'
import { FolderPlus as LucideFolderPlus } from '@lucide/vue'

import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { useWorkspaceStore } from '@/stores/workspace'
import type { GroupMode, ViewFilter } from '@/features/repos/repoListTypes'

const props = defineProps<{
  filter: string
  viewFilter: ViewFilter
  groupMode: GroupMode
}>()

const emit = defineEmits<{
  'update:filter': [value: string]
  'update:viewFilter': [value: ViewFilter]
  'update:groupMode': [value: GroupMode]
}>()

const ws = useWorkspaceStore()

const viewOptions: { value: ViewFilter; label: string; title: string }[] = [
  { value: 'all', label: 'All', title: 'Show all changed and queued files' },
  { value: 'changed', label: 'Changed', title: 'Show changed files not already in queue' },
  { value: 'selected', label: 'Selected', title: 'Show selected files' },
  { value: 'queued', label: 'Queued', title: 'Show queued files' },
]

const groupValue = computed({
  get: () => props.groupMode,
  set: (value) => emit('update:groupMode', value),
})
</script>

<template>
  <div class="space-y-1.5">
    <div class="flex items-center gap-1.5">
      <input
        :value="filter"
        data-sc-filter
        type="text"
        placeholder="Filter files  ( / )"
        class="min-w-0 flex-1 rounded-md border border-border bg-background px-2 py-1 text-xs outline-none focus-visible:ring-1 focus-visible:ring-ring"
        @input="emit('update:filter', ($event.target as HTMLInputElement).value)"
        @keydown.escape="emit('update:filter', '')"
      />
      <button
        class="flex size-6 shrink-0 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground"
        title="Open folders"
        @click="ws.addFolders()"
      >
        <LucideFolderPlus class="size-3.5" aria-hidden="true" />
      </button>
    </div>
    <div class="flex flex-wrap items-center gap-1">
      <button
        v-for="opt in viewOptions"
        :key="opt.value"
        class="rounded-md border px-1.5 py-0.5 text-tiny transition-colors"
        :class="viewFilter === opt.value
          ? 'border-primary/50 bg-primary/10 text-foreground'
          : 'border-border text-muted-foreground hover:bg-accent hover:text-foreground'"
        :title="opt.title"
        @click="emit('update:viewFilter', opt.value)"
      >
        {{ opt.label }}
      </button>
      <Select
        v-model="groupValue"
        title="Group files"
      >
        <SelectTrigger
          class="ml-auto h-5! w-[92px] rounded-md px-1.5 py-0 text-tiny! text-muted-foreground [&_svg]:size-3"
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent class="min-w-28">
          <SelectItem value="status" class="text-xs">Status</SelectItem>
          <SelectItem value="folder" class="text-xs">Folder</SelectItem>
          <SelectItem value="extension" class="text-xs">Extension</SelectItem>
        </SelectContent>
      </Select>
    </div>
  </div>
</template>
