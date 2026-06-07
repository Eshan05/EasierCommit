export interface ShortcutSection {
  group: string
  items: { keys: string[]; label: string }[]
}

export const SHORTCUTS: ShortcutSection[] = [
  {
    group: 'Global',
    items: [
      { keys: ['?'], label: 'Open shortcuts' },
      { keys: ['Alt', '1'], label: 'Focus heatmap' },
      { keys: ['Alt', '2'], label: 'Focus commit graph' },
      { keys: ['Alt', '3'], label: 'Focus source control' },
      { keys: ['Alt', '4'], label: 'Focus composer' },
      { keys: ['Alt', 'R'], label: 'Open repo picker' },
      { keys: ['Ctrl', '1-9'], label: 'Switch active repo' },
      { keys: ['/'], label: 'Focus file filter' },
    ],
  },
  {
    group: 'Sort',
    items: [
      { keys: ['1-6'], label: 'Cycle SC sort when file list is focused' },
    ],
  },
  {
    group: 'Commit Graph',
    items: [
      { keys: ['↑', '↓'], label: 'Move focused commit' },
      { keys: ['Home', 'End'], label: 'Jump to first or last loaded commit' },
      { keys: ['Enter'], label: 'Expand commit files' },
      { keys: ['Space'], label: 'Expand commit files' },
      { keys: ['L', '→'], label: 'Open commit hover card' },
      { keys: ['H', '←'], label: 'Close commit hover card' },
      { keys: ['Esc'], label: 'Close commit hover card' },
    ],
  },
  {
    group: 'Heatmap',
    items: [
      { keys: ['←', '→', '↑', '↓'], label: 'Move between days' },
      { keys: ['Enter'], label: 'Use day for commit date' },
      { keys: ['Space'], label: 'Use day for commit date' },
    ],
  },
  {
    group: 'Source Control',
    items: [
      { keys: ['Esc'], label: 'Clear file filter' },
      { keys: ['↑', '↓'], label: 'Move through files' },
      { keys: ['Shift', '↑/↓'], label: 'Select range' },
      { keys: ['Enter'], label: 'Toggle selected file' },
      { keys: ['Space'], label: 'Toggle selected file' },
    ],
  },
  {
    group: 'Composer',
    items: [
      { keys: ['Ctrl', 'Enter'], label: 'Commit current draft' },
      { keys: ['Ctrl', 'Shift', 'Enter'], label: 'Queue current draft' },
    ],
  },
]
