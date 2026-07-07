// The single seam between the Vue app and the Rust backend.
// Every `invoke()` call lives here, wrapped in a typed function, so the
// IPC contract is auditable in one place.
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { openPath, openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import type {
  BackdatedCommitArgs,
  CommitResult,
  PushArgs,
  PushResult,
  RepoInfo,
} from '@/types/git'
import type { AuthStatus, DeviceStart } from '@/types/github'
import type { ContributionCalendar } from '@/types/contributions'
import type { Commit, CommitDetails } from '@/types/commit'

/** Native multi-select folder picker. Returns absolute paths ([] if cancelled). */
export async function pickFolders(): Promise<string[]> {
  const selection = await open({
    directory: true,
    multiple: true,
    title: 'Open repositories',
  })
  if (!selection) return []
  return Array.isArray(selection) ? selection : [selection]
}

/** git --version probe — useful for onboarding / "is git installed?" checks. */
export function gitAvailable(): Promise<string> {
  return invoke<string>('git_available')
}

export function scanRepo(path: string): Promise<RepoInfo> {
  return invoke<RepoInfo>('scan_repo', { path })
}

export function stageChange(repo: string, path: string): Promise<void> {
  return invoke<void>('stage_change', { repo, path })
}

export function unstageChange(repo: string, path: string): Promise<void> {
  return invoke<void>('unstage_change', { repo, path })
}

export function backdatedCommit(args: BackdatedCommitArgs): Promise<CommitResult> {
  return invoke<CommitResult>('backdated_commit', { args })
}

export function push(args: PushArgs): Promise<PushResult> {
  return invoke<PushResult>('push', { args })
}

// ── Auth (GitHub Device Flow). The token lives only in Rust/the keychain. ──

export function authStatus(): Promise<AuthStatus> {
  return invoke<AuthStatus>('auth_status')
}

export function startDeviceFlow(): Promise<DeviceStart> {
  return invoke<DeviceStart>('start_device_flow')
}

export function pollDeviceFlow(args: {
  deviceCode: string
  interval: number
}): Promise<AuthStatus> {
  return invoke<AuthStatus>('poll_device_flow', { args })
}

export function signOut(): Promise<void> {
  return invoke<void>('sign_out')
}

export function openExternal(url: string): Promise<void> {
  return openUrl(url)
}

export function openNativePath(path: string): Promise<void> {
  return openPath(path)
}

export function revealNativePath(path: string): Promise<void> {
  return revealItemInDir(path)
}

// ── GitHub data (routed through Rust → gh CLI or token). ──

export function contributionCalendar(year?: number): Promise<ContributionCalendar> {
  return invoke<ContributionCalendar>('contribution_calendar', { year: year ?? null })
}

export function commitLog(repo: string, limit: number, skip: number): Promise<Commit[]> {
  return invoke<Commit[]>('git_log', { repo, limit, skip })
}

export function commitDetails(repo: string, hash: string): Promise<CommitDetails> {
  return invoke<CommitDetails>('commit_details', { repo, hash })
}
