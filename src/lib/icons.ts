// Offline Iconify registration — register every icon name we use so @iconify/vue
// never hits the network (important for a desktop app). Import this once in main.ts.
import { addCollection, addIcon } from '@iconify/vue'
import carbonIcons from '@iconify-json/carbon/icons.json'
import gitBranch from '@iconify-icons/ion/md-git-branch'
import tag from '@iconify-icons/octicon/tag-16'
import changeCatalog from '@iconify-icons/carbon/change-catalog'
import folder from '@iconify-icons/carbon/folder'
import listNumbered from '@iconify-icons/carbon/list-numbered'
import logout from '@iconify-icons/carbon/logout'
import sortAscending from '@iconify-icons/carbon/sort-ascending'
import stringText from '@iconify-icons/carbon/string-text'
import time from '@iconify-icons/carbon/time'
import listNumbers from '@iconify-icons/ph/list-numbers'

addCollection(carbonIcons)
addIcon('ion:md-git-branch', gitBranch)
addIcon('octicon:tag-16', tag)
addIcon('carbon:change-catalog', changeCatalog)
addIcon('carbon:folder', folder)
addIcon('carbon:list-numbered', listNumbered)
addIcon('carbon:logout', logout)
addIcon('carbon:sort-ascending', sortAscending)
addIcon('carbon:string-text', stringText)
addIcon('carbon:time', time)
addIcon('ph:list-numbers', listNumbers)
