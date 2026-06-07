<script setup lang="ts">
import { computed, reactive, ref, toRef, watch } from 'vue'
import { useVirtualizer } from '@tanstack/vue-virtual'
import {
  HoverCardContent,
  HoverCardPortal,
  HoverCardRoot,
  HoverCardTrigger,
} from 'reka-ui'
import { Icon } from '@iconify/vue'

import { useCommitLog } from './useCommitLog'
import { computeGraph } from './lanes'
import { commitDetails, openExternal } from '@/lib/tauri'
import { useAuthStore } from '@/stores/auth'
import type { Commit, CommitDetails, CommitRef } from '@/types/commit'
import FileIcon from '@/features/icons/FileIcon.vue'

const props = defineProps<{ repo: string; remoteUrl?: string | null }>()
const repo = toRef(props, 'repo')
const auth = useAuthStore()

const COL_W = 14
const ROW_H = 24
const NODE_R = 4
const PAD_X = 14
const FILE_ROW_H = 24
const FILES_PAD_Y = 8

const { data, isPending, isError, error, fetchNextPage, hasNextPage, isFetchingNextPage } =
  useCommitLog(repo)

const commits = computed(() => data.value?.pages.flat() ?? [])
const layout = computed(() => computeGraph(commits.value))
const graphWidth = computed(() => PAD_X + (layout.value.maxCol + 1) * COL_W + 8)

// ── Lazy per-commit details (hover summary + expanded file list) ──
const details = reactive(new Map<string, CommitDetails>())
const loading = reactive(new Set<string>())
const expanded = reactive(new Set<string>())

function ensureDetails(hash: string) {
  if (details.has(hash) || loading.has(hash)) return
  loading.add(hash)
  commitDetails(repo.value, hash)
    .then((d) => details.set(hash, d))
    .catch(() => { })
    .finally(() => loading.delete(hash))
}

function toggleExpand(c: Commit) {
  if (expanded.has(c.hash)) expanded.delete(c.hash)
  else {
    expanded.add(c.hash)
    ensureDetails(c.hash)
  }
}

// ── Variable row heights (a row grows when its files are expanded) ──
function rowExtra(i: number): number {
  const c = commits.value[i]
  if (!c || !expanded.has(c.hash)) return 0
  const d = details.get(c.hash)
  // 1 row while loading / for a merge with no files; else one row per file.
  const rows = d ? Math.max(1, d.files.length) : 1
  return rows * FILE_ROW_H + FILES_PAD_Y // FILES_PAD_Y == the block's pb-2
}
const rowHeight = (i: number) => ROW_H + rowExtra(i)

const offsets = computed(() => {
  const n = commits.value.length
  const arr = new Array<number>(n + 1)
  arr[0] = 0
  for (let i = 0; i < n; i++) arr[i + 1] = arr[i] + rowHeight(i)
  return arr
})
const totalHeight = computed(() => offsets.value[commits.value.length] ?? 0)

const xOf = (col: number) => PAD_X + col * COL_W
const yC = (row: number) => (offsets.value[row] ?? 0) + ROW_H / 2
// Rightmost lane occupied at row i — the node plus any segments entering from
// the gap above (their toCol) or leaving into the gap below (their fromCol).
function rowMaxCol(i: number): number {
  const L = layout.value
  let m = L.nodes[i]?.col ?? 0
  for (const s of L.gaps[i] ?? []) m = Math.max(m, s.fromCol, s.toCol)
  for (const s of L.gaps[i - 1] ?? []) m = Math.max(m, s.fromCol, s.toCol)
  return m
}
// Indent text to start AFTER the widest lane at that row, so messages never
// overlap a through-lane but still hug the graph (Git Graph–style indentation).
const rowIndent = (i: number) => xOf(rowMaxCol(i)) + 14

function segPath(fromCol: number, toCol: number, upperRow: number): string {
  const x1 = xOf(fromCol)
  const x2 = xOf(toCol)
  const y1 = yC(upperRow)
  const y2 = yC(upperRow + 1)
  if (fromCol === toCol) return `M${x1} ${y1}L${x2} ${y2}`
  const d = ROW_H * 0.6 // Bézier control offset eases the lane change
  return `M${x1} ${y1}C${x1} ${y1 + d} ${x2} ${y2 - d} ${x2} ${y2}`
}

