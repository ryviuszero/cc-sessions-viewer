import { it, expect } from 'vitest'
import { startupSelection } from '../src/startupSelection'
import type { SavedTab, SavedNav } from '../src/terminals'
import type { SavedViewTab } from '../src/viewTabs'

const nav = (patch: Partial<SavedNav>): SavedNav => ({agent:'codex',activeDir:'project',view:'list',activeSessionPath:null,...patch})
const views = {tabs:[{agent:'codex',projectKey:'project',type:'session',session:{path:'log'}} as SavedViewTab],activeIdx:0}
const terminal = {agent:'grok',projectKey:'other',sessionPath:'log'} as SavedTab

it('ignores list-only, missing-view, and disabled terminal navigation', () => {
  expect(startupSelection(nav({}), ['agy','codex'], views, []).nav).toBeNull()
  expect(startupSelection(nav({view:'view'}), ['agy','codex'], {tabs:[],activeIdx:null}, []).nav).toBeNull()
  expect(startupSelection(nav({agent:'grok',view:'tui',activeSessionPath:'log'}), ['agy','codex'], views, [terminal])).toEqual({nav:null})
  expect(startupSelection(nav({view:'tui',activeSavedIndex:0}), ['agy','codex'], views, [{...terminal,sessionPath:''}])).toEqual({nav:null})
})
it('restores a real view or the same enabled agent’s terminal', () => {
  const read = nav({view:'view'})
  expect(startupSelection(read,['codex'],views,[]).nav).toBe(read)
  const tui=nav({agent:'grok',view:'tui',activeSessionPath:'log'})
  expect(startupSelection(tui,['grok'],views,[terminal])).toEqual({nav:tui,terminal})
})
