<script setup lang="ts">
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogTitle,
} from '@/components/ui/dialog'
import { SHORTCUTS } from '@/features/shortcuts/shortcuts'

defineProps<{ open: boolean }>()

const emit = defineEmits<{
  'update:open': [open: boolean]
}>()
</script>

<template>
  <Dialog
    :open="open"
    @update:open="emit('update:open', $event)"
  >
    <DialogContent
      :show-close-button="false"
      class="flex max-h-[76vh] w-[min(640px,calc(100vw-2rem))] max-w-none flex-col overflow-hidden rounded-lg border border-border p-0 shadow-2xl sm:max-w-none"
    >
      <div class="flex shrink-0 items-center justify-between gap-3 border-b border-border px-3 py-2">
        <div>
          <DialogTitle class="text-xs font-semibold">Keyboard Shortcuts</DialogTitle>
          <p class="mt-0.5 text-[11px] text-muted-foreground">
            Press
            <kbd class="rounded border border-border bg-muted px-1 font-mono text-[9px]">?</kbd>
            outside text fields.
          </p>
        </div>
        <DialogClose
          class="rounded-md px-2 py-0.5 text-[11px] text-muted-foreground hover:bg-accent hover:text-foreground"
        >
          Close
        </DialogClose>
      </div>
      <div class="no-scrollbar min-h-0 overflow-y-auto p-3 sm:columns-2 sm:gap-2">
        <section
          v-for="section in SHORTCUTS"
          :key="section.group"
          class="mb-2 break-inside-avoid rounded-md border border-border bg-card/60 p-2"
        >
          <h2 class="mb-1.5 text-tiny font-semibold text-primary">
            {{ section.group }}
          </h2>
          <ul class="space-y-1">
            <li
              v-for="item in section.items"
              :key="`${section.group}-${item.label}`"
              class="flex items-start justify-between gap-2 text-[11px] leading-4"
            >
              <span class="text-muted-foreground">{{ item.label }}</span>
              <span class="flex shrink-0 flex-wrap justify-end gap-0.5">
                <kbd
                  v-for="key in item.keys"
                  :key="key"
                  class="min-w-4 rounded border border-border bg-muted px-1 text-center font-mono text-[9px] leading-3.5 text-foreground shadow-sm"
                >
                  {{ key }}
                </kbd>
              </span>
            </li>
          </ul>
        </section>
      </div>
    </DialogContent>
  </Dialog>
</template>
