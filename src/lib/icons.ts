// Offline Iconify registration — register every icon name we use so @iconify/vue
// never hits the network (important for a desktop app). Import this once in main.ts.
import { addIcon } from '@iconify/vue'
import gitBranch from '@iconify-icons/ion/md-git-branch'
import tag from '@iconify-icons/octicon/tag-16'
import logout from '@iconify-icons/carbon/logout'

addIcon('ion:md-git-branch', gitBranch)
addIcon('octicon:tag-16', tag)
addIcon('carbon:logout', logout)
