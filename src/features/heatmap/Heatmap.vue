<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import {
  TooltipContent,
  TooltipPortal,
  TooltipProvider,
  TooltipRoot,
  TooltipTrigger,
} from 'reka-ui'

import { useAuthStore } from '@/stores/auth'
import { useComposerStore } from '@/stores/composer'
import { useCommitPreviewStore } from '@/stores/commitPreview'
import { useContributions } from './useContributions'
import { LEVEL_COLORS } from './levels'
import type { ContributionDay } from '@/types/contributions'

import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { registerShortcutTarget } from '@/features/shortcuts/focusRegistry'

const CELL = 12 // px
const GAP = 3 // px
const PITCH = CELL + GAP // distance between column/row starts
const MONTHS = [
  'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun',
  'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec',
]
const WEEKDAY_LABELS: Record<number, string> = { 1: 'Mon', 3: 'Wed', 5: 'Fri' }

const auth = useAuthStore()
const composer = useComposerStore()
const commitPreview = useCommitPreviewStore()

const currentYear = new Date().getFullYear()
const years = computed(() => {
  const earliest = auth.user?.createdYear || currentYear
  const list: number[] = []
  for (let y = currentYear; y >= earliest; y--) list.push(y)
  return list
})

const selectedYear = ref<number | null>(currentYear)
const { data, isPending, isError, error } = useContributions(selectedYear)

/** The day currently targeted by the commit composer (for the ring). */
const selectedDate = computed(() => composer.datetime.split('T')[0])
const hoveredCommitDate = computed(() => commitPreview.hoveredDate)
const hoveredCommitYear = computed(() => commitPreview.hoveredYear)

// Fixed 7-row columns so partial weeks align to the correct weekday rows.
const columns = computed<(ContributionDay | null)[][]>(() => {
  if (!data.value) return []
  return data.value.weeks.map((week) => {
    const col: (ContributionDay | null)[] = Array(7).fill(null)
    for (const day of week.days) col[day.weekday] = day
    return col
  })
})

// One month label at the first column where the month changes.
const monthLabels = computed<{ ci: number; label: string }[]>(() => {
  const labels: { ci: number; label: string }[] = []
  let prevMonth = -1
  columns.value.forEach((col, ci) => {
    const first = col.find((d): d is ContributionDay => d !== null)
    if (!first) return
    const month = Number(first.date.slice(5, 7)) - 1
    if (month !== prevMonth) {
      labels.push({ ci, label: MONTHS[month] })
      prevMonth = month
    }
  })
  return labels
})

const gridWidth = computed(() => `${columns.value.length * PITCH}px`)

const levelBounds = computed(() => {
  const bounds = LEVEL_COLORS.map(() => ({ min: Number.POSITIVE_INFINITY, max: 0 }))

  for (const week of data.value?.weeks ?? []) {
    for (const day of week.days) {
      const entry = bounds[day.level]
      entry.min = Math.min(entry.min, day.count)
      entry.max = Math.max(entry.max, day.count)
    }
  }

  return bounds.map(({ min, max }) => ({
    min: Number.isFinite(min) ? min : 0,
    max,
  }))
})

function formatCommitCount(count: number): string {
  return count === 1 ? '1 commit' : `${count} commits`
}

function commitsToNextLevel(day: ContributionDay): string {
  if (day.level >= LEVEL_COLORS.length - 1) return 'Top level'

  const nextLevel = levelBounds.value[day.level + 1]
  if (!nextLevel || nextLevel.min === 0) return 'Top level'

  const remaining = Math.max(0, nextLevel.min - day.count)
  return remaining === 1 ? '1 commit to next level' : `${remaining} commits to next`
}

function nextLevelColor(day: ContributionDay): string {
  return LEVEL_COLORS[Math.min(day.level + 1, LEVEL_COLORS.length - 1)]
}

