<script setup lang="ts">
import { ref } from 'vue'
import {
  getLocalTimeZone,
  parseDate,
  type DateValue,
} from '@internationalized/date'
import {
  AlertTriangle as LucideAlertTriangle,
  Calendar as LucideCalendar,
  Check as LucideCheck,
  ChevronDown as LucideChevronDown,
  ChevronUp as LucideChevronUp,
  File as LucideFile,
  GitCommitHorizontal as LucideGitCommit,
  Pencil as LucidePencil,
  Send as LucideSend,
  Trash2 as LucideTrash2,
  X as LucideX,
} from '@lucide/vue'
import { toast } from 'vue-sonner'

import { Button } from '@/components/ui/button'
import {
  InputGroup,
  InputGroupInput,
} from '@/components/ui/input-group'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { ScrollArea } from '@/components/ui/scroll-area'
import {
  Timeline,
  TimelineContent,
  TimelineDate,
  TimelineHeader,
  TimelineIndicator,
  TimelineItem,
  TimelineSeparator,
  TimelineTitle,
} from '@/components/ui/timeline'
import AdvancedCalendar from '@/components/derived/advanced-calendar/AdvanvedCalendar.vue'
import FileIcon from '@/features/icons/FileIcon.vue'
import { useQueueStore, type QueueFile, type QueueItem } from '@/stores/queue'

defineProps<{
  committing: boolean
  pushAfterCommit: boolean
  planDateLabel: (item: QueueItem) => string
  queueFileChanged: (repoPath: string, file: QueueFile) => boolean
}>()

const emit = defineEmits<{
  run: []
}>()

const queue = useQueueStore()
const draggedQueueId = ref<string | null>(null)
const editingQueueId = ref<string | null>(null)

const queuePreviewItems = [
  {
    id: 1,
    date: 'Draft',
    title: 'Queue a planned commit',
    description: 'Selected files, message, date, and time are captured as a commit snapshot.',
  },
  {
    id: 2,
    date: 'Run',
    title: 'Commit in order',
    description: 'Queued commits run top to bottom, then push when Push is enabled.',
  },
]

const dfPlan = new Intl.DateTimeFormat(undefined, {
  weekday: 'short', year: 'numeric', month: 'short', day: 'numeric',
})

function queueDateValue(item: QueueItem): DateValue {
  return parseDate(item.date)
}

function queueDateLabel(item: QueueItem): string {
  return dfPlan.format(parseDate(item.date).toDate(getLocalTimeZone()))
}

function updateQueueDate(itemId: string, value: DateValue) {
  queue.update(itemId, { date: value.toString() })
}

function updateQueueMessage(itemId: string, value: string | number) {
  queue.update(itemId, { message: String(value) })
}

function updateQueueTime(itemId: string, value: string | number) {
  queue.update(itemId, { time: String(value) })
}

function moveQueueItem(id: string, delta: number) {
  const index = queue.items.findIndex((item) => item.id === id)
  if (index < 0) return
  queue.move(id, index + delta)
}

function onQueueDrop(targetId: string) {
  const sourceId = draggedQueueId.value
  draggedQueueId.value = null
  if (!sourceId || sourceId === targetId) return
  const targetIndex = queue.items.findIndex((item) => item.id === targetId)
  queue.move(sourceId, targetIndex)
}

