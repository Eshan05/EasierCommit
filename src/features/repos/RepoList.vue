<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  HoverCardContent,
  HoverCardPortal,
  HoverCardRoot,
  HoverCardTrigger,
} from 'reka-ui'
import { useWorkspaceStore } from '@/stores/workspace'
import { useAuthStore } from '@/stores/auth'
import { useQueueStore } from '@/stores/queue'
import { SORT_KEYS, type SortKey, type WorkspaceRepo } from '@/stores/workspace'
import type { ChangeEntry } from '@/types/git'
import FileIcon from '@/features/icons/FileIcon.vue'
import { LucideCloudOff, LucideGitBranch, LucideMailWarning } from 'lucide-vue-next'
import { Badge } from '@/components/ui/badge'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Checkbox } from '@/components/ui/checkbox'
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from '@/components/ui/collapsible'

const ws = useWorkspaceStore()
const auth = useAuthStore()
const queue = useQueueStore()

// ── Filter ("/" focuses this) ──
const filter = ref('')
const matchesFilter = (ch: ChangeEntry) =>
  !filter.value || ch.path.toLowerCase().includes(filter.value.toLowerCase())

/** Lowercase file extension (no dot), or '' for extensionless files. */
function extOf(path: string): string {
  const name = path.replace(/\\/g, '/').split('/').pop() ?? ''
  const i = name.lastIndexOf('.')
  return i > 0 ? name.slice(i + 1).toLowerCase() : ''
}

// ── Quick sort: chips live in the app header; here we just apply ws.sorts. ──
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
  return compareByName(a, b) // stable final tiebreak
}

// Inline row metric follows the highest-priority numeric sort (name/nesting have none).
const rowMetricKey = computed<SortKey | null>(
  () => ws.sorts.find((s) => s.k === 'modified' || s.k === 'loc' || s.k === 'changes')?.k ?? null,
)

/** Number keys 1–5 cycle the matching sort chip while focus is in the panel.
 *  Skipped while typing in the filter (paths can contain digits). */
function onSortShortcut(e: KeyboardEvent) {
  if (e.ctrlKey || e.altKey || e.metaKey) return
  const t = e.target as HTMLElement | null
  if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA')) return
  const i = e.key >= '1' && e.key <= '9' ? Number(e.key) - 1 : -1
  if (i < 0 || i >= SORT_KEYS.length) return
  e.preventDefault()
  ws.cycleSort(SORT_KEYS[i])
}

/** Relative "time since last edit" label. */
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

// ── Keyboard nav over file rows (roving focus; Space toggles; Shift = range) ──
// DOM-order based so it follows the rendered rows (respects filter + collapse).
const fileKey = (repoPath: string, path: string) => `${repoPath}\n${path}`
const focusedKey = ref<string | null>(null)
let anchorEl: HTMLElement | null = null
/** Keys this shift gesture selected — so reversing can deselect them. */
let shiftKeys = new Set<string>()

const rowEls = () => Array.from(document.querySelectorAll<HTMLElement>('[data-file-row]'))

function isSelected(repoPath: string, path: string): boolean {
  const repo = ws.repos.find((r) => r.path === repoPath)
  return !!repo && repo.selected.includes(path)
}

const queuedFileKeys = computed(() => {
  const keys = new Set<string>()
  for (const item of queue.items) {
    for (const repo of item.repos) {
      for (const file of repo.files) keys.add(fileKey(repo.path, file))
    }
  }
  return keys
})
const isQueued = (repoPath: string, path: string) => queuedFileKeys.value.has(fileKey(repoPath, path))

/** Selection = [anchor..target]. Grows by selecting; shrinking deselects the
 *  files this gesture had selected that fell out of the new range. */
