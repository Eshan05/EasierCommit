<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import {
  HoverCardContent,
  HoverCardPortal,
  HoverCardRoot,
  HoverCardTrigger,
} from 'reka-ui'
import { toast } from 'vue-sonner'
import { useWorkspaceStore } from '@/stores/workspace'
import { useAuthStore } from '@/stores/auth'
import { useQueueStore, type QueueFile } from '@/stores/queue'
import { SORT_KEYS, type SortKey, type WorkspaceRepo } from '@/stores/workspace'
import type { ChangeEntry } from '@/types/git'
import FileIcon from '@/features/icons/FileIcon.vue'
import RepoListToolbar from '@/features/repos/RepoListToolbar.vue'
import RepoWarnings from '@/features/repos/RepoWarnings.vue'
import type { GroupMode, ViewFilter } from '@/features/repos/repoListTypes'
import {
  Copy as LucideCopy,
  Eye as LucideEye,
  EyeOff as LucideEyeOff,
  ExternalLink as LucideExternalLink,
  FolderOpen as LucideFolderOpen,
  GitBranch as LucideGitBranch,
  Minus as LucideMinus,
  Plus as LucidePlus,
  RefreshCw as LucideRefreshCw,
  Trash2 as LucideTrash2,
  X as LucideX,
} from '@lucide/vue'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Checkbox } from '@/components/ui/checkbox'
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from '@/components/ui/empty'
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from '@/components/ui/collapsible'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import { registerShortcutTarget } from '@/features/shortcuts/focusRegistry'
import { openNativePath, revealNativePath, stageChange, unstageChange } from '@/lib/tauri'

const ws = useWorkspaceStore()
const auth = useAuthStore()
const queue = useQueueStore()

const filter = ref('')
const viewFilter = ref<ViewFilter>('all')
const groupMode = ref<GroupMode>('status')
const hiddenView = ref(false)

const matchesFilter = (ch: ChangeEntry) =>
  !filter.value || ch.path.toLowerCase().includes(filter.value.toLowerCase())

function extOf(path: string): string {
  const name = path.replace(/\\/g, '/').split('/').pop() ?? ''
  const i = name.lastIndexOf('.')
  return i > 0 ? name.slice(i + 1).toLowerCase() : ''
}

