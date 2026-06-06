// Commit-graph lane assignment, grounded in the approach used by the Git Graph
// VS Code extension (mhutchie/vscode-git-graph): each commit gets a column +
// color; lanes keep a FIXED column for their whole life, so the only diagonals
// are at a lane's birth (branch) or where it reaches its target commit (merge).
//
// Output is per-row nodes plus per-gap segments, so the whole loaded graph can
// be drawn as one SVG behind a virtualized row list.

import type { Commit } from '@/types/commit'

// Git Graph's default branch palette.
export const PALETTE = [
  '#0085d9', '#d9008f', '#00d90a', '#d98500', '#a300d9', '#ff0000',
  '#00d9cc', '#e138e8', '#85d900', '#dc5b23', '#6f24d6', '#ffcc00',
]

export interface GraphNode {
  col: number
  color: string
}

export interface GraphSegment {
  fromCol: number
  toCol: number
  color: string
}

export interface GraphLayout {
  nodes: GraphNode[]
  /** gaps[i] = segments drawn between row i and row i+1. */
  gaps: GraphSegment[][]
  maxCol: number
}

interface Lane {
  target: string // hash this lane is routing down to
  col: number
  color: string
  bornRow: number
  bornFromCol: number // node column the lane emanated from (for its first gap)
}

function lowestFreeCol(lanes: Lane[]): number {
  const used = new Set(lanes.map((l) => l.col))
  let c = 0
  while (used.has(c)) c++
  return c
}

export function computeGraph(commits: Commit[]): GraphLayout {
  const nodes: GraphNode[] = []
  const snapshots: Lane[][] = [] // lanes state AFTER each row
  let lanes: Lane[] = []
  let colorCounter = 0
  let maxCol = 0

  commits.forEach((commit, i) => {
    const merging = lanes.filter((l) => l.target === commit.hash)

    let myCol: number
    let myColor: string
    if (merging.length > 0) {
      const primary = merging.reduce((a, b) => (a.col <= b.col ? a : b))
      myCol = primary.col
      myColor = primary.color
    } else {
      myCol = lowestFreeCol(lanes)
      myColor = PALETTE[colorCounter++ % PALETTE.length]
    }
    nodes.push({ col: myCol, color: myColor })
    maxCol = Math.max(maxCol, myCol)

    // All lanes that reached this commit end here.
    lanes = lanes.filter((l) => l.target !== commit.hash)

    // The first parent continues this lane's column/color; extra parents open
    // new lanes that emanate from this node.
    commit.parents.forEach((parent, k) => {
      if (k === 0) {
        lanes.push({ target: parent, col: myCol, color: myColor, bornRow: i, bornFromCol: myCol })
      } else {
        const col = lowestFreeCol(lanes)
        maxCol = Math.max(maxCol, col)
        lanes.push({
          target: parent,
          col,
          color: PALETTE[colorCounter++ % PALETTE.length],
          bornRow: i,
          bornFromCol: myCol,
        })
      }
    })

    snapshots.push(lanes.map((l) => ({ ...l })))
  })

  const gaps: GraphSegment[][] = []
  for (let i = 0; i < commits.length - 1; i++) {
    const lowerHash = commits[i + 1].hash
    const lowerNode = nodes[i + 1]
    const segs = snapshots[i].map((l) => ({
      // Diagonal at the top if the lane was just born here (branch out of node).
      fromCol: l.bornRow === i ? l.bornFromCol : l.col,
      // Diagonal at the bottom if the lane reaches the next commit (merge in).
      toCol: l.target === lowerHash ? lowerNode.col : l.col,
      color: l.color,
    }))
    gaps.push(segs)
  }

  return { nodes, gaps, maxCol }
}
