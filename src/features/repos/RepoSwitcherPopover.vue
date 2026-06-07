<script setup lang="ts">
import {
  ChevronsUpDown as LucideChevronsUpDown,
  GitBranch as LucideGitBranch,
} from '@lucide/vue'

import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import FileIcon from '@/features/icons/FileIcon.vue'
import { useWorkspaceStore } from '@/stores/workspace'

defineProps<{ open: boolean }>()

const emit = defineEmits<{
  'update:open': [open: boolean]
}>()

const ws = useWorkspaceStore()

function selectRepo(path: string) {
  ws.setActive(path)
  emit('update:open', false)
}
</script>

<template>
  <Popover
    :open="open"
    @update:open="emit('update:open', $event)"
  >
    <PopoverTrigger as-child>
      <button
        title="Switch repository (Alt+R)"
        class="mb-2 mx-auto flex max-w-full shrink-0 items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-accent focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-primary/40"
      >
        <FileIcon name="folder-git" :size="18" />
        <span class="min-w-0 truncate text-sm font-semibold">{{ ws.activeRepo?.name }}</span>
        <Badge
          v-if="ws.activeRepo?.info?.currentBranch"
          variant="outline"
          class="shrink-0 text-tiny rounded-lg"
        >
          <LucideGitBranch class="size-2.5!" aria-hidden="true" />
          {{ ws.activeRepo.info.currentBranch }}
        </Badge>
        <LucideChevronsUpDown class="size-3.5 shrink-0 text-muted-foreground" aria-hidden="true" />
      </button>
    </PopoverTrigger>
    <PopoverContent align="center" class="w-72 gap-1">
      <Button
        v-for="(r, i) in ws.repos"
        :key="r.path"
        size="xs"
        variant="outline"
        class="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-accent"
        :class="ws.activeRepoPath === r.path ? 'bg-accent text-foreground' : 'text-muted-foreground'"
        @click="selectRepo(r.path)"
      >
        <span class="w-4 shrink-0 text-[10px] tabular-nums text-muted-foreground">{{ i + 1 }}</span>
        <FileIcon name="folder-git" :size="14" />
        <span class="min-w-0 flex-1 truncate">{{ r.name }}</span>
        <Badge
          v-if="r.info?.currentBranch"
          variant="outline"
          class="shrink-0 text-tiny rounded-lg"
        >
          <LucideGitBranch class="size-2.5!" aria-hidden="true" />
          {{ r.info.currentBranch }}
        </Badge>
      </Button>
    </PopoverContent>
  </Popover>
</template>
