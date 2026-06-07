<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  Eye as LucideEye,
  EyeOff as LucideEyeOff,
  FolderPlus as LucideFolderPlus,
} from '@lucide/vue'

import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { registerShortcutTarget } from '@/features/shortcuts/focusRegistry'
import { useWorkspaceStore } from '@/stores/workspace'
import type { GroupMode, ViewFilter } from '@/features/repos/repoListTypes'

const props = defineProps<{
  filter: string
  viewFilter: ViewFilter
  groupMode: GroupMode
  hiddenView: boolean
  hiddenCount: number
}>()

const emit = defineEmits<{
  'update:filter': [value: string]
  'update:viewFilter': [value: ViewFilter]
  'update:groupMode': [value: GroupMode]
  'update:hiddenView': [value: boolean]
}>()

const ws = useWorkspaceStore()
const filterInput = ref<unknown>(null)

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

registerShortcutTarget('sc-filter', () => filterInput.value)
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <div class="flex items-center gap-1.5">
      <Input
        ref="filterInput"
        :model-value="filter"
        data-sc-filter
        type="text"
        placeholder="Filter files  ( / )"
        class="h-6 flex-1 text-xs!"
        @update:model-value="emit('update:filter', String($event))"
        @keydown.escape="emit('update:filter', '')"
      />
      <Button
        size="icon-xs"
        variant="ghost"
        :title="hiddenView ? 'Show visible folders' : `Show hidden folders (${hiddenCount})`"
        :aria-pressed="hiddenView"
        @click="emit('update:hiddenView', !hiddenView)"
      >
        <LucideEye v-if="hiddenView" aria-hidden="true" />
        <LucideEyeOff v-else aria-hidden="true" />
      </Button>
      <Button
        size="icon-xs"
        variant="ghost"
        title="Open folders"
        @click="ws.addFolders()"
      >
        <LucideFolderPlus aria-hidden="true" />
      </Button>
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
          <SelectGroup>
            <SelectItem value="status" class="text-xs">Status</SelectItem>
            <SelectItem value="folder" class="text-xs">Folder</SelectItem>
            <SelectItem value="extension" class="text-xs">Extension</SelectItem>
          </SelectGroup>
        </SelectContent>
      </Select>
    </div>
  </div>
</template>
