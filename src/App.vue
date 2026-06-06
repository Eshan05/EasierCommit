<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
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
import { Icon } from '@iconify/vue'
import type { Component } from 'vue'
import {
  ArrowDownAZ as LucideArrowDownAZ,
  Clock as LucideClock,
  FileType as LucideFileType,
  FolderTree as LucideFolderTree,
  GitBranch as LucideGitBranch,
  GitCompareArrows as LucideGitCompareArrows,
  ListOrdered as LucideListOrdered,
} from '@lucide/vue'
import { Badge } from '@/components/ui/badge'
import { type SortKey } from '@/stores/workspace'

const auth = useAuthStore()
const ws = useWorkspaceStore()

// Quick-sort chips for Source Control (state lives in the workspace store).
const SORTS: { k: SortKey; icon: Component; label: string }[] = [
  { k: 'name', icon: LucideArrowDownAZ, label: 'Name' },
  { k: 'extension', icon: LucideFileType, label: 'Extension' },
  { k: 'nesting', icon: LucideFolderTree, label: 'Folder depth' },
  { k: 'modified', icon: LucideClock, label: 'Last edited' },
  { k: 'loc', icon: LucideListOrdered, label: 'Total lines' },
  { k: 'changes', icon: LucideGitCompareArrows, label: 'Lines changed' },
]
const activeSort = (k: SortKey) => ws.sorts.find((s) => s.k === k)
const sortOrder = (k: SortKey) => ws.sorts.findIndex((s) => s.k === k) + 1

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
      <div v-if="ws.repos.length" class="flex flex-wrap items-center gap-1">
        <span class="mr-0.5 text-[10px] uppercase tracking-wide text-muted-foreground/70">Sort</span>
        <button
          v-for="(opt, i) in SORTS"
          :key="opt.k"
          :title="`${opt.label}  (press ${i + 1})`"
          :aria-pressed="!!activeSort(opt.k)"
          class="flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-[11px] transition-colors"
          :class="activeSort(opt.k)
            ? 'border-primary/50 bg-primary/10 text-foreground'
            : 'border-border text-muted-foreground hover:bg-accent hover:text-foreground'
            "
          @click="ws.cycleSort(opt.k)">
          <span
            v-if="activeSort(opt.k) && ws.sorts.length > 1"
            class="flex size-3 items-center justify-center rounded-full bg-primary/80 text-[8px] font-semibold text-primary-foreground">
            {{ sortOrder(opt.k) }}
          </span>
          <component :is="opt.icon" class="size-3" aria-hidden="true" />
          <span v-if="activeSort(opt.k)" class="text-[9px] leading-none">
            {{ activeSort(opt.k)!.dir === 1 ? '▲' : '▼' }}
          </span>
        </button>
      </div>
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
      <!-- Left: active repo's commit graph, with editor-style tabs -->
      <ResizablePanel :default-size="32" :min-size="22" class="flex min-w-0 flex-col">
        <div
          v-if="ws.repos.length"
          class="no-scrollbar flex shrink-0 items-stretch overflow-x-auto border-b border-border">
          <button
            v-for="r in ws.repos"
            :key="r.path"
            class="flex shrink-0 items-center gap-2 border-r border-border px-3 py-1.5 text-xs transition-colors"
            :class="ws.activeRepoPath === r.path
              ? 'bg-card text-foreground'
              : 'text-muted-foreground hover:bg-accent/50'
              "
            @click="ws.setActive(r.path)">
            <FileIcon name="folder-git" :size="14" />
            <span class="max-w-[160px] truncate">{{ r.name }}</span>
          </button>
        </div>
        <div data-kbd="graph" class="flex min-h-0 flex-1 flex-col p-4">
          <p v-if="!ws.activeRepo" class="text-sm text-muted-foreground"> Open a repository to see its commit graph.
          </p>
          <template v-else>
            <div class="mb-3 flex shrink-0 items-center gap-2">
              <FileIcon name="folder-git" :size="18" />
              <span class="text-sm font-semibold">{{ ws.activeRepo.name }}</span>
              <Badge v-if="ws.activeRepo.info?.currentBranch" variant="outline" class="text-tiny rounded-lg">
                <LucideGitBranch class="size-2.5!" aria-hidden="true" />
                {{ ws.activeRepo.info.currentBranch }}
              </Badge>
            </div>
            <div class="min-h-0 flex-1">
              <CommitGraph
                :key="ws.activeRepo.path"
                :repo="ws.activeRepo.path"
                :remote-url="ws.activeRepo.info?.remoteUrl ?? null" />
            </div>
          </template>
        </div>
      </ResizablePanel>
      <ResizableHandle with-handle />
      <!-- Sidebar: Source Control -->
      <ResizablePanel :default-size="42" :min-size="15" :max-size="55" class="flex flex-col">
        <div class="flex shrink-0 items-center justify-between border-b border-border px-3 py-0.75">
          <span class="text-xs font-semibold text-muted-foreground"> Source Control </span>
          <Button
            variant="secondary"
            size="icon-xs"
            class="hover:bg-accent size-5.5"
            title="Open folders"
            @click="ws.addFolders()">
            <svg viewBox="0 0 16 16" class="h-4 w-4 fill-current" aria-hidden="true">
              <path
                d="M8 2a.75.75 0 01.75.75v4.5h4.5a.75.75 0 010 1.5h-4.5v4.5a.75.75 0 01-1.5 0v-4.5h-4.5a.75.75 0 010-1.5h4.5v-4.5A.75.75 0 018 2z" />
            </svg>
          </Button>
        </div>
        <div data-kbd="sc" class="no-scrollbar min-h-0 flex-1 overflow-y-auto p-2">
          <RepoList />
        </div>
      </ResizablePanel>
      <ResizableHandle with-handle />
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