const depth = (p: string) => (p.replace(/\\/g, '/').match(/\//g) ?? []).length
function metricVal(c: ChangeEntry, k: SortKey): number {
  switch (k) {
    case 'nesting':
      return depth(c.path)
    case 'modified':
      return c.mtimeMs ?? 0
    case 'loc':
      return c.loc ?? 0
    case 'changes':
      return (c.additions ?? 0) + (c.deletions ?? 0)
    default:
      return 0
  }
}
function compareBy(a: ChangeEntry, b: ChangeEntry): number {
  for (const s of ws.sorts) {
    let r: number
    if (s.k === 'name') r = compareByName(a, b)
    else if (s.k === 'extension')
      r = extOf(a.path).localeCompare(extOf(b.path)) || compareByName(a, b)
    else r = metricVal(a, s.k) - metricVal(b, s.k)
    if (r !== 0) return r * s.dir
  }
  return compareByName(a, b)
}

const rowMetricKey = computed<SortKey | null>(
  () => ws.sorts.find((s) => s.k === 'modified' || s.k === 'loc' || s.k === 'changes')?.k ?? null,
)

function onSortShortcut(e: KeyboardEvent) {
  if (e.ctrlKey || e.altKey || e.metaKey) return
  const t = e.target as HTMLElement | null
  if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT')) return
  const i = e.key >= '1' && e.key <= '9' ? Number(e.key) - 1 : -1
  if (i < 0 || i >= SORT_KEYS.length) return
  e.preventDefault()
  ws.cycleSort(SORT_KEYS[i])
}

function relTime(ms: number): string {
  const diff = Date.now() - ms
  const m = 60_000, h = 3_600_000, d = 86_400_000
  if (diff < h) return `${Math.max(1, Math.floor(diff / m))}m`
  if (diff < d) return `${Math.floor(diff / h)}h`
  if (diff < d * 30) return `${Math.floor(diff / d)}d`
  if (diff < d * 365) return `${Math.floor(diff / (d * 30))}mo`
  return `${Math.floor(diff / (d * 365))}y`
}
const dfAbs = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' })
const absTime = (ms: number) => dfAbs.format(new Date(ms))

const fileKey = (repoPath: string, path: string) => `${repoPath}\n${path}`
const focusedKey = ref<string | null>(null)
const stagingKeys = ref(new Set<string>())
let anchorKey: string | null = null
let shiftKeys = new Set<string>()
const rowElements = new Map<string, HTMLElement>()
const repoTriggerElements = new Map<string, HTMLElement>()

function setElementRef(elements: Map<string, HTMLElement>, key: string, el: unknown) {
  if (el instanceof HTMLElement) elements.set(key, el)
  else elements.delete(key)
}

function visibleRowKeys(): string[] {
  return repoViews.value.flatMap((view) => view.groups.flatMap((group) => group.items.map((row) => row.key)))
}

function focusRowKey(key: string) {
  focusedKey.value = key
  nextTick(() => rowElements.get(key)?.focus())
}

registerShortcutTarget('sc', () => {
  if (focusedKey.value) {
    const focused = rowElements.get(focusedKey.value)
    if (focused) return focused
  }

  const firstRowKey = visibleRowKeys()[0]
  if (firstRowKey) return rowElements.get(firstRowKey) ?? null

  return repoTriggerElements.values().next().value ?? null
})

function isSelected(repoPath: string, path: string): boolean {
  const repo = ws.repos.find((r) => r.path === repoPath)
  return !!repo && repo.selected.includes(path)
}

const queuedFileKeys = computed(() => {
  const keys = new Set<string>()
  for (const item of queue.items) {
    for (const repo of item.repos) {
      for (const file of repo.files) keys.add(fileKey(repo.path, file.path))
    }
  }
  return keys
})
const isQueued = (repoPath: string, path: string) => queuedFileKeys.value.has(fileKey(repoPath, path))
const queuedEntries = (repoPath: string, path: string) => queue.queuedForFile(repoPath, path)

function queueFileChanged(current: ChangeEntry, file: QueueFile): boolean {
  return (
    current.mtimeMs !== file.mtimeMs ||
    current.additions !== file.additions ||
    current.deletions !== file.deletions ||
    current.indexStatus !== file.indexStatus ||
    current.worktreeStatus !== file.worktreeStatus
  )
}
function applyShiftRange(aKey: string, bKey: string) {
  const rows = visibleRowKeys()
  let ia = rows.indexOf(aKey)
  let ib = rows.indexOf(bKey)
  if (ia < 0 || ib < 0) return
  if (ia > ib) [ia, ib] = [ib, ia]

  const inRange = new Set<string>()
  for (let i = ia; i <= ib; i++) {
    const row = fileRowsByKey.value.get(rows[i])
    if (!row || row.queued) continue
    inRange.add(row.key)
    if (!row.selected) ws.toggleFile(row.repo.path, row.ch.path)
  }
  for (const key of shiftKeys) {
    if (inRange.has(key)) continue
    const i = key.indexOf('\n')
    const repoPath = key.slice(0, i)
    const path = key.slice(i + 1)
    if (isSelected(repoPath, path)) ws.toggleFile(repoPath, path)
  }
  shiftKeys = inRange
}

function startGesture(key: string) {
  anchorKey = key
  shiftKeys = new Set()
}

function onFileClick(row: FileRowView) {
  if (row.queued) return
  focusedKey.value = row.key
  startGesture(row.key)
  ws.toggleFile(row.repo.path, row.ch.path)
}

function onFileKey(e: KeyboardEvent, row: FileRowView) {
  if (e.key === ' ' || e.key === 'Enter') {
    e.preventDefault()
    if (row.queued) return
    ws.toggleFile(row.repo.path, row.ch.path)
    return
  }
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
  e.preventDefault()
  const rows = visibleRowKeys()
  const idx = rows.indexOf(row.key)
  if (idx < 0) return
  const next = e.key === 'ArrowDown' ? Math.min(rows.length - 1, idx + 1) : Math.max(0, idx - 1)
  const targetKey = rows[next]
  if (e.shiftKey) {
    if (!anchorKey) startGesture(row.key)
    applyShiftRange(anchorKey!, targetKey)
  } else {
    startGesture(targetKey)
  }
  focusRowKey(targetKey)
}

function emailMismatch(repo: WorkspaceRepo): boolean {
  const emails = auth.user?.verifiedEmails ?? []
  const email = repo.info?.userEmail
  return !!email && emails.length > 0 && !emails.includes(email)
}

function splitPath(p: string): { name: string; dir: string } {
  const norm = p.replace(/\\/g, '/')
  const i = norm.lastIndexOf('/')
  return i === -1 ? { name: norm, dir: '' } : { name: norm.slice(i + 1), dir: norm.slice(0, i) }
}

function compareByName(a: ChangeEntry, b: ChangeEntry): number {
  const left = splitPath(a.path)
  const right = splitPath(b.path)
  return (
    left.name.localeCompare(right.name, undefined, { sensitivity: 'base' }) ||
    left.dir.localeCompare(right.dir, undefined, { sensitivity: 'base' }) ||
    a.path.localeCompare(b.path, undefined, { sensitivity: 'base' })
  )
}

function statusBadge(ch: ChangeEntry): { letter: string; class: string; title: string } {
  if (ch.untracked) return { letter: 'U', class: 'text-[#73c991]', title: 'Untracked' }
  const s = ch.staged ? ch.indexStatus : ch.worktreeStatus
  switch (s) {
    case 'A':
      return { letter: 'A', class: 'text-[#73c991]', title: 'Added' }
    case 'D':
      return { letter: 'D', class: 'text-[#c74e39]', title: 'Deleted' }
    case 'R':
      return { letter: 'R', class: 'text-[#6cb6ff]', title: 'Renamed' }
    case 'M':
    default:
      return { letter: 'M', class: 'text-[#e2c08d]', title: 'Modified' }
  }
}

function hasUnstagedChange(ch: ChangeEntry): boolean {
  return ch.untracked || (ch.worktreeStatus !== ' ' && ch.worktreeStatus !== '')
}

function stageToggleAction(row: FileRowView): 'stage' | 'unstage' {
  return hasUnstagedChange(row.ch) ? 'stage' : 'unstage'
}

function stageToggleTitle(row: FileRowView): string {
  return stageToggleAction(row) === 'stage' ? 'Stage file' : 'Unstage file'
}

interface FileRowMetric {
  kind: 'modified' | 'loc' | 'changes'
  title: string
  text?: string
}

interface FileRowView {
  key: string
  repo: WorkspaceRepo
  ch: ChangeEntry
  pathParts: ReturnType<typeof splitPath>
  status: ReturnType<typeof statusBadge>
  selected: boolean
  queued: boolean
  queuedEntries: ReturnType<typeof queuedEntries>
  queuedChanged: boolean
  metric: FileRowMetric | null
}

interface RepoGroupView {
  id: string
  label: string
  items: FileRowView[]
}

interface RepoListView {
  repo: WorkspaceRepo
  groups: RepoGroupView[]
}

function matchesView(repo: WorkspaceRepo, ch: ChangeEntry): boolean {
  switch (viewFilter.value) {
    case 'all':
      return true
    case 'selected':
      return repo.selected.includes(ch.path)
    case 'queued':
      return isQueued(repo.path, ch.path)
    case 'changed':
    default:
      return !isQueued(repo.path, ch.path)
  }
}

function availableChanges(repo: WorkspaceRepo): ChangeEntry[] {
  return (repo.info?.changes ?? []).filter((ch) => !isQueued(repo.path, ch.path))
}

function visibleChanges(repo: WorkspaceRepo): ChangeEntry[] {
  return [...(repo.info?.changes ?? [])]
    .filter(matchesFilter)
    .filter((ch) => matchesView(repo, ch))
    .sort(compareBy)
}

function queuedChangedFromEntries(ch: ChangeEntry, entries: ReturnType<typeof queuedEntries>): boolean {
  return entries.some((entry) => queueFileChanged(ch, entry.file))
}

function rowMetric(ch: ChangeEntry): FileRowMetric | null {
  switch (rowMetricKey.value) {
    case 'modified':
      return ch.mtimeMs == null ? null : { kind: 'modified', title: 'Last edited', text: relTime(ch.mtimeMs) }
    case 'loc':
      return ch.loc == null ? null : { kind: 'loc', title: 'Total lines', text: `${ch.loc.toLocaleString()}L` }
    case 'changes':
      return { kind: 'changes', title: 'Lines changed' }
    default:
      return null
  }
}

function fileRow(repo: WorkspaceRepo, ch: ChangeEntry): FileRowView {
  const entries = queuedEntries(repo.path, ch.path)
  const queued = isQueued(repo.path, ch.path)

  return {
    key: fileKey(repo.path, ch.path),
    repo,
    ch,
    pathParts: splitPath(ch.path),
    status: statusBadge(ch),
    selected: repo.selected.includes(ch.path),
    queued,
    queuedEntries: entries,
    queuedChanged: queuedChangedFromEntries(ch, entries),
    metric: rowMetric(ch),
  }
}

function pushGroup(out: RepoGroupView[], repo: WorkspaceRepo, id: string, label: string, items: ChangeEntry[]) {
  if (items.length) out.push({ id, label, items: items.map((ch) => fileRow(repo, ch)) })
}

function groupsOf(repo: WorkspaceRepo): RepoGroupView[] {
  const changes = visibleChanges(repo)
  const out: RepoGroupView[] = []

  if (groupMode.value === 'status') {
    const queued = changes.filter((c) => isQueued(repo.path, c.path))
    const available = changes.filter((c) => !isQueued(repo.path, c.path))
    pushGroup(out, repo, 'queued', 'In Queue', queued)
    pushGroup(out, repo, 'staged', 'Staged Changes', available.filter((c) => c.staged && !c.untracked))
    pushGroup(out, repo, 'changes', 'Changes', available.filter((c) => !c.staged || c.untracked))
    return out
  }

  const map = new Map<string, ChangeEntry[]>()
  for (const ch of changes) {
    const key = groupMode.value === 'folder'
      ? (splitPath(ch.path).dir || 'Root')
      : (extOf(ch.path) || 'No extension')
    map.set(key, [...(map.get(key) ?? []), ch])
  }
  for (const [label, items] of [...map.entries()].sort(([a], [b]) => a.localeCompare(b))) {
    pushGroup(out, repo, label, label, items)
  }
  return out
}

const hiddenCount = computed(() => ws.repos.filter((repo) => ws.isRepoHidden(repo.path)).length)
const sourceRepos = computed(() =>
  ws.repos.filter((repo) => ws.isRepoHidden(repo.path) === hiddenView.value),
)

const repoViews = computed<RepoListView[]>(() =>
  sourceRepos.value.map((repo) => ({
    repo,
    groups: groupsOf(repo),
  })),
)

const fileRowsByKey = computed(() => {
  const rows = new Map<string, FileRowView>()
  for (const view of repoViews.value) {
    for (const group of view.groups) {
      for (const row of group.items) rows.set(row.key, row)
    }
  }
  return rows
})

function selectRepo(repo: WorkspaceRepo) {
  ws.selectFiles(repo.path, availableChanges(repo).map((ch) => ch.path))
  viewFilter.value = 'selected'
}
function selectUnstaged(repo: WorkspaceRepo) {
  ws.selectFiles(repo.path, availableChanges(repo).filter((ch) => !ch.staged || ch.untracked).map((ch) => ch.path))
  viewFilter.value = 'changed'
}
function selectQueued(repo: WorkspaceRepo) {
  ws.selectFiles(repo.path, (repo.info?.changes ?? []).filter((ch) => isQueued(repo.path, ch.path)).map((ch) => ch.path))
  viewFilter.value = 'queued'
}

function fullPath(repoPath: string, filePath: string): string {
  const sep = repoPath.includes('\\') ? '\\' : '/'
  return `${repoPath.replace(/[\\/]+$/, '')}${sep}${filePath.replace(/[\\/]/g, sep)}`
}

async function openFile(repoPath: string, filePath: string) {
  try {
    await openNativePath(fullPath(repoPath, filePath))
  } catch (e) {
    toast.error('Could not open file', { description: String(e) })
  }
}

async function toggleStaged(row: FileRowView) {
  if (stagingKeys.value.has(row.key)) return
  const action = stageToggleAction(row)
  stagingKeys.value = new Set([...stagingKeys.value, row.key])
  try {
    if (action === 'unstage') await unstageChange(row.repo.path, row.ch.path)
    else await stageChange(row.repo.path, row.ch.path)
    await ws.rescan(row.repo.path)
  } catch (e) {
    toast.error(action === 'unstage' ? 'Could not unstage file' : 'Could not stage file', {
      description: String(e),
    })
  } finally {
    const next = new Set(stagingKeys.value)
    next.delete(row.key)
    stagingKeys.value = next
  }
}

async function revealFile(repoPath: string, filePath: string) {
  try {
    await revealNativePath(fullPath(repoPath, filePath))
  } catch (e) {
    toast.error('Could not reveal file', { description: String(e) })
  }
}

async function copyPath(repoPath: string, filePath: string) {
  const path = fullPath(repoPath, filePath)
  try {
    await navigator.clipboard.writeText(path)
    toast.success('Copied path')
  } catch {
    toast.error('Clipboard unavailable')
  }
}

function removeFromQueue(repoPath: string, filePath: string) {
  queue.removeFileEverywhere(repoPath, filePath)
  toast.info('Removed from queue')
}

function clearSelectionAndResetView(repoPath: string) {
  ws.clearRepoSelection(repoPath)
  viewFilter.value = 'all'
}
</script>
<template>
  <div class="flex flex-col gap-3" @keydown="onSortShortcut">
    <RepoListToolbar
      v-if="ws.repos.length >= 0"
      v-model:filter="filter"
      v-model:view-filter="viewFilter"
      v-model:group-mode="groupMode"
      v-model:hidden-view="hiddenView"
      :hidden-count="hiddenCount" />
    <Empty v-if="ws.repos.length === 0" class="min-h-52 border border-border/70 bg-muted/20">
      <EmptyMedia variant="icon">
        <FileIcon name="folder-git" :size="18" />
      </EmptyMedia>
      <EmptyHeader>
        <EmptyTitle>No repositories open</EmptyTitle>
        <EmptyDescription> Open one or more folders to review files, stage a plan, and commit changes.
        </EmptyDescription>
      </EmptyHeader>
    </Empty>
    <Empty v-else-if="hiddenView && sourceRepos.length === 0" class="min-h-52 border border-border/70 bg-muted/20">
      <EmptyMedia variant="icon">
        <LucideEyeOff aria-hidden="true" />
      </EmptyMedia>
      <EmptyHeader>
        <EmptyTitle>No hidden folders</EmptyTitle>
        <EmptyDescription> Hide a folder from the normal source-control view to park it here. </EmptyDescription>
      </EmptyHeader>
    </Empty>
    <Empty v-else-if="!hiddenView && sourceRepos.length === 0" class="min-h-52 border border-border/70 bg-muted/20">
      <EmptyMedia variant="icon">
        <LucideEye aria-hidden="true" />
      </EmptyMedia>
      <EmptyHeader>
        <EmptyTitle>All folders are hidden</EmptyTitle>
        <EmptyDescription> Switch to hidden folders and unhide one to show it here again. </EmptyDescription>
      </EmptyHeader>
    </Empty>
    <div
      v-for="{ repo, groups } in repoViews"
      :key="repo.path"
      class="overflow-hidden rounded-lg border bg-card transition-colors"
      :class="ws.activeRepoPath === repo.path ? 'border-primary/50 ring-1 ring-primary/40' : 'border-border'">
      <Collapsible :default-open="true">
        <header class="flex flex-col border-b border-border px-2 py-1">
          <div class="flex items-center gap-2">
            <CollapsibleTrigger
              data-repo-trigger
              class="group/repo -ml-1 shrink-0 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
              title="Collapse repo">
              <svg viewBox="0 0 16 16"
                class="h-3.5 w-3.5 fill-current transition-transform group-data-[state=closed]/repo:-rotate-90"
                aria-hidden="true">
                <path d="M5.7 13.7L5 13l5-5-5-5 .7-.7L11.4 8z" />
              </svg>
            </CollapsibleTrigger>
            <button
              :ref="(el) => setElementRef(repoTriggerElements, repo.path, el)"
              class="flex min-w-0 flex-1 items-center gap-2 text-left"
              :title="`Show ${repo.name}'s graph`"
              @click="ws.setActive(repo.path)">
              <FileIcon name="folder-git" :size="16" />
              <span class="truncate text-sm font-medium">{{ repo.name }}</span>
              <Badge v-if="repo.info?.currentBranch" variant="outline" class="text-tiny rounded-lg">
                <LucideGitBranch class="size-2.5!" aria-hidden="true" />
                {{ repo.info.currentBranch }}
              </Badge>
            </button>
            <div class="flex shrink-0 items-center gap-1">
              <span v-if="repo.status === 'committing' || repo.status === 'pushing'"
                class="text-[11px] text-muted-foreground">
                {{ repo.status }}… </span>
              <Button
                size="icon-xs"
                variant="ghost-muted"
                :title="ws.isRepoHidden(repo.path) ? 'Unhide folder from source control' : 'Hide folder from source control'"
                @click="ws.toggleRepoHidden(repo.path)">
                <LucideEye v-if="ws.isRepoHidden(repo.path)" aria-hidden="true" />
                <LucideEyeOff v-else aria-hidden="true" />
              </Button>
              <Button size="icon-xs" variant="ghost-muted" title="Rescan" @click="ws.rescan(repo.path)">
                <LucideRefreshCw aria-hidden="true" />
              </Button>
              <Button size="icon-xs" variant="ghost-muted" title="Remove repo" @click="ws.remove(repo.path)">
                <LucideX aria-hidden="true" />
              </Button>
            </div>
          </div>
          <div class="flex items-center gap-1 pl-2.5">
            <p v-if="repo.info?.commitCount != null" class="min-w-0 flex-1 px-3 text-tiny text-muted-foreground">
              {{ repo.info.commitCount.toLocaleString() }} commit{{ repo.info.commitCount === 1 ? '' : 's' }}
              <template v-if="repo.info.currentBranch"> on {{ repo.info.currentBranch }}</template>
            </p>
            <Button
              size="xs"
              variant="ghost"
              class="h-5 px-1.5 text-tiny"
              title="Select all changed files in this repo"
              @click="selectRepo(repo)">All</Button>
            <Button
              size="xs"
              variant="ghost"
              class="h-5 px-1.5 text-tiny"
              title="Select all unstaged files in this repo"
              @click="selectUnstaged(repo)">Unstaged</Button>
            <Button
              size="xs"
              variant="ghost"
              class="h-5 px-1.5 text-tiny"
              title="Select queued files in this repo and switch to queued view"
              @click="selectQueued(repo)">Queued</Button>
            <Button
              size="xs"
              variant="ghost"
              class="h-5 px-1.5 text-tiny"
              title="Clear repo selection"
              @click="clearSelectionAndResetView(repo.path)">Clear</Button>
          </div>
        </header>
        <CollapsibleContent>
          <div class="py-1">
            <p v-if="repo.status === 'scanning'" class="px-3 py-1 text-xs text-muted-foreground">Scanning…</p>
            <p v-else-if="repo.error" class="px-3 py-1 text-xs text-destructive">{{ repo.error }}</p>
            <template v-else-if="repo.info">
              <Empty v-if="repo.info.changes.length === 0"
                class="mx-2 my-1 min-h-32 border border-border/70 bg-muted/20 p-4">
                <EmptyMedia variant="icon">
                  <FileIcon name="folder-git" :size="18" />
                </EmptyMedia>
                <EmptyHeader>
                  <EmptyTitle>Working tree clean</EmptyTitle>
                  <EmptyDescription> No changed files are waiting in this repository. </EmptyDescription>
                </EmptyHeader>
              </Empty>
              <template v-else>
                <Empty v-if="groups.length === 0" class="mx-2 my-1 min-h-32 border border-border/70 bg-muted/20 p-4">
                  <EmptyMedia variant="icon">
                    <FileIcon name="file" :size="18" />
                  </EmptyMedia>
                  <EmptyHeader>
                    <EmptyTitle>No files in this view</EmptyTitle>
                    <EmptyDescription> Adjust the filter or switch views to see the remaining changes.
                    </EmptyDescription>
                  </EmptyHeader>
                </Empty>
                <ScrollArea v-else class="max-h-64">
                  <Collapsible v-for="g in groups" :key="g.id" :default-open="true">
                    <CollapsibleTrigger
                      class="group/grp flex w-full items-center gap-1 px-2 py-1 text-left text-[11px] font-semibold uppercase tracking-wide text-muted-foreground hover:text-foreground">
                      <svg viewBox="0 0 16 16"
                        class="h-3.5 w-3.5 fill-current transition-transform group-data-[state=closed]/grp:-rotate-90"
                        aria-hidden="true">
                        <path d="M5.7 13.7L5 13l5-5-5-5 .7-.7L11.4 8z" />
                      </svg>
                      <span>{{ g.label }}</span>
                      <span
                        class="ml-auto rounded-full bg-primary/80 px-1.5 text-[10px] font-medium text-primary-foreground">{{ g.items.length }}</span>
                    </CollapsibleTrigger>
                    <CollapsibleContent>
                      <ul>
                        <li v-for="row in g.items" :key="row.key">
                          <ContextMenu>
                            <ContextMenuTrigger as-child>
                              <div
                                :ref="(el) => setElementRef(rowElements, row.key, el)"
                                data-file-row
                                :data-repo="row.repo.path"
                                :data-path="row.ch.path"
                                role="option"
                                :aria-selected="row.selected || row.queued"
                                :tabindex="focusedKey === row.key ? 0 : -1"
                                class="group/file-row flex h-[22px] cursor-pointer items-center gap-1.5 px-2 outline-none hover:bg-accent focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-primary/60"
                                :class="[
                                  row.selected ? 'bg-accent/60' : '',
                                  row.queued ? 'cursor-default bg-muted/25 text-muted-foreground' : '',
                                  row.queuedChanged ? 'text-amber-300' : '',
                                ]"
                                @click="onFileClick(row)"
                                @focus="focusedKey = row.key"
                                @keydown="onFileKey($event, row)">
                                <Checkbox
                                  :model-value="row.selected || row.queued"
                                  :disabled="row.queued"
                                  class="pointer-events-none size-3.5 shrink-0" />
                                <HoverCardRoot :open-delay="250" :close-delay="100">
                                  <HoverCardTrigger as-child>
                                    <span class="flex min-w-0 flex-1 items-center gap-1.5">
                                      <button
                                        type="button"
                                        class="relative grid size-3.5 shrink-0 place-items-center rounded text-muted-foreground hover:bg-background/70 hover:text-foreground disabled:pointer-events-none disabled:opacity-50"
                                        :title="stageToggleTitle(row)"
                                        :aria-label="stageToggleTitle(row)"
                                        :disabled="stagingKeys.has(row.key)"
                                        @click.stop="toggleStaged(row)"
                                        @keydown.stop>
                                        <FileIcon
                                          :path="row.ch.path"
                                          :size="14"
                                          class="transition-opacity group-hover/file-row:opacity-0 group-focus-within/file-row:opacity-0" />
                                        <LucideMinus
                                          v-if="stageToggleAction(row) === 'unstage'"
                                          class="absolute size-3 opacity-0 transition-opacity group-hover/file-row:opacity-100 group-focus-within/file-row:opacity-100"
                                          aria-hidden="true" />
                                        <LucidePlus
                                          v-else
                                          class="absolute size-3 opacity-0 transition-opacity group-hover/file-row:opacity-100 group-focus-within/file-row:opacity-100"
                                          aria-hidden="true" />
                                      </button>
                                      <span
                                        class="shrink-0 truncate text-[12px] text-foreground">{{ row.pathParts.name }}</span>
                                      <span
                                        class="min-w-0 flex-1 truncate text-[10px] text-muted-foreground/70">{{ row.pathParts.dir }}</span>
                                      <span v-if="row.metric?.kind === 'modified'"
                                        class="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground"
                                        :title="row.metric.title">{{ row.metric.text }}</span>
                                      <span v-else-if="row.metric?.kind === 'loc'"
                                        class="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground"
                                        :title="row.metric.title">{{ row.metric.text }}</span>
                                      <span v-else-if="row.metric?.kind === 'changes'"
                                        class="shrink-0 font-mono text-[10px] tabular-nums" :title="row.metric.title">
                                        <span v-if="row.ch.additions"
                                          class="text-[#73c991]">+{{ row.ch.additions }}</span>
                                        <span v-if="row.ch.deletions"
                                          class="ml-0.5 text-[#c74e39]">−{{ row.ch.deletions }}</span>
                                        <span v-if="!row.ch.additions && !row.ch.deletions"
                                          class="text-muted-foreground/60">·</span>
                                      </span>
                                    </span>
                                  </HoverCardTrigger>
                                  <HoverCardPortal>
                                    <HoverCardContent side="left" align="start" :side-offset="8" :collision-padding="12"
                                      class="z-50 w-72 rounded-lg border border-border bg-popover p-3 text-popover-foreground shadow-xl outline-hidden data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95">
                                      <div class="flex items-center gap-2">
                                        <FileIcon :path="row.ch.path" :size="18" />
                                        <span
                                          class="min-w-0 flex-1 truncate text-sm font-medium">{{ row.pathParts.name }}</span>
                                        <span class="shrink-0 text-[11px] font-semibold"
                                          :class="row.status.class">{{ row.status.title }}</span>
                                      </div>
                                      <p class="mt-1 break-all text-[11px] text-muted-foreground">{{ row.ch.path }}</p>
                                      <p v-if="row.ch.origPath"
                                        class="mt-0.5 break-all text-[11px] text-muted-foreground/70">renamed from
                                        {{ row.ch.origPath }}</p>
                                      <div v-if="row.queued"
                                        class="mt-2 flex flex-col gap-1 rounded-md border border-[#6cb6ff]/30 bg-[#6cb6ff]/10 p-2 text-xs">
                                        <p class="font-medium text-[#6cb6ff]">In queue</p>
                                        <div v-for="entry in row.queuedEntries" :key="entry.item.id"
                                          class="flex flex-col gap-0.5">
                                          <p class="truncate">{{ entry.item.message }}</p>
                                          <p class="text-tiny text-muted-foreground">{{ entry.item.date }} ·
                                            {{ entry.item.time }}</p>
                                          <p v-if="queueFileChanged(row.ch, entry.file)"
                                            class="text-tiny text-amber-300"> Changed since queued</p>
                                        </div>
                                      </div>
                                      <div class="mt-2 flex flex-col gap-1 border-t border-border pt-2 text-xs">
                                        <div class="flex items-center justify-between">
                                          <span class="text-muted-foreground">Total lines</span>
                                          <span
                                            class="font-mono tabular-nums">{{ row.ch.loc != null ? row.ch.loc.toLocaleString() : '—' }}</span>
                                        </div>
                                        <div class="flex items-center justify-between">
                                          <span class="text-muted-foreground">Changes</span>
                                          <span class="font-mono tabular-nums">
                                            <span v-if="row.ch.additions"
                                              class="text-[#73c991]">+{{ row.ch.additions }}</span>
                                            <span v-if="row.ch.deletions"
                                              class="ml-1 text-[#c74e39]">−{{ row.ch.deletions }}</span>
                                            <span v-if="!row.ch.additions && !row.ch.deletions"
                                              class="text-muted-foreground">—</span>
                                          </span>
                                        </div>
                                        <div class="flex items-center justify-between gap-3">
                                          <span class="shrink-0 text-muted-foreground">Last edited</span>
                                          <span v-if="row.ch.mtimeMs != null" class="truncate text-right">
                                            {{ relTime(row.ch.mtimeMs) }} ago <span class="text-muted-foreground/70">·
                                              {{ absTime(row.ch.mtimeMs) }}</span>
                                          </span>
                                          <span v-else class="text-muted-foreground">—</span>
                                        </div>
                                        <div class="flex items-center justify-between">
                                          <span class="text-muted-foreground">Staged</span>
                                          <span>{{ row.ch.staged && !row.ch.untracked ? 'Yes' : 'No' }}</span>
                                        </div>
                                      </div>
                                    </HoverCardContent>
                                  </HoverCardPortal>
                                </HoverCardRoot>
                                <button
                                  v-if="row.queued"
                                  class="shrink-0 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
                                  title="Remove from queue"
                                  @click.stop="removeFromQueue(row.repo.path, row.ch.path)">
                                  <LucideTrash2 class="size-3" />
                                </button>
                                <span
                                  class="w-4 shrink-0 text-center font-mono text-[11px] font-semibold"
                                  :class="row.queued ? 'text-[#6cb6ff]' : row.status.class"
                                  :title="row.queued ? 'In queue' : row.status.title">
                                  {{ row.queued ? 'Q' : row.status.letter }}
                                </span>
                              </div>
                            </ContextMenuTrigger>
                            <ContextMenuContent class="min-w-36 p-0.5">
                              <ContextMenuLabel class="max-w-52 truncate px-1.5 py-0.5 text-tiny">
                                {{ row.pathParts.name }}
                              </ContextMenuLabel>
                              <ContextMenuSeparator class="my-0.5" />
                              <ContextMenuItem class="px-1.5 py-0.75 text-xs"
                                @select="openFile(row.repo.path, row.ch.path)">
                                <LucideExternalLink class="size-3" /> Open file
                              </ContextMenuItem>
                              <ContextMenuItem class="px-1.5 py-0.75 text-xs"
                                @select="revealFile(row.repo.path, row.ch.path)">
                                <LucideFolderOpen class="size-3" /> Reveal in Explorer
                              </ContextMenuItem>
                              <ContextMenuItem class="px-1.5 py-0.75 text-xs"
                                @select="copyPath(row.repo.path, row.ch.path)">
                                <LucideCopy class="size-3" /> Copy path
                              </ContextMenuItem>
                              <template v-if="row.queued">
                                <ContextMenuSeparator class="my-0.5" />
                                <ContextMenuItem class="px-1.5 py-0.75 text-xs" variant="destructive"
                                  @select="removeFromQueue(row.repo.path, row.ch.path)">
                                  <LucideTrash2 class="size-3.5" /> Remove from queue
                                </ContextMenuItem>
                              </template>
                            </ContextMenuContent>
                          </ContextMenu>
                        </li>
                      </ul>
                    </CollapsibleContent>
                  </Collapsible>
                </ScrollArea>
              </template>
              <RepoWarnings :repo="repo" :email-mismatch="emailMismatch(repo)" />
            </template>
          </div>
        </CollapsibleContent>
      </Collapsible>
    </div>
  </div>
</template>
