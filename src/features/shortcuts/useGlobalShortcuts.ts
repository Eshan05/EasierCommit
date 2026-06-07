import { onBeforeUnmount, onMounted } from 'vue'

import { useWorkspaceStore } from '@/stores/workspace'
import { focusShortcutTarget } from './focusRegistry'

interface GlobalShortcutOptions {
  openShortcuts: () => void
  openRepoPicker: () => void
}

function isTyping(e: KeyboardEvent): boolean {
  const t = e.target as HTMLElement | null
  return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)
}

export function useGlobalShortcuts(options: GlobalShortcutOptions) {
  const ws = useWorkspaceStore()

  function onKeydown(e: KeyboardEvent) {
    if (e.key === '?' && !isTyping(e)) {
      e.preventDefault()
      options.openShortcuts()
      return
    }

    if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.key.toLowerCase() === 'r') {
      e.preventDefault()
      options.openRepoPicker()
      return
    }

    if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && ['1', '2', '3', '4'].includes(e.key)) {
      const map = { '1': 'heatmap', '2': 'graph', '3': 'sc', '4': 'composer' } as const
      e.preventDefault()
      focusShortcutTarget(map[e.key as keyof typeof map])
      return
    }

    if (e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
      const repo = ws.repos[Number(e.key) - 1]
      if (repo) {
        e.preventDefault()
        ws.setActive(repo.path)
      }
      return
    }

    if (e.key === '/' && !isTyping(e)) {
      if (focusShortcutTarget('sc-filter')) e.preventDefault()
    }
  }

  onMounted(() => window.addEventListener('keydown', onKeydown))
  onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
}
