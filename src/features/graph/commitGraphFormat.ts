import type { CommitRef } from '@/types/commit'

export interface RefBadge {
  key: string
  name: string
  kind: string
  /** Remote name (e.g. "origin") collapsed onto a local branch of the same name. */
  remote?: string
}

export function rel(ts: number): string {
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

export function relSuffix(ts: number): string {
  const d = new Date(ts * 1000)
  const diff = Date.now() - d.getTime()
  const day = 24 * 60 * 60 * 1000
  if (diff >= day * 30) return `${pad2(d.getMonth() + 1)}/${pad2(d.getDate())}`
  return `${pad2(d.getDate())}-${pad2(d.getHours())}`
}

const dfDate = new Intl.DateTimeFormat(undefined, { month: 'long', day: 'numeric', year: 'numeric' })
const dfTime = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' })

export function absDate(ts: number): string {
  const d = new Date(ts * 1000)
  return `${dfDate.format(d)} at ${dfTime.format(d)}`
}

export function splitPath(p: string): { name: string; dir: string } {
  const norm = p.replace(/\\/g, '/')
  const i = norm.lastIndexOf('/')
  return i === -1 ? { name: norm, dir: '' } : { name: norm.slice(i + 1), dir: norm.slice(0, i) }
}

/** Group refs the way Git Graph does: a local branch absorbs its matching
 *  remote into a sub-chip; remote-only refs and tags stand alone. */
export function groupedRefs(refs: CommitRef[]): RefBadge[] {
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

export function refIcon(kind: string): string {
  return kind === 'tag' ? 'octicon:tag-16' : 'ion:md-git-branch'
}

export function statusColor(letter: string): string {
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

export function trianglePoints(x: number, y: number, r: number): string {
  return `${x} ${y - r},${x + r} ${y + r},${x - r} ${y + r}`
}

export function subjectTextStyle(color: string): Record<string, string> {
  return {
    backgroundImage: `linear-gradient(90deg, color-mix(in srgb, ${color} 45%, var(--foreground)) 0%, var(--foreground) 18%, var(--foreground) 100%)`,
    backgroundClip: 'text',
    WebkitBackgroundClip: 'text',
    color: 'transparent',
  }
}

export function initials(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((s) => s[0]?.toUpperCase() ?? '')
    .join('')
}
