import type { Agent } from './types'
import type { SavedNav, SavedTab } from './terminals'
import type { SavedViewTab } from './viewTabs'

/** Restore a concrete view or terminal, never a stale project list or a hidden agent. */
export function startupSelection(
  nav: SavedNav | null, enabled: readonly Agent[], views: { tabs: SavedViewTab[]; activeIdx: number | null },
  terminals: readonly SavedTab[],
): { nav: SavedNav | null; terminal?: SavedTab } {
  if (!nav || !enabled.includes(nav.agent)) return { nav: null }
  if (nav.view === 'view' && views.activeIdx != null) {
    const view = views.tabs[views.activeIdx]
    if (view && view.agent === nav.agent && view.projectKey === nav.activeDir &&
        (view.type === 'git' ? !!view.gitCwd : view.type === 'chat' ? !!(view.sessionId || view.session) : !!view.session))
      return { nav }
  }
  if (nav.view === 'tui') {
    const terminal = nav.activeSavedIndex != null
      ? terminals.filter(t => !t.sessionPath)[nav.activeSavedIndex]
      : terminals.find(t => t.agent === nav.agent && !!nav.activeSessionPath && t.sessionPath === nav.activeSessionPath)
    if (terminal && terminal.agent === nav.agent) return { nav, terminal }
  }
  return { nav: null }
}
