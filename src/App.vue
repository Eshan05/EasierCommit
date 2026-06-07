<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useAuthStore } from '@/stores/auth'
import { useWorkspaceStore } from '@/stores/workspace'
import LoginView from '@/features/auth/LoginView.vue'
import Heatmap from '@/features/heatmap/Heatmap.vue'
import RepoList from '@/features/repos/RepoList.vue'
import CommitComposer from '@/features/commit/CommitComposer.vue'
import CommitGraph from '@/features/graph/CommitGraph.vue'
import FileIcon from '@/features/icons/FileIcon.vue'
import { Toaster } from '@/components/ui/sonner'
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from '@/components/ui/resizable'
import { Button } from '@/components/ui/button'
import {
  ButtonGroup,
  ButtonGroupText,
} from '@/components/ui/button-group'
import { Icon } from '@iconify/vue'
import {
  ChevronsUpDown as LucideChevronsUpDown,
  GitBranch as LucideGitBranch,
} from '@lucide/vue'
import { Badge } from '@/components/ui/badge'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { type SortKey } from '@/stores/workspace'

const auth = useAuthStore()
const ws = useWorkspaceStore()
const activeRepoPopoverOpen = ref(false)

// Quick-sort chips for Source Control (state lives in the workspace store).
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

function selectGraphRepo(path: string) {
  ws.setActive(path)
  activeRepoPopoverOpen.value = false
}

// Where Alt+1..4 land inside each region (roving widgets manage the rest).
const ENTRY: Record<string, string> = {
  heatmap: '[data-cell][tabindex="0"], [data-cell]',
  graph: '[data-graph-list]',
  sc: '[data-file-row][tabindex="0"], [data-file-row], [data-repo-trigger]',
  composer: 'textarea, input, button',
}
function focusRegion(name: string) {
  const root = document.querySelector(`[data-kbd="${name}"]`)
  if (!root) return
  const el = root.querySelector<HTMLElement>(ENTRY[name])
  el?.focus()
}

function onKeydown(e: KeyboardEvent) {
  // Alt+R -> open repo picker in graph header.
  if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.key.toLowerCase() === 'r') {
    e.preventDefault()
    activeRepoPopoverOpen.value = true
    return
  }
  // Alt+1..4 → jump to a region.
  if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && ['1', '2', '3', '4'].includes(e.key)) {
    const map: Record<string, string> = { '1': 'heatmap', '2': 'graph', '3': 'sc', '4': 'composer' }
    e.preventDefault()
    focusRegion(map[e.key])
    return
  }
  // Ctrl+1..9 → activate repo N.
  if (e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
    const repo = ws.repos[Number(e.key) - 1]
    if (repo) {
      e.preventDefault()
      ws.setActive(repo.path)
    }
    return
  }
  // "/" → focus the Source Control file filter (unless already typing).
  if (e.key === '/' && !isTyping(e)) {
    const filter = document.querySelector<HTMLElement>('[data-sc-filter]')
    if (filter) {
      e.preventDefault()
      filter.focus()
    }
  }
}

function isTyping(e: KeyboardEvent): boolean {
  const t = e.target as HTMLElement | null
  return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)
}