function applyShiftRange(a: HTMLElement, b: HTMLElement) {
  const rows = rowEls()
  let ia = rows.indexOf(a)
  let ib = rows.indexOf(b)
  if (ia < 0 || ib < 0) return
  if (ia > ib) [ia, ib] = [ib, ia]

  const inRange = new Set<string>()
  for (let i = ia; i <= ib; i++) {
    const repoPath = rows[i].dataset.repo!
    const path = rows[i].dataset.path!
    inRange.add(fileKey(repoPath, path))
    if (!isSelected(repoPath, path)) ws.toggleFile(repoPath, path)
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

function startGesture(el: HTMLElement) {
  anchorEl = el
  shiftKeys = new Set()
}

function onFileClick(e: MouseEvent, repoPath: string, path: string) {
  if (isQueued(repoPath, path)) return
  focusedKey.value = fileKey(repoPath, path)
  startGesture(e.currentTarget as HTMLElement)
  ws.toggleFile(repoPath, path)
}

function onFileKey(e: KeyboardEvent, repoPath: string, path: string) {
  const el = e.currentTarget as HTMLElement
  if (e.key === ' ' || e.key === 'Enter') {
    e.preventDefault()
    if (isQueued(repoPath, path)) return
    ws.toggleFile(repoPath, path)
    return
  }
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
  e.preventDefault()
  const rows = rowEls()
  const idx = rows.indexOf(el)
  if (idx < 0) return
  const next = e.key === 'ArrowDown' ? Math.min(rows.length - 1, idx + 1) : Math.max(0, idx - 1)
  const target = rows[next]
  if (e.shiftKey) {
    if (!anchorEl) startGesture(el)
    applyShiftRange(anchorEl!, target)
  } else {
    startGesture(target)
  }
  focusedKey.value = fileKey(target.dataset.repo!, target.dataset.path!)
  target.focus()
}

/** True only when we KNOW the repo's commit email isn't a verified GitHub
 *  email. Empty verifiedEmails (missing user:email scope) → no claim. */
function emailMismatch(repo: WorkspaceRepo): boolean {
  const emails = auth.user?.verifiedEmails ?? []
  const email = repo.info?.userEmail
  return !!email && emails.length > 0 && !emails.includes(email)
}

/** Split a repo-relative path into basename + parent directory. */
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

/** VS Code–style single-letter status + decoration color. */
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

function groupsOf(repo: WorkspaceRepo): { id: string; label: string; items: ChangeEntry[] }[] {
  const changes = [...(repo.info?.changes ?? [])].filter(matchesFilter).sort(compareBy)
  const queued = changes.filter((c) => isQueued(repo.path, c.path))
  const available = changes.filter((c) => !isQueued(repo.path, c.path))
  const staged = available.filter((c) => c.staged && !c.untracked)
  const unstaged = available.filter((c) => !c.staged || c.untracked)
  const out: { id: string; label: string; items: ChangeEntry[] }[] = []
  if (queued.length) out.push({ id: 'queued', label: 'In Queue', items: queued })
  if (staged.length) out.push({ id: 'staged', label: 'Staged Changes', items: staged })
  if (unstaged.length) out.push({ id: 'changes', label: 'Changes', items: unstaged })
  return out
}
</script>
<template>
  <div class="space-y-3" @keydown="onSortShortcut">
    <input
      v-if="ws.repos.length"
      v-model="filter"
      data-sc-filter
      type="text"
      placeholder="Filter files  ( / )"
      class="w-full rounded-md border border-border bg-background px-2 py-1 text-xs outline-none focus-visible:ring-1 focus-visible:ring-ring"
      @keydown.escape="filter = ''" />
    <p v-if="ws.repos.length === 0" class="text-sm text-muted-foreground"> No repositories open. Use “Open folders” to
      add one or more. </p>
    <div
      v-for="repo in ws.repos"
      :key="repo.path"
      class="overflow-hidden rounded-lg border bg-card transition-colors"
      :class="ws.activeRepoPath === repo.path
        ? 'border-primary/50 ring-1 ring-primary/40'
        : 'border-border'
        ">
      <Collapsible :default-open="true">
        <!-- Repo header: chevron collapses the repo; name focuses its graph. -->
        <header class="flex flex-col border-b border-border px-2 py-1">
          <div class="flex items-center gap-2">
            <CollapsibleTrigger
              data-repo-trigger
              class="group/repo -ml-1 shrink-0 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
              title="Collapse">
              <svg
                viewBox="0 0 16 16"
                class="h-3.5 w-3.5 fill-current transition-transform group-data-[state=closed]/repo:-rotate-90"
                aria-hidden="true">
                <path d="M5.7 13.7L5 13l5-5-5-5 .7-.7L11.4 8z" />
              </svg>
            </CollapsibleTrigger>
            <button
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
              <span
                v-if="repo.status === 'committing' || repo.status === 'pushing'"
                class="text-[11px] text-muted-foreground">
                {{ repo.status }}… </span>
              <button
                class="rounded p-1 text-xs text-muted-foreground hover:bg-accent"
                title="Rescan"
                @click="ws.rescan(repo.path)"> ↻ </button>
              <button
                class="rounded p-1 text-xs text-muted-foreground hover:bg-accent"
                title="Remove"
                @click="ws.remove(repo.path)"> ✕ </button>
            </div>
          </div>
          <div class="pl-2.5">
            <p
              v-if="repo.info?.commitCount != null"
              class="px-3 text-tiny text-muted-foreground">
              {{ repo.info.commitCount.toLocaleString() }} commit{{ repo.info.commitCount === 1 ? '' : 's' }}
              <template v-if="repo.info.currentBranch"> on {{ repo.info.currentBranch }}</template>
            </p>
          </div>
        </header>
        <CollapsibleContent>
          <div class="py-1">
            <p v-if="repo.status === 'scanning'" class="px-3 py-1 text-xs text-muted-foreground"> Scanning… </p>
            <p v-else-if="repo.error" class="px-3 py-1 text-xs text-destructive">{{ repo.error }}</p>
            <template v-else-if="repo.info">
              <p
                v-if="repo.info.changes.length === 0"
                class="px-3 py-1 text-xs text-muted-foreground"> No changes to commit. </p>
              <ScrollArea v-else class="max-h-64">
                <Collapsible v-for="g in groupsOf(repo)" :key="g.id" :default-open="true">
                  <CollapsibleTrigger
                    class="group/grp flex w-full items-center gap-1 px-2 py-1 text-left text-[11px] font-semibold uppercase tracking-wide text-muted-foreground hover:text-foreground">
                    <svg
                      viewBox="0 0 16 16"
                      class="h-3.5 w-3.5 fill-current transition-transform group-data-[state=closed]/grp:-rotate-90"
                      aria-hidden="true">
                      <path d="M5.7 13.7L5 13l5-5-5-5 .7-.7L11.4 8z" />
                    </svg>
                    <span>{{ g.label }}</span>
                    <span
                      class="ml-auto rounded-full bg-primary/80 px-1.5 text-[10px] font-medium text-primary-foreground">
                      {{ g.items.length }}
                    </span>
                  </CollapsibleTrigger>
                  <CollapsibleContent>
                    <ul>
                      <li v-for="ch in g.items" :key="ch.path">
                        <HoverCardRoot :open-delay="600" :close-delay="100">
                          <HoverCardTrigger as-child>
                            <div
                              data-file-row
                              :data-repo="repo.path"
                              :data-path="ch.path"
                              role="option"
                              :aria-selected="repo.selected.includes(ch.path) || isQueued(repo.path, ch.path)"
                              :tabindex="focusedKey === fileKey(repo.path, ch.path) ? 0 : -1"
                              class="flex h-[22px] cursor-pointer items-center gap-1.5 px-2 outline-none hover:bg-accent focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-primary/60"
                              :class="[
                                repo.selected.includes(ch.path) ? 'bg-accent/60' : '',
                                isQueued(repo.path, ch.path) ? 'cursor-default bg-muted/25 text-muted-foreground' : '',
                              ]"
                              @click="onFileClick($event, repo.path, ch.path)"
                              @focus="focusedKey = fileKey(repo.path, ch.path)"
                              @keydown="onFileKey($event, repo.path, ch.path)">
                              <Checkbox
                                :model-value="repo.selected.includes(ch.path) || isQueued(repo.path, ch.path)"
                                :disabled="isQueued(repo.path, ch.path)"
                                class="pointer-events-none size-3.5 shrink-0" />
                              <FileIcon :path="ch.path" :size="14" />
                              <span class="shrink-0 truncate text-[12px] text-foreground">
                                {{ splitPath(ch.path).name }}
                              </span>
                              <span class="min-w-0 flex-1 truncate text-[10px] text-muted-foreground/70">
                                {{ splitPath(ch.path).dir }}
                              </span>
                              <!-- Contextual metric: shows the highest-priority numeric sort's value. -->
                              <span
                                v-if="rowMetricKey === 'modified' && ch.mtimeMs != null"
                                class="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground"
                                title="Last edited">
                                {{ relTime(ch.mtimeMs) }}
                              </span>
                              <span
                                v-else-if="rowMetricKey === 'loc' && ch.loc != null"
                                class="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground"
                                title="Total lines">
                                {{ ch.loc.toLocaleString() }}L
                              </span>
                              <span
                                v-else-if="rowMetricKey === 'changes'"
                                class="shrink-0 font-mono text-[10px] tabular-nums"
                                title="Lines changed">
                                <span v-if="ch.additions" class="text-[#73c991]">+{{ ch.additions }}</span>
                                <span v-if="ch.deletions" class="ml-0.5 text-[#c74e39]">−{{ ch.deletions }}</span>
                                <span v-if="!ch.additions && !ch.deletions" class="text-muted-foreground/60">·</span>
                              </span>
                              <span
                                class="w-4 shrink-0 text-center font-mono text-[11px] font-semibold"
                                :class="isQueued(repo.path, ch.path) ? 'text-[#6cb6ff]' : statusBadge(ch).class"
                                :title="isQueued(repo.path, ch.path) ? 'In queue' : statusBadge(ch).title">
                                {{ isQueued(repo.path, ch.path) ? 'Q' : statusBadge(ch).letter }}
                              </span>
                            </div>
                          </HoverCardTrigger>
                          <HoverCardPortal>
                            <HoverCardContent
                              side="left"
                              align="start"
                              :side-offset="8"
                              :collision-padding="12"
                              class="z-50 w-72 rounded-lg border border-border bg-popover p-3 text-popover-foreground shadow-xl outline-hidden data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95">
                              <!-- name + status -->
                              <div class="flex items-center gap-2">
                                <FileIcon :path="ch.path" :size="18" />
                                <span class="min-w-0 flex-1 truncate text-sm font-medium">
                                  {{ splitPath(ch.path).name }}
                                </span>
                                <span class="shrink-0 text-[11px] font-semibold" :class="statusBadge(ch).class">
                                  {{ statusBadge(ch).title }}
                                </span>
                              </div>
                              <p class="mt-1 break-all text-[11px] text-muted-foreground">{{ ch.path }}</p>
                              <p v-if="ch.origPath" class="mt-0.5 break-all text-[11px] text-muted-foreground/70">
                                renamed from {{ ch.origPath }}
                              </p>
                              <!-- full stats, independent of the active sort -->
                              <div class="mt-2 space-y-1 border-t border-border pt-2 text-xs">
                                <div class="flex items-center justify-between">
                                  <span class="text-muted-foreground">Total lines</span>
                                  <span class="font-mono tabular-nums">
                                    {{ ch.loc != null ? ch.loc.toLocaleString() : '—' }}
                                  </span>
                                </div>
                                <div class="flex items-center justify-between">
                                  <span class="text-muted-foreground">Changes</span>
                                  <span class="font-mono tabular-nums">
                                    <span v-if="ch.additions" class="text-[#73c991]">+{{ ch.additions }}</span>
                                    <span v-if="ch.deletions" class="ml-1 text-[#c74e39]">−{{ ch.deletions }}</span>
                                    <span v-if="!ch.additions && !ch.deletions" class="text-muted-foreground">—</span>
                                  </span>
                                </div>
                                <div class="flex items-center justify-between gap-3">
                                  <span class="shrink-0 text-muted-foreground">Last edited</span>
                                  <span v-if="ch.mtimeMs != null" class="truncate text-right">
                                    {{ relTime(ch.mtimeMs) }} ago
                                    <span class="text-muted-foreground/70">· {{ absTime(ch.mtimeMs) }}</span>
                                  </span>
                                  <span v-else class="text-muted-foreground">—</span>
                                </div>
                                <div class="flex items-center justify-between">
                                  <span class="text-muted-foreground">Staged</span>
                                  <span>{{ ch.staged && !ch.untracked ? 'Yes' : 'No' }}</span>
                                </div>
                              </div>
                            </HoverCardContent>
                          </HoverCardPortal>
                        </HoverCardRoot>
                      </li>
                    </ul>
                  </CollapsibleContent>
                </Collapsible>
              </ScrollArea>
              <!-- Warnings -->
              <div class="space-y-1.5 px-2 pt-1.5">
                <div
                  v-if="
                    repo.info.defaultBranch &&
                    repo.info.currentBranch &&
                    repo.info.currentBranch !== repo.info.defaultBranch
                  "
                  class="flex items-start gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5">
                  <LucideGitBranch class="mt-px size-3.5 shrink-0 text-amber-500" aria-hidden="true" />
                  <p class="text-[11px] leading-snug text-amber-300"> On <span
                      class="font-medium">{{ repo.info.currentBranch }}</span>, not <span
                      class="font-medium">{{ repo.info.defaultBranch }}</span>
                  </p>
                </div>
                <div
                  v-else-if="!repo.info.hasRemote"
                  class="flex items-start gap-2 rounded-md border border-border bg-muted/40 px-2.5 py-1.5">
                  <LucideCloudOff class="mt-px size-3.5 shrink-0 text-muted-foreground" aria-hidden="true" />
                  <p class="text-[11px] leading-snug text-muted-foreground"> No remote configured. </p>
                </div>
                <div
                  v-if="emailMismatch(repo)"
                  class="flex items-start gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5">
                  <LucideMailWarning class="mt-px size-3.5 shrink-0 text-amber-500" aria-hidden="true" />
                  <p class="text-[11px] leading-snug text-amber-300">
                    <span class="font-medium">{{ repo.info.userEmail }}</span> isn’t a verified GitHub email.
                  </p>
                </div>
              </div>
            </template>
          </div>
        </CollapsibleContent>
      </Collapsible>
    </div>
  </div>
</template>