const edges = computed(() => {
  const out: { d: string; color: string; key: string }[] = []
  layout.value.gaps.forEach((segs, i) => {
    segs.forEach((s, j) => {
      out.push({ d: segPath(s.fromCol, s.toCol, i), color: s.color, key: `${i}:${j}` })
    })
  })
  return out
})

// ── Virtualized rows + infinite fetch ──
const scrollEl = ref<HTMLElement | null>(null)
const virtualizer = useVirtualizer(
  computed(() => ({
    count: commits.value.length,
    getScrollElement: () => scrollEl.value,
    estimateSize: (i: number) => rowHeight(i),
    overscan: 8,
  })),
)
const virtualRows = computed(() => virtualizer.value.getVirtualItems())

// ── Keyboard nav (container-managed focus + aria-activedescendant) ──
const focusedRow = ref(0)
// Which row's hover card is open (shared by pointer + keyboard). Controlled so
// `l`/→ can pop it without a mouse; hover writes here too via setHover().
const openRow = ref<number | null>(null)
function setHover(i: number, o: boolean) {
  if (o) openRow.value = i
  else if (openRow.value === i) openRow.value = null
}
function onGraphKey(e: KeyboardEvent) {
  const n = commits.value.length
  if (!n) return
  // Open / close the focused row's hover card.
  if (e.key === 'l' || e.key === 'ArrowRight') {
    e.preventDefault()
    openRow.value = focusedRow.value
    ensureDetails(commits.value[focusedRow.value].hash)
    return
  }
  if (e.key === 'h' || e.key === 'ArrowLeft' || e.key === 'Escape') {
    if (openRow.value === null) return
    e.preventDefault()
    openRow.value = null
    return
  }
  let next = focusedRow.value
  switch (e.key) {
    case 'ArrowDown':
    case 'j':
      next = Math.min(n - 1, focusedRow.value + 1)
      break
    case 'ArrowUp':
    case 'k':
      next = Math.max(0, focusedRow.value - 1)
      break
    case 'Home':
      next = 0
      break
    case 'End':
      next = n - 1
      break
    case 'Enter':
    case ' ':
      e.preventDefault()
      toggleExpand(commits.value[focusedRow.value])
      return
    default:
      return
  }
  e.preventDefault()
  openRow.value = null // moving rows shouldn't leave a card open on the old one
  focusedRow.value = next
  ensureDetails(commits.value[next].hash)
  virtualizer.value.scrollToIndex(next, { align: 'auto' })
}

function onRowClick(i: number) {
  focusedRow.value = i
  scrollEl.value?.focus()
  toggleExpand(commits.value[i])
}

// Row heights change when commits expand/collapse or details arrive — re-measure.
watch(totalHeight, () => virtualizer.value.measure())

watch(virtualRows, (rows) => {
  const last = rows[rows.length - 1]
  if (!last) return
  if (last.index >= commits.value.length - 1 && hasNextPage.value && !isFetchingNextPage.value) {
    fetchNextPage()
  }
})

// ── Formatting helpers ──
function rel(ts: number): string {
  const diff = Date.now() / 1000 - ts
  const day = 86400
  if (diff < 3600) return `${Math.max(1, Math.floor(diff / 60))}m`
  if (diff < day) return `${Math.floor(diff / 3600)}h`
  if (diff < day * 30) return `${Math.floor(diff / day)}d`
  if (diff < day * 365) return `${Math.floor(diff / (day * 30))}mo`
  return `${Math.floor(diff / (day * 365))}y`
}
function pad2(n: number): string {
  return String(n).padStart(2, '0')
}
function relSuffix(ts: number): string {
  const d = new Date(ts * 1000)
  const diff = Date.now() - d.getTime()
  const day = 24 * 60 * 60 * 1000
  if (diff >= day * 30) return `${pad2(d.getMonth() + 1)}/${pad2(d.getDate())}`
  return `${pad2(d.getDate())}-${pad2(d.getHours())}`
}
const dfDate = new Intl.DateTimeFormat(undefined, { month: 'long', day: 'numeric', year: 'numeric' })
const dfTime = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' })
function absDate(ts: number): string {
  const d = new Date(ts * 1000)
  return `${dfDate.format(d)} at ${dfTime.format(d)}`
}

