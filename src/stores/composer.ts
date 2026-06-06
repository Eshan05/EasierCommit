import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

function pad(n: number): string {
  return String(n).padStart(2, '0')
}

function defaultDate(): string {
  const d = new Date()
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}

function defaultTime(): string {
  const d = new Date()
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
}

/** Shared backdated-commit draft, so a heatmap cell click can set the date. */
export const useComposerStore = defineStore('composer', () => {
  /** Calendar day, "YYYY-MM-DD". */
  const date = ref(defaultDate())
  /** Time of day with seconds, "HH:mm:ss". */
  const time = ref(defaultTime())
  const message = ref('')

  /** Combined local datetime, "YYYY-MM-DDTHH:mm:ss" (no offset — added at commit). */
  const datetime = computed(() => `${date.value}T${time.value}`)

  /** Set the calendar day from a "YYYY-MM-DD" string (heatmap/calendar click). */
  function setDate(d: string) {
    date.value = d
  }

  return { date, time, message, datetime, setDate }
})
