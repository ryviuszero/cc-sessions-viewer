import { mount, flushPromises } from '@vue/test-utils'
import { beforeEach, expect, it, vi } from 'vitest'
import AgyHistory from '../src/components/AgyHistory.vue'
import { agyHistoryPage, type AgyHistoryRow } from '../src/api'
import type { SessionMeta } from '../src/types'

vi.mock('../src/api', () => ({ agyHistoryPage: vi.fn() }))
const page = vi.mocked(agyHistoryPage)
const row = (id: string): AgyHistoryRow => ({
  projectKey:'outside-of-project', session:{ id, path:'/brain/'+id+'/transcript_full.jsonl', title:'History '+id, modified:1 } as SessionMeta,
})
beforeEach(() => page.mockReset())
it('opens the selected session, including its project and original transcript path', async () => {
  const a=row('a'), b=row('b')
  page.mockResolvedValueOnce({total:2,sessions:[a]}).mockResolvedValueOnce({total:2,sessions:[b]})
  const view=mount(AgyHistory,{props:{revision:0}})
  await flushPromises()
  expect(view.get('.agy-chat-title').text()).toBe(a.session.title)
  await view.get('.agy-more').trigger('click')
  await flushPromises()
  expect(page.mock.calls).toEqual([[0,12],[1,12]])
  await view.findAll('.agy-history-row')[1].trigger('click')
  expect(view.emitted('open')).toEqual([[b]])
  expect(view.find('.agy-more').exists()).toBe(false)
})
it('offers retry on failure and a distinct empty state', async () => {
  page.mockRejectedValueOnce(new Error('Read failed')).mockResolvedValueOnce({total:0,sessions:[]})
  const view=mount(AgyHistory,{props:{revision:0}})
  await flushPromises()
  expect(view.get('[role=alert]').text()).toContain('Read failed')
  await view.get('[role=alert] button').trigger('click')
  await flushPromises()
  expect(view.find('[role=alert]').exists()).toBe(false)
  expect(view.get('.agy-status').text()).toContain('Antigravity')
  expect(view.find('.agy-history-row').exists()).toBe(false)
})
