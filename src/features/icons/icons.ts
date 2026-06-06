import {
  getIconUrlByName,
  getIconUrlForFilePath,
  type MaterialIcon,
} from 'vscode-material-icons'

/** Where vite-plugin-static-copy mirrors the Material Icon Theme SVGs. */
export const ICONS_BASE = '/material-icons'

/** Resolve a file path (relative is fine) to a Material icon SVG URL. */
export function fileIconUrl(path: string): string {
  return getIconUrlForFilePath(path, ICONS_BASE)
}

/** Resolve a known icon name (e.g. 'folder', 'git') to its SVG URL. */
export function namedIconUrl(name: MaterialIcon): string {
  return getIconUrlByName(name, ICONS_BASE)
}
