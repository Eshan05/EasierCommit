<script setup lang="ts">
import { Icon } from '@iconify/vue'
import CommitComposer from '@/features/commit/CommitComposer.vue'
import CommitGraph from '@/features/graph/CommitGraph.vue'
import Heatmap from '@/features/heatmap/Heatmap.vue'
import RepoList from '@/features/repos/RepoList.vue'
import RepoSwitcherPopover from '@/features/repos/RepoSwitcherPopover.vue'
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from '@/components/ui/resizable'
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from '@/components/ui/empty'
import { useWorkspaceStore } from '@/stores/workspace'

defineProps<{ repoPickerOpen: boolean }>()

const emit = defineEmits<{
  'update:repoPickerOpen': [open: boolean]
}>()

const ws = useWorkspaceStore()
</script>
<template>
  <div
    data-kbd="heatmap"
    class="w-full min-w-0 shrink-0 overflow-hidden border-b border-border px-4 py-3 no-scrollbar!">
    <Heatmap />
  </div>
  <ResizablePanelGroup direction="horizontal" class="min-h-0 flex-1">
    <ResizablePanel :default-size="32" :min-size="22" class="flex min-w-0 flex-col">
      <div data-kbd="graph" class="flex min-h-0 flex-1 flex-col p-2">
        <Empty v-if="!ws.activeRepo" class="min-h-64 border border-border/70 bg-muted/20">
          <EmptyMedia variant="icon">
            <Icon icon="carbon:branch" aria-hidden="true" />
          </EmptyMedia>
          <EmptyHeader>
            <EmptyTitle>No graph selected</EmptyTitle>
            <EmptyDescription>
              Open a repository from source control to inspect its commit history.
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
        <template v-else>
          <RepoSwitcherPopover
            :open="repoPickerOpen"
            @update:open="emit('update:repoPickerOpen', $event)" />
          <div class="min-h-0 flex-1">
            <CommitGraph
              :key="ws.activeRepo.path"
              :repo="ws.activeRepo.path"
              :remote-url="ws.activeRepo.info?.remoteUrl ?? null" />
          </div>
        </template>
      </div>
    </ResizablePanel>
    <ResizableHandle class="w-0" />
    <ResizablePanel :default-size="42" :min-size="15" :max-size="55" class="flex flex-col">
      <div data-kbd="sc" class="no-scrollbar min-h-0 flex-1 overflow-y-auto p-2">
        <RepoList />
      </div>
    </ResizablePanel>
    <ResizableHandle class="w-0" />
    <ResizablePanel :default-size="26" :min-size="22" :max-size="40" class="flex flex-col">
      <div data-kbd="composer" class="no-scrollbar min-h-0 flex-1 overflow-y-auto p-4">
        <CommitComposer />
      </div>
    </ResizablePanel>
  </ResizablePanelGroup>
</template>