onMounted(() => {
  auth.init()
  window.addEventListener('keydown', onKeydown)
})
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>
<template>
  <!-- Initial auth check -->
  <div v-if="!auth.ready" class="flex min-h-screen items-center justify-center bg-background">
    <span
      class="h-5 w-5 animate-spin rounded-full border-2 border-muted-foreground border-t-transparent" />
  </div>
  <!-- Signed out -->
  <LoginView v-else-if="!auth.signedIn" />
  <!-- Signed in — VS Code-style workspace -->
  <div v-else class="flex h-screen flex-col bg-background overflow-x-hidden text-foreground">
    <header class="flex shrink-0 items-center justify-between gap-4 border-border px-4 py-2">
      <h1 class="shrink-0 text-sm font-semibold">EasierCommit</h1>
      <!-- Source Control quick-sort chips (always visible; press 1–5 in SC too). -->
      <ButtonGroup v-if="ws.repos.length" class="min-w-0 max-w-full overflow-hidden rounded-md border border-border bg-muted/30">
        <ButtonGroupText class="h-6 shrink-0 rounded-none border-0 bg-transparent px-2 text-[10px] text-muted-foreground">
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
          @click="ws.cycleSort(opt.k)">
          <span
            v-if="activeSort(opt.k) && ws.sorts.length > 1"
            class="flex size-3 items-center justify-center rounded-full bg-primary/80 text-[8px] font-semibold text-primary-foreground tabular-nums">
            {{ sortOrder(opt.k) }}
          </span>
          <Icon :icon="sortIcon(opt)" class="size-3.5" aria-hidden="true" />
        </Button>
      </ButtonGroup>
      <div class="flex shrink-0 items-center gap-3">
        <img
          v-if="auth.user"
          :src="auth.user.avatarUrl"
          :alt="auth.user.login"
          class="size-5 rounded-full" />
        <span class="text-sm text-muted-foreground">{{ auth.user?.login }}</span>
        <Button
          size="xs"
          @click="auth.signOut()">
          <Icon icon="carbon:logout" />
        </Button>
      </div>
    </header>
    <!-- Contributions strip (full width) -->
    <div data-kbd="heatmap"
      class="w-full min-w-0 shrink-0 overflow-hidden border-b border-border px-4 py-3 no-scrollbar!">
      <Heatmap />
    </div>
    <!-- Resizable: Graph │ Source Control │ Composer -->
    <ResizablePanelGroup direction="horizontal" class="min-h-0 flex-1">
      <!-- Left: active repo's commit graph -->
      <ResizablePanel :default-size="32" :min-size="22" class="flex min-w-0 flex-col">
        <div data-kbd="graph" class="flex min-h-0 flex-1 flex-col p-2">
          <p v-if="!ws.activeRepo" class="text-sm text-muted-foreground"> Open a repository to see its commit graph.
          </p>
          <template v-else>
            <Popover v-model:open="activeRepoPopoverOpen">
              <PopoverTrigger as-child>
                <button
                  title="Switch repository (Alt+R)"
                  class="mb-2 mx-auto flex max-w-full shrink-0 items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-accent focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-primary/40">
                  <FileIcon name="folder-git" :size="18" />
                  <span class="min-w-0 truncate text-sm font-semibold">{{ ws.activeRepo.name }}</span>
                  <Badge v-if="ws.activeRepo.info?.currentBranch" variant="outline"
                    class="shrink-0 text-tiny rounded-lg">
                    <LucideGitBranch class="size-2.5!" aria-hidden="true" />
                    {{ ws.activeRepo.info.currentBranch }}
                  </Badge>
                  <LucideChevronsUpDown class="size-3.5 shrink-0 text-muted-foreground" aria-hidden="true" />
                </button>
              </PopoverTrigger>
              <PopoverContent align="center" class="w-72 gap-1">
                <Button
                  size="xs"
                  variant="outline"
                  v-for="(r, i) in ws.repos"
                  :key="r.path"
                  class="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-accent"
                  :class="ws.activeRepoPath === r.path ? 'bg-accent text-foreground' : 'text-muted-foreground'"
                  @click="selectGraphRepo(r.path)">
                  <span class="w-4 shrink-0 text-[10px] tabular-nums text-muted-foreground">{{ i + 1 }}</span>
                  <FileIcon name="folder-git" :size="14" />
                  <span class="min-w-0 flex-1 truncate">{{ r.name }}</span>
                  <Badge v-if="r.info?.currentBranch" variant="outline" class="shrink-0 text-tiny rounded-lg">
                    <LucideGitBranch class="size-2.5!" aria-hidden="true" />
                    {{ r.info.currentBranch }}
                  </Badge>
                </Button>
              </PopoverContent>
            </Popover>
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
      <!-- Sidebar: Source Control -->
      <ResizablePanel :default-size="42" :min-size="15" :max-size="55" class="flex flex-col">
        <div data-kbd="sc" class="no-scrollbar min-h-0 flex-1 overflow-y-auto p-2">
          <RepoList />
        </div>
      </ResizablePanel>
      <ResizableHandle class="w-0" />
      <!-- Right: commit composer -->
      <ResizablePanel :default-size="26" :min-size="18" :max-size="40" class="flex flex-col">
        <div data-kbd="composer" class="no-scrollbar min-h-0 flex-1 overflow-y-auto p-4">
          <CommitComposer />
        </div>
      </ResizablePanel>
    </ResizablePanelGroup>
    <Toaster close-button position="bottom-right" />
  </div>
</template>