const levelLegend = computed(() => {
  const countsByLevel = new Map<number, number[]>()

  for (const week of data.value?.weeks ?? []) {
    for (const day of week.days) {
      const counts = countsByLevel.get(day.level) ?? []
      counts.push(day.count)
      countsByLevel.set(day.level, counts)
    }
  }

  return LEVEL_COLORS.map((color, level) => {
    const counts = countsByLevel.get(level) ?? []
    const min = counts.length ? Math.min(...counts) : 0
    const max = counts.length ? Math.max(...counts) : 0

    return {
      color,
      level,
      label: min === max ? formatCommitCount(min) : `${min}–${max} commits`,
    }
  })
})

// ── Keyboard nav: roving focus over the day cells ──
type Cell = { ci: number; wd: number }
const focused = ref<Cell | null>(null)
const dayAt = (ci: number, wd: number) => columns.value[ci]?.[wd] ?? null
const cellElements = new Map<string, HTMLElement>()
const cellKey = (ci: number, wd: number) => `${ci}-${wd}`

function setCellElement(key: string, el: unknown) {
  if (el instanceof HTMLElement) cellElements.set(key, el)
  else cellElements.delete(key)
}

const firstCell = computed<Cell | null>(() => {
  for (let ci = 0; ci < columns.value.length; ci++)
    for (let wd = 0; wd < 7; wd++) if (columns.value[ci][wd]) return { ci, wd }
  return null
})
const selectedCell = computed<Cell | null>(() => {
  for (let ci = 0; ci < columns.value.length; ci++)
    for (let wd = 0; wd < 7; wd++)
      if (columns.value[ci][wd]?.date === selectedDate.value) return { ci, wd }
  return null
})
// The single tab-stop: the focused cell, else the selected day, else the first.
const activeCell = computed(() => focused.value ?? selectedCell.value ?? firstCell.value)
const isActive = (ci: number, wd: number) =>
  activeCell.value?.ci === ci && activeCell.value?.wd === wd

registerShortcutTarget('heatmap', () => {
  const cell = activeCell.value
  return cell ? cellElements.get(cellKey(cell.ci, cell.wd)) : null
})

// Step in a direction, skipping empty cells.
function step(ci: number, wd: number, dci: number, dwd: number): Cell | null {
  let c = ci + dci
  let w = wd + dwd
  while (c >= 0 && c < columns.value.length && w >= 0 && w < 7) {
    if (columns.value[c][w]) return { ci: c, wd: w }
    c += dci
    w += dwd
  }
  return null
}
function focusCell(t: Cell) {
  focused.value = t
  nextTick(() => {
    cellElements.get(cellKey(t.ci, t.wd))?.focus()
  })
}
// Crossing the left/right edge jumps to the adjacent year and lands on the
// opposite edge, so navigation feels continuous across years.
const pendingEdge = ref<{ side: 'start' | 'end'; wd: number } | null>(null)
function gotoYear(delta: number, side: 'start' | 'end', wd: number): boolean {
  const target = (selectedYear.value ?? currentYear) + delta
  const earliest = auth.user?.createdYear || currentYear
  if (target < earliest || target > currentYear) return false
  selectedYear.value = target
  pendingEdge.value = { side, wd }
  return true
}
function findFromEdge(
  cols: (ContributionDay | null)[][],
  startCi: number,
  dci: number,
  wd: number,
): Cell | null {
  for (let c = startCi; c >= 0 && c < cols.length; c += dci)
    if (cols[c][wd]) return { ci: c, wd }
  for (let c = startCi; c >= 0 && c < cols.length; c += dci)
    for (let w = 0; w < 7; w++) if (cols[c][w]) return { ci: c, wd: w }
  return null
}
// When the new year's grid arrives, focus the requested edge.
watch(columns, (cols) => {
  if (!pendingEdge.value || !cols.length) return
  const { side, wd } = pendingEdge.value
  pendingEdge.value = null
  const t =
    side === 'start'
      ? findFromEdge(cols, 0, 1, wd)
      : findFromEdge(cols, cols.length - 1, -1, wd)
  if (t) focusCell(t)
})

