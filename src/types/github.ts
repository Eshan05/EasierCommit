// Mirrors the serde shapes from the Rust `auth` module (camelCase).

export interface GithubUser {
  login: string
  name: string | null
  avatarUrl: string
  /** Verified emails on the account — used for the per-repo identity check. */
  verifiedEmails: string[]
  /** Account creation year — earliest selectable year for the heatmap. */
  createdYear: number
}

export interface AuthStatus {
  signedIn: boolean
  user: GithubUser | null
}

export interface DeviceStart {
  deviceCode: string
  userCode: string
  verificationUri: string
  expiresIn: number
  interval: number
}