function removeQueuedFile(itemId: string, repoPath: string, filePath: string) {
  queue.removeFile(itemId, repoPath, filePath)
  toast.info('Removed queued file')
}
</script>
<template>
  <div v-if="queue.items.length" class="mt-2 flex flex-col gap-2 rounded-md p-1">
    <div class="flex items-center justify-between">
      <span class="text-tiny flex items-center gap-1 font-medium text-muted-foreground"> Queue ·
        {{ queue.totalCommits }}
        <LucideGitCommit class="size-3.5" />
      </span>
      <Button
        variant="ghost"
        size="xs"
        class="h-5 px-1.5 text-tiny"
        title="Clear queue"
        @click="queue.clear()"> Clear </Button>
    </div>
    <ScrollArea class="max-h-72">
      <Timeline :value="queue.items.length" class="py-1 pl-2 pr-1">
        <TimelineItem
          v-for="(item, index) in queue.items"
          :key="item.id"
          :step="index + 1"
          class="ms-6 text-xs not-last:pb-4"
          :class="draggedQueueId === item.id ? 'opacity-50' : ''"
          @dragover.prevent
          @drop="onQueueDrop(item.id)">
          <TimelineHeader>
            <TimelineSeparator
              class="bg-border group-data-[orientation=vertical]/timeline:-left-4 group-data-[orientation=vertical]/timeline:h-[calc(100%+1.25rem)]" />
            <TimelineDate class="mb-0 leading-3 text-[10px]">
              {{ planDateLabel(item) }}
            </TimelineDate>
            <TimelineTitle class="min-w-0 pr-8 text-xs">
              <span class="block truncate" :title="item.message">{{ item.message }}</span>
            </TimelineTitle>
            <TimelineIndicator
              class="size-3 cursor-grab border bg-background active:cursor-grabbing group-data-[orientation=vertical]/timeline:-left-4 group-data-[orientation=vertical]/timeline:top-3"
              draggable="true"
              title="Drag queued commit"
              @dragstart="draggedQueueId = item.id"
              @dragend="draggedQueueId = null" />
          </TimelineHeader>
          <TimelineContent class="text-xs">
            <div class="flex items-start gap-2">
              <div class="min-w-0 flex-1 flex flex-col gap-1.5">
                <template v-if="editingQueueId === item.id">
                  <InputGroup class="h-6">
                    <InputGroupInput
                      :model-value="item.message"
                      class="text-xs!"
                      placeholder="Message"
                      @update:model-value="updateQueueMessage(item.id, $event)" />
                  </InputGroup>
                  <div class="grid grid-cols-2 gap-1">
                    <Popover>
                      <PopoverTrigger as-child>
                        <Button variant="outline" class="h-6 min-w-0 justify-start gap-1.5 px-2 text-xs font-normal"
                          title="Edit queued date">
                          <LucideCalendar class="size-3 shrink-0 opacity-70" />
                          <span class="truncate">{{ queueDateLabel(item) }}</span>
                        </Button>
                      </PopoverTrigger>
                      <PopoverContent class="w-auto p-0" align="start">
                        <AdvancedCalendar
                          :model-value="queueDateValue(item)"
                          @update:model-value="(value) => updateQueueDate(item.id, value)" />
                      </PopoverContent>
                    </Popover>
                    <InputGroup class="h-6">
                      <InputGroupInput
                        :model-value="item.time"
                        class="text-xs!"
                        type="time"
                        step="1"
                        @update:model-value="updateQueueTime(item.id, $event)" />
                    </InputGroup>
                  </div>
                </template>
                <div v-else class="flex min-w-0 flex-col gap-0.5">
                  <p class="flex items-center gap-1 text-tiny text-muted-foreground">
                    <LucideFile class="size-3" />
                    <span class="truncate">
                      {{item.repos.map((repo) => repo.name).join(', ')}} ·
                      {{item.repos.reduce((n, repo) => n + repo.files.length, 0)}} file(s) </span>
                  </p>
                </div>
                <div class="flex flex-col gap-1">
                  <div v-for="repo in item.repos" :key="repo.path" class="flex flex-col gap-0.5">
                    <p class="flex min-w-0 items-center gap-1 text-tiny text-muted-foreground">
                      <FileIcon name="folder-git" :size="11" />
                      <span class="truncate">{{ repo.name }}</span>
                    </p>
                    <div
                      v-for="file in repo.files"
                      :key="file.path"
                      class="flex items-center gap-1 rounded px-1 py-0.5"
                      :class="queueFileChanged(repo.path, file) ? 'bg-amber-500/10 text-amber-300' : 'text-muted-foreground'">
                      <LucideAlertTriangle
                        v-if="queueFileChanged(repo.path, file)"
                        class="size-3 shrink-0"
                        aria-hidden="true" />
                      <LucideFile v-else class="size-3 shrink-0" aria-hidden="true" />
                      <span class="min-w-0 flex-1 truncate" :title="file.path">{{ file.path }}</span>
                      <Button
                        v-if="editingQueueId === item.id"
                        variant="ghost"
                        size="icon-xs"
                        class="size-5"
                        title="Remove file from this queued commit"
                        @click="removeQueuedFile(item.id, repo.path, file.path)">
                        <LucideX />
                      </Button>
                    </div>
                  </div>
                </div>
              </div>
              <div class="flex shrink-0 flex-col gap-0.5">
                <Button
                  variant="ghost"
                  size="icon-xs"
                  class="size-5"
                  :disabled="index === 0"
                  title="Move up"
                  @click="moveQueueItem(item.id, -1)">
                  <LucideChevronUp />
                </Button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  class="size-5"
                  :disabled="index === queue.items.length - 1"
                  title="Move down"
                  @click="moveQueueItem(item.id, 1)">
                  <LucideChevronDown />
                </Button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  class="size-5"
                  :title="editingQueueId === item.id ? 'Done editing' : 'Edit queued commit'"
                  @click="editingQueueId = editingQueueId === item.id ? null : item.id">
                  <LucideCheck v-if="editingQueueId === item.id" />
                  <LucidePencil v-else />
                </Button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  class="size-5"
                  title="Remove queued commit"
                  @click="queue.remove(item.id)">
                  <LucideTrash2 />
                </Button>
              </div>
            </div>
          </TimelineContent>
        </TimelineItem>
      </Timeline>
    </ScrollArea>
    <Button
      class="w-full"
      size="xs"
      :disabled="committing || queue.items.length === 0"
      :title="pushAfterCommit ? 'Run queue and push affected repos' : 'Run queue without pushing'"
      @click="emit('run')">
      <LucideSend class="size-3.5" />
      {{ committing ? 'Running…' : pushAfterCommit ? `Commit + Push (${queue.totalCommits})` : `Commit (${queue.totalCommits})` }}
    </Button>
  </div>
  <div v-else class="mt-2 overflow-hidden rounded-md border border-dashed border-border/80 bg-muted/20">
    <div class="flex items-center justify-between border-b border-border/70 px-2 py-1">
      <span class="text-tiny flex items-center gap-1 font-medium text-muted-foreground"> Queue preview
        <LucideGitCommit class="size-3.5" aria-hidden="true" />
      </span>
      <span class="rounded border border-border bg-background px-1.5 py-0.5 text-[10px] text-muted-foreground"> 0
        commits </span>
      <!-- WHY ARE YOU NOT USING BADGE WHEN IT IS LITERALLY THERE? THIS IS A PERFECT USE FOR BADGE, WHY SPAN? -->
    </div>
    <div class="pr-2 py-2.5">
      <!-- Left padding is already with timeline -->
      <Timeline :default-value="1" class="">
        <TimelineItem
          v-for="item in queuePreviewItems"
          :key="item.id"
          :step="item.id"
          class="ms-0 not-last:pb-3">
          <TimelineHeader>
            <TimelineSeparator
              class="bg-border group-data-[orientation=vertical]/timeline:-left-4 group-data-[orientation=vertical]/timeline:h-[calc(100%+1.25rem)]" />
            <TimelineDate class="mb-0 leading-3 text-[10px]">{{ item.date }}</TimelineDate>
            <TimelineTitle class="text-xs">{{ item.title }}</TimelineTitle>
            <TimelineIndicator
              class="size-2.5 border bg-background group-data-[orientation=vertical]/timeline:-left-4 group-data-[orientation=vertical]/timeline:top-2.5" />
          </TimelineHeader>
          <TimelineContent class="text-tiny">
            {{ item.description }}
            <div v-if="item.id === 1" class="mt-2 flex flex-col gap-1 rounded bg-muted/30 p-1.5">
              <p class="flex min-w-0 items-center gap-1 text-tiny text-muted-foreground">
                <FileIcon name="folder-git" :size="11" />
                <span class="truncate">Repository folder</span>
              </p>
              <p class="flex min-w-0 items-center gap-1 text-tiny text-muted-foreground/80">
                <LucideFile class="size-3 shrink-0" aria-hidden="true" />
                <span class="truncate">Selected files snapshot</span>
              </p>
            </div>
          </TimelineContent>
        </TimelineItem>
      </Timeline>
    </div>
  </div>
</template>