function splitPath(p: string): { name: string; dir: string } {
  const norm = p.replace(/\\/g, '/')
  const i = norm.lastIndexOf('/')
  return i === -1 ? { name: norm, dir: '' } : { name: norm.slice(i + 1), dir: norm.slice(0, i) }
}

// The lane/node colour for commit i — badges adopt it, like Git Graph.
function nodeColor(i: number): string {
  return layout.value.nodes[i]?.color ?? '#8b8b8b'
}
// Merge commits (2+ parents) render as a hollow ring; normal commits as a dot.
function isMerge(i: number): boolean {
  return (commits.value[i]?.parents.length ?? 0) >= 2
}

interface RefBadge {
  key: string
  name: string
  kind: string
  /** Remote name (e.g. "origin") collapsed onto a local branch of the same name. */
  remote?: string
}

/** Group refs the way Git Graph does: a local branch absorbs its matching
 *  remote into a sub-chip; remote-only refs and tags stand alone. */
function groupedRefs(refs: CommitRef[]): RefBadge[] {
  const out: RefBadge[] = []
  const remotes = refs.filter((r) => r.kind === 'remote')
  const used = new Set<string>()

  for (const r of refs) {
    if (r.kind !== 'head' && r.kind !== 'branch') continue
    const match = remotes.find((rm) => {
      const i = rm.name.indexOf('/')
      return i > 0 && rm.name.slice(i + 1) === r.name
    })
    let remote: string | undefined
    if (match) {
      used.add(match.name)
      remote = match.name.slice(0, match.name.indexOf('/'))
    }
    out.push({ key: r.kind + r.name, name: r.name, kind: r.kind, remote })
  }
  for (const rm of remotes) {
    if (!used.has(rm.name)) out.push({ key: 'r' + rm.name, name: rm.name, kind: 'remote' })
  }
  for (const r of refs) {
    if (r.kind === 'tag') out.push({ key: 't' + r.name, name: r.name, kind: 'tag' })
  }
  return out
}

// Iconify names (registered offline in @/lib/icons).
function refIcon(kind: string): string {
  return kind === 'tag' ? 'octicon:tag-16' : 'ion:md-git-branch'
}

function statusColor(letter: string): string {
  switch (letter) {
    case 'A':
    case 'C':
      return 'text-[#73c991]'
    case 'D':
      return 'text-[#c74e39]'
    case 'R':
      return 'text-[#6cb6ff]'
    case 'T':
      return 'text-[#c586c0]'
    case 'M':
    default:
      return 'text-[#e2c08d]'
  }
}

// Show the signed-in user's avatar only when the commit is plausibly theirs.
function isMe(c: Commit): boolean {
  const u = auth.user
  if (!u) return false
  return (
    u.verifiedEmails.includes(c.email) || c.author === u.name || c.author === u.login
  )
}
function isExternalCommit(c: Commit): boolean {
  return !!auth.user && !isMe(c)
}
function trianglePoints(x: number, y: number): string {
  const r = NODE_R + 1
  return `${x} ${y - r},${x + r} ${y + r},${x - r} ${y + r}`
}
function subjectTextStyle(i: number): Record<string, string> {
  const color = nodeColor(i)
  return {
    backgroundImage: `linear-gradient(90deg, color-mix(in srgb, ${color} 45%, var(--foreground)) 0%, var(--foreground) 18%, var(--foreground) 100%)`,
    backgroundClip: 'text',
    WebkitBackgroundClip: 'text',
    color: 'transparent',
  }
}
function initials(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((s) => s[0]?.toUpperCase() ?? '')
    .join('')
}

const copied = ref<string | null>(null)
async function copyHash(hash: string) {
  try {
    await navigator.clipboard?.writeText(hash)
    copied.value = hash
    setTimeout(() => {
      if (copied.value === hash) copied.value = null
    }, 1200)
  } catch {
    /* clipboard unavailable */
  }
}