function onCellKey(e: KeyboardEvent, ci: number, wd: number) {
  let t: Cell | null = null
  switch (e.key) {
    case 'ArrowRight':
      t = step(ci, wd, 1, 0)
      if (!t) { e.preventDefault(); gotoYear(1, 'start', wd); return }
      break
    case 'ArrowLeft':
      t = step(ci, wd, -1, 0)
      if (!t) { e.preventDefault(); gotoYear(-1, 'end', wd); return }
      break
    case 'ArrowDown': t = step(ci, wd, 0, 1); break
    case 'ArrowUp': t = step(ci, wd, 0, -1); break
    case 'Enter':
    case ' ': {
      e.preventDefault()
      const d = dayAt(ci, wd)
      if (d) composer.setDate(d.date)
      return
    }
    default:
      return
  }
  if (t) {
    e.preventDefault()
    focusCell(t)
  }
}

function tooltip(day: ContributionDay): string {
  const n = day.count === 1 ? '1 contribution' : `${day.count} contributions`
  const [year, month, date] = day.date.split('-').map(Number)
  const dateObj = new Date(year, month - 1, date)
  // const weekday = new Intl.DateTimeFormat('en-US', { weekday: 'short' }).format(dateObj) MIGHT REQUIRE LATER, DO NOT DELETE
  const monthName = new Intl.DateTimeFormat('en-US', { month: 'long' }).format(dateObj)
  const suffix = (() => {
    const v = date % 100
    if (v >= 11 && v <= 13) return 'th'
    switch (date % 10) {
      case 1:
        return 'st'
      case 2:
        return 'nd'
      case 3:
        return 'rd'
      default:
        return 'th'
    }
  })()
  // return `${n} on ${weekday}, ${monthName} ${date}${suffix}`
  return `${n} on ${monthName} ${date}${suffix}`
}
</script>
<template>
  <section class="mx-auto w-fit max-w-full min-w-0">
    <div class="mb-3 flex items-center justify-between gap-4">
      <p class="text-sm text-muted-foreground">
        <template v-if="data">
          {{ data.totalContributions.toLocaleString() }}
          <Popover>
            <PopoverTrigger as-child>
              <Button variant="link" size="none" class="hover:underline"> contributions </Button>
            </PopoverTrigger>
            <PopoverContent class="w-26">
              <ul class="text-xs! text-popover-foreground">
                <li v-for="level in levelLegend" :key="level.level"
                  class="flex items-center gap-2 px-1 py-0.5 rounded-md hover:bg-muted/50">
                  <span
                    class="shrink-0 rounded-[2px] outline-none me-0.5"
                    :style="{
                      width: `${CELL}px`,
                      height: `${CELL}px`,
                      backgroundColor: level.color,
                    }" />
                  <span class="tabular-nums">{{ level.label.replace(/ commits?$/, '') }}</span>
                </li>
              </ul>
            </PopoverContent>
          </Popover> in {{ selectedYear }}
        </template>
        <template v-else>&nbsp;</template>
      </p>
      <div class="flex gap-1">
        <button
          v-for="y in years"
          :key="y"
          class="relative rounded-md py-1 pl-3.5 pr-2 text-xs transition"
          :class="[
            y === selectedYear
              ? 'bg-primary text-primary-foreground'
              : 'text-muted-foreground hover:bg-accent',
          ]"
          @click="selectedYear = y">
          <span
            v-if="y === hoveredCommitYear"
            class="commit-preview-year-dot"
            aria-hidden="true" />
          {{ y }}
        </button>
      </div>
    </div>
    <div v-if="isPending" class="text-sm text-muted-foreground">Loading contributions…</div>
    <div v-else-if="isError" class="text-sm text-destructive">
      {{ (error as { message?: string } | null)?.message ?? 'Failed to load contributions' }}
    </div>
    <div v-else-if="data" class="flex min-w-0 gap-1.5 no-scrollbar!">
      <!-- Weekday labels (Mon / Wed / Fri), offset below the month row -->
      <div class="flex shrink-0 flex-col gap-0.75" :style="{ paddingTop: `${PITCH}px` }">
        <div
          v-for="wd in 7"
          :key="wd"
          class="text-[9px] text-muted-foreground"
          :style="{ height: `${CELL}px`, lineHeight: `${CELL}px` }">
          {{ WEEKDAY_LABELS[wd - 1] ?? '' }}
        </div>
      </div>
      <!-- Month labels + grid -->
      <div class="min-w-0 flex-1 overflow-x-auto pb-2 no-scrollbar">
        <div class="relative" :style="{ width: gridWidth, height: `${PITCH}px` }">
          <span
            v-for="m in monthLabels"
            :key="m.ci"
            class="absolute top-0 text-[9px] text-muted-foreground"
            :style="{ left: `${m.ci * PITCH}px` }">
            {{ m.label }}
          </span>
        </div>
        <TooltipProvider :delay-duration="80" :skip-delay-duration="200">
          <div class="flex gap-0.75">
            <div v-for="(col, ci) in columns" :key="ci" class="flex flex-col gap-0.75">
              <template v-for="(day, wd) in col" :key="wd">
                <TooltipRoot v-if="day">
                  <TooltipTrigger as-child>
                    <button
                      type="button"
                      :ref="(el) => setCellElement(cellKey(ci, wd), el)"
                      :data-cell="cellKey(ci, wd)"
                      :tabindex="isActive(ci, wd) ? 0 : -1"
                      class="relative rounded-[2px] outline-none transition-shadow focus-visible:ring-1 focus-visible:ring-foreground"
                      :class="[
                        day.date === selectedDate ? 'ring-1 ring-foreground' : '',
                        day.date === hoveredCommitDate ? 'commit-preview-cell' : '',
                      ]"
                      :style="{
                        width: `${CELL}px`,
                        height: `${CELL}px`,
                        backgroundColor: LEVEL_COLORS[day.level],
                      }"
                      @click="composer.setDate(day.date)"
                      @focus="focused = { ci, wd }"
                      @keydown="onCellKey($event, ci, wd)">
                      <span
                        v-if="day.date === hoveredCommitDate"
                        class="commit-preview-cell-dot"
                        aria-hidden="true" />
                    </button>
                  </TooltipTrigger>
                  <TooltipPortal>
                    <TooltipContent
                      :side-offset="4"
                      class="z-50 rounded-md border border-border bg-popover px-2 py-1 text-xs text-popover-foreground shadow-md">
                      <p>{{ tooltip(day) }}</p>
                      <p class="flex items-center gap-2 text-[11px] text-muted-foreground">
                        <span>{{ commitsToNextLevel(day) }}</span>
                        <span class="ml-auto flex items-center gap-1">
                          <span
                            class="h-2.5 w-2.5 shrink-0 rounded-[2px] border border-border"
                            :style="{ backgroundColor: LEVEL_COLORS[day.level] }" />
                          <span class="text-tiny leading-none">→</span>
                          <span
                            class="h-2.5 w-2.5 shrink-0 rounded-[2px] border border-border"
                            :style="{ backgroundColor: nextLevelColor(day) }" />
                        </span>
                      </p>
                    </TooltipContent>
                  </TooltipPortal>
                </TooltipRoot>
                <div
                  v-else
                  class="rounded-[2px]"
                  :style="{ width: `${CELL}px`, height: `${CELL}px` }" />
              </template>
            </div>
          </div>
        </TooltipProvider>
      </div>
    </div>
  </section>
</template>
<style scoped>
.commit-preview-year-dot {
  position: absolute;
  left: 5px;
  top: 50%;
  width: 4px;
  height: 4px;
  box-sizing: border-box;
  border: 1px solid #6cb6ff;
  border-radius: 999px;
  background: #6cb6ff;
  transform: translateY(-50%);
  pointer-events: none;
}

.commit-preview-cell {
  box-shadow:
    0 0 0 1px color-mix(in srgb, var(--foreground) 82%, transparent),
    0 0 0 3px color-mix(in srgb, var(--foreground) 18%, transparent);
}

.commit-preview-cell-dot {
  position: absolute;
  left: 50%;
  top: 50%;
  width: 5px;
  height: 5px;
  box-sizing: border-box;
  border: 1px solid color-mix(in srgb, var(--foreground) 88%, transparent);
  border-radius: 999px;
  background: #6cb6ff;
  transform: translate(-50%, -50%);
  pointer-events: none;
}
</style>