function openCommit(hash: string) {
  if (props.remoteUrl) openExternal(`${props.remoteUrl}/commit/${hash}`)
}
</script>
<template>
  <div class="flex h-full min-h-0 flex-col">
    <p v-if="isPending" class="text-sm text-muted-foreground">Loading commits…</p>
    <p v-else-if="isError" class="text-sm text-destructive">
      {{ (error as { message?: string } | null)?.message ?? 'Failed to load commits' }}
    </p>
    <p v-else-if="commits.length === 0" class="text-sm text-muted-foreground"> No commits in this repository yet. </p>
    <div
      v-else
      ref="scrollEl"
      data-graph-list
      tabindex="0"
      role="listbox"
      aria-label="Commits"
      :aria-activedescendant="`commit-row-${focusedRow}`"
      class="no-scrollbar @container min-h-0 flex-1 overflow-auto rounded-md outline-none focus-visible:bg-muted/20"
      @keydown="onGraphKey">
      <div class="relative outline-none " :style="{ height: `${totalHeight}px` }">
        <!-- Graph layer (one SVG for all loaded commits) -->
        <svg
          class="pointer-events-none absolute left-0 top-0"
          :width="graphWidth"
          :height="totalHeight">
          <path
            v-for="e in edges"
            :key="e.key"
            :d="e.d"
            :stroke="e.color"
            fill="none"
            stroke-width="2"
            stroke-linecap="round" />
          <template v-for="(node, i) in layout.nodes" :key="i">
            <polygon
              v-if="isExternalCommit(commits[i])"
              :points="trianglePoints(xOf(node.col), yC(i))"
              :style="{ fill: node.color, stroke: 'var(--card)', strokeWidth: 1.5 }" />
            <!-- Merge: colored ring with a dark gap; else a solid dot. -->
            <circle
              v-else
              :cx="xOf(node.col)"
              :cy="yC(i)"
              :r="isMerge(i) ? NODE_R + 0.5 : NODE_R"
              :stroke-width="isMerge(i) ? 1.5 : 1.5"
              :style="{
                fill: isMerge(i) ? 'var(--card)' : node.color,
                stroke: isMerge(i) ? node.color : 'var(--card)',
              }" />
            <!-- Merge: colored center dot, making the donut/bullseye. -->
            <circle
              v-if="!isExternalCommit(commits[i]) && isMerge(i)"
              :cx="xOf(node.col)"
              :cy="yC(i)"
              :r="2"
              :style="{ fill: node.color }" />
          </template>
        </svg>
        <!-- Virtualized rows (commit + optional expanded file list) -->
        <div
          v-for="vrow in virtualRows"
          :key="vrow.index"
          class="absolute left-0 right-0 px-1"
          :style="{ transform: `translateY(${offsets[vrow.index]}px)` }">
          <HoverCardRoot
            :open-delay="180"
            :close-delay="80"
            :open="openRow === vrow.index"
            @update:open="(o) => setHover(vrow.index, o)">
            <HoverCardTrigger as-child>
              <div
                :id="`commit-row-${vrow.index}`"
                role="option"
                :aria-selected="focusedRow === vrow.index"
                class="flex cursor-pointer items-center hover:bg-accent/40 rounded-md outline-none"
                :class="[
                  expanded.has(commits[vrow.index].hash) ? 'bg-accent/50' : '',
                  focusedRow === vrow.index ? 'ring-1 ring-inset ring-primary/30' : '',
                ]"
                :style="{ height: `${ROW_H}px`, paddingLeft: `${rowIndent(vrow.index)}px` }"
                @click="onRowClick(vrow.index)"
                @pointerenter="ensureDetails(commits[vrow.index].hash)">
                <div class="flex min-w-0 flex-1 items-center gap-1.5 pr-3">
                  <span
                    v-for="b in groupedRefs(commits[vrow.index].refs)"
                    :key="b.key"
                    class="group/badge inline-flex shrink-0 items-stretch overflow-hidden rounded border bg-card text-tiny font-semibold leading-3.5"
                    :style="{ borderColor: nodeColor(vrow.index) }">
                    <span class="flex items-center px-0.5" :style="{ backgroundColor: nodeColor(vrow.index) }">
                      <Icon :icon="refIcon(b.kind)" class="size-3 text-card" />
                    </span>
                    <!-- Collapses to icon-only when the panel is narrow; hover re-expands. -->
                    <span
                      class="flex max-w-40 items-stretch overflow-hidden opacity-100 transition-[max-width,opacity] duration-200 @max-[380px]:max-w-0 @max-[380px]:opacity-0 @max-[380px]:group-hover/badge:max-w-40 @max-[380px]:group-hover/badge:opacity-100">
                      <span
                        class="flex items-center whitespace-nowrap px-1.5 text-foreground">{{ b.name }}</span>
                      <span
                        v-if="b.remote"
                        class="flex items-center whitespace-nowrap border-l border-muted-foreground/40 px-1 text-tinier! font-medium text-muted-foreground">
                        {{ b.remote }}
                      </span>
                    </span>
                  </span>
                  <span
                    class="truncate text-xs"
                    :style="subjectTextStyle(vrow.index)">
                    {{ commits[vrow.index].subject }}
                  </span>
                </div>
                <div class="flex shrink-0 items-center gap-2.5 pr-3 text-tiny text-muted-foreground">
                  <span>
                    {{ rel(commits[vrow.index].timestamp) }}
                    <span class="opacity-50 tabular-nums">({{ relSuffix(commits[vrow.index].timestamp) }})</span>
                  </span>
                </div>
              </div>
            </HoverCardTrigger>
            <HoverCardPortal>
              <HoverCardContent
                side="left"
                align="center"
                :side-offset="-60"
                :collision-padding="12"
                class="z-50 w-86 rounded-lg border border-border bg-popover p-3 text-popover-foreground shadow-xl outline-hidden data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95">
                <!-- author + date -->
                <div class="flex items-center gap-2">
                  <img
                    v-if="isMe(commits[vrow.index]) && auth.user"
                    :src="auth.user.avatarUrl"
                    :alt="commits[vrow.index].author"
                    class="h-5 w-5 rounded-full" />
                  <span
                    v-else
                    class="flex h-5 w-5 items-center justify-center rounded-full bg-primary/20 text-[9px] font-semibold text-primary">
                    {{ initials(commits[vrow.index].author) }}
                  </span>
                  <span class="text-sm font-semibold text-primary">
                    {{ commits[vrow.index].author }}
                  </span>
                  <span class="ml-auto flex items-center gap-1 text-[11px] text-muted-foreground">
                    <svg viewBox="0 0 16 16" class="h-3 w-3 fill-current" aria-hidden="true">
                      <path
                        d="M8 1.5a6.5 6.5 0 100 13 6.5 6.5 0 000-13zM8 3a.75.75 0 01.75.75V8l2.5 1.5a.75.75 0 11-.75 1.3l-2.87-1.72A.75.75 0 017.25 8.4V3.75A.75.75 0 018 3z" />
                    </svg>
                    {{ rel(commits[vrow.index].timestamp) }} ago </span>
                </div>
                <p class="mt-1 text-[11px] text-muted-foreground">
                  {{ absDate(commits[vrow.index].timestamp) }}
                </p>
                <!-- subject -->
                <p class="mt-2 text-sm font-medium leading-snug">
                  {{ commits[vrow.index].subject }}
                </p>
                <!-- numstat summary -->
                <p class="mt-2 text-xs">
                  <template v-if="details.get(commits[vrow.index].hash)">
                    <span class="text-foreground">
                      {{ details.get(commits[vrow.index].hash)!.filesChanged }}
                      <FileIcon name="file" :size="12" class=" inline-block mr-1 align-[-0.125em]" />
                    </span>
                    <span class="text-[#73c991] mr-0.5">{{ details.get(commits[vrow.index].hash)!.additions }}
                      +</span><span class="text-[#c74e39]">{{ details.get(commits[vrow.index].hash)!.deletions }}
                      −</span>
                  </template>
                  <span v-else class="text-muted-foreground">Loading changes…</span>
                </p>
                <!-- hash + GitHub -->
                <div class="mt-2 flex items-center gap-3 border-t border-border pt-2 text-tiny">
                  <button
                    class="flex items-center gap-1 font-mono text-muted-foreground hover:text-foreground"
                    title="Copy full hash"
                    @click="copyHash(commits[vrow.index].hash)">
                    <svg viewBox="0 0 16 16" class="size-2.5 fill-current" aria-hidden="true">
                      <path
                        d="M2 2.75A1.75 1.75 0 013.75 1h6.5A1.75 1.75 0 0112 2.75v1h-1.5v-1a.25.25 0 00-.25-.25h-6.5a.25.25 0 00-.25.25v8.5c0 .14.11.25.25.25h1v1.5h-1A1.75 1.75 0 012 11.25z" />
                      <path
                        d="M5.75 5A1.75 1.75 0 004 6.75v6.5c0 .97.78 1.75 1.75 1.75h6.5A1.75 1.75 0 0014 13.25v-6.5A1.75 1.75 0 0012.25 5zm-.25 1.75a.25.25 0 01.25-.25h6.5a.25.25 0 01.25.25v6.5a.25.25 0 01-.25.25h-6.5a.25.25 0 01-.25-.25z" />
                    </svg>
                    {{ commits[vrow.index].short }}
                    <span v-if="copied === commits[vrow.index].hash" class="text-[#73c991]">copied</span>
                  </button>
                  <button
                    v-if="props.remoteUrl"
                    class="flex items-center gap-1 text-sky-400 hover:underline"
                    @click="openCommit(commits[vrow.index].hash)">
                    <svg viewBox="0 0 16 16" class="size-2.5 fill-current" aria-hidden="true">
                      <path
                        d="M8 0C3.58 0 0 3.58 0 8a8 8 0 005.47 7.59c.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.5 7.5 0 014 0c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8 8 0 0016 8c0-4.42-3.58-8-8-8z" />
                    </svg> Open on GitHub </button>
                </div>
              </HoverCardContent>
            </HoverCardPortal>
          </HoverCardRoot>
          <!-- Expanded file list -->
          <div
            v-if="expanded.has(commits[vrow.index].hash)"
            class="pb-2"
            :style="{ paddingLeft: `${rowIndent(vrow.index)}px` }">
            <p
              v-if="!details.get(commits[vrow.index].hash)"
              class="flex items-center text-[12px] text-muted-foreground"
              :style="{ height: `${FILE_ROW_H}px` }"> Loading changes… </p>
            <p
              v-else-if="details.get(commits[vrow.index].hash)!.files.length === 0"
              class="flex items-center text-[12px] text-muted-foreground"
              :style="{ height: `${FILE_ROW_H}px` }"> No file changes (merge commit). </p>
            <ul v-else>
              <li
                v-for="f in details.get(commits[vrow.index].hash)!.files"
                :key="f.path"
                class="flex items-center gap-2 pr-3 hover:bg-accent/30"
                :style="{ height: `${FILE_ROW_H}px` }"
                :title="f.origPath ? `${f.origPath} → ${f.path}` : f.path">
                <FileIcon :path="f.path" :size="14" />
                <span class="shrink-0 truncate text-[12px]">{{ splitPath(f.path).name }}</span>
                <span class="min-w-0 flex-1 truncate text-[10px] text-muted-foreground/70">
                  {{ splitPath(f.path).dir }}
                </span>
                <span v-if="!f.binary" class="shrink-0 font-mono text-[10px]">
                  <span v-if="f.additions" class="text-[#73c991]">+{{ f.additions }}</span>
                  <span v-if="f.deletions" class="ml-1 text-[#c74e39]">−{{ f.deletions }}</span>
                </span>
                <span
                  class="w-4 shrink-0 text-center font-mono text-[12px] font-semibold"
                  :class="statusColor(f.status)">
                  {{ f.status }}
                </span>
              </li>
            </ul>
          </div>
        </div>
      </div>
    </div>
    <p v-if="isFetchingNextPage" class="mt-2 shrink-0 text-xs text-muted-foreground"> Loading more… </p>
  </div>
</template>
