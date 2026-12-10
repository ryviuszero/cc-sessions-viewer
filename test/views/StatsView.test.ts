import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'

const { startMock, fixture } = vi.hoisted(() => ({ startMock: vi.fn(), fixture: { extra: {} as Record<string, unknown> } }))

vi.mock('../../src/stats', async () => {
  const { ref, shallowRef } = await import('vue')
  return {
    useStatsStream: () => ({
      stats: shallowRef({
        scope: 'grok',
        sessionCount: 1,
        messageCount: 2,
        callCount: 3,
        daysActive: 1,
        usage: {
          inputTokens: 100,
          outputTokens: 20,
          cacheCreationInputTokens: 0,
          cacheCreation1hInputTokens: 0,
          cacheReadInputTokens: 30,
          reasoningOutputTokens: 5,
          total: 155,
        },
        costUsd: 1.23,
        unpricedCallCount: 0,
        estimatedCallCount: 3,
        cacheHitRate: 0.23,
        projects: [
          {dirName:'free',displayPath:'free',sessionCount:1,callCount:1,unmeteredCallCount:0,costUsd:0},
          {dirName:'mixed',displayPath:'mixed',sessionCount:2,callCount:2,unmeteredCallCount:1,costUsd:1.23},
          {dirName:'no-meter',displayPath:'no-meter',sessionCount:1,callCount:1,unmeteredCallCount:1,costUsd:0},
        ],
        dailyActivity: [],
        topSessions: [{
          agent: 'grok',
          sessionId: 'safe-test-session',
          path: '/safe/test/updates.jsonl',
          projectDisplay: '/safe/test',
          title: 'Grok Build test',
          lastModified: 1,
          callCount: 3,
          usage: {
            inputTokens: 100,
            outputTokens: 20,
            cacheCreationInputTokens: 0,
            cacheCreation1hInputTokens: 0,
            cacheReadInputTokens: 30,
            reasoningOutputTokens: 5,
            total: 155,
          },
          costUsd: 0,
        }],
        byModel: [{
          model: 'custom/grok-test',
          label: 'custom/grok-test',
          callCount: 3,
          usage: {
            inputTokens: 100,
            outputTokens: 20,
            cacheCreationInputTokens: 0,
            cacheCreation1hInputTokens: 0,
            cacheReadInputTokens: 30,
            reasoningOutputTokens: 5,
            total: 155,
          },
          costUsd: 1.23,
          unpricedCallCount: 0,
          estimatedCallCount: 3,
          cacheHitRate: 0.23,
        }],
        byTool: [],
        byShell: [],
        byMcp: [],
        byActivity: [],
        ...fixture.extra,
      }),
      stage: ref('done'),
      progress: ref({ processed: 1, total: 1 }),
      error: ref(''),
      start: startMock,
      cancel: vi.fn(),
    }),
  }
})

vi.mock('../../src/pricing', async () => {
  const { ref } = await import('vue')
  return {
    pricingStatus: ref({ loaded: true, fetching: false, lastError: null, modelCount: 1 }),
    refreshStatus: vi.fn().mockResolvedValue(undefined),
    watchUntilReady: vi.fn(),
    forceRefresh: vi.fn().mockResolvedValue(1),
  }
})

import { IconCodex } from '../../src/components/icons'
import { defineComponent, h } from 'vue'
import { pricingStatus } from '../../src/pricing'
import StatsView from '../../src/views/StatsView.vue'
import { enabledAgents, setLang, statsScope } from '../../src/settings'
import { vTooltip } from '../../src/tooltip'

describe('StatsView Grok integration', () => {
  beforeEach(() => {
    enabledAgents.value = { agy:true,codex:true,pi:true,claude:true,grok:false,opencode:false,kimicode:false }
    setLang('en')
    statsScope.value = 'all'
    pricingStatus.value={loaded:true,fetching:false,lastError:null,modelCount:1}
    fixture.extra = {}
    startMock.mockClear()
  })

  it('keeps the Codex scope icon visible when the sidebar copy is hidden', () => {
    const view=mount(defineComponent({setup:()=>()=>h('div',[h('aside',{hidden:true},[h(IconCodex)]),h(IconCodex)])}))
    const icons=view.findAll('svg')
    const ids=icons.map(icon=>icon.get('linearGradient').attributes('id'))
    expect(new Set(ids).size).toBe(2)
    expect(icons.map(icon=>icon.get('path').attributes('fill'))).toEqual(ids.map(id=>`url(#${id})`))
  })

  it('filters Antigravity after All agents and preserves measured usage', async () => {
    const w = mount(StatsView, {global:{directives:{tooltip:vTooltip},stubs:{StatsDailyChart:true,StatsModelChart:true,StatsActivityChart:true}}})
    expect(w.findAll('.bar-row').filter(r=>['free','mixed','no-meter'].includes(r.find('.bar-name').text())).map(r=>r.get('.bar-val').text())).toEqual(['$0.00','$1.23+','—'])
    const pills = w.findAll('.stats-pill-group').at(0)!.findAll('button')
    expect(pills.map(b=>b.attributes('aria-label'))).toEqual(['All agents','Antigravity','Codex','Pi','Claude'])
    await pills[1].trigger('click')
    expect(startMock.mock.calls.at(-1)?.[0]).toBe('agy')
    expect(w.find('.stats-hero-tokens').exists()).toBe(true)
    expect(w.find('.kpi-card--brand').exists()).toBe(true)
    expect(w.text()).toContain('uncached input')
    expect(w.text()).toContain('output (incl. reasoning)')
    await pills[0].trigger('click')
    expect(startMock.mock.calls.at(-1)?.[0]).toBe('all:agy,codex,pi,claude')
  })

  it.each(['offline', 'loading'])('keeps observed All scope usage while the catalog is %s', async (state) => {
    pricingStatus.value={loaded:false,fetching:state==='loading',lastError:state==='offline'?'offline':null,modelCount:0}
    fixture.extra={scope:'all',callCount:1,unpricedCallCount:1,unmeteredCallCount:0,estimatedCallCount:0,costUsd:0,
      usage:{inputTokens:5,outputTokens:20,reasoningOutputTokens:80,cacheReadInputTokens:0,cacheCreationInputTokens:0,total:105},
      projects:[],topSessions:[],byModel:[],dailyActivity:[{date:'2026-12-05',callCount:1,tokens:105,costUsd:0,sessionCount:1,messageCount:0}]}
    const w=mount(StatsView,{global:{directives:{tooltip:vTooltip},stubs:{StatsDailyChart:true,StatsModelChart:true,StatsActivityChart:true}}})
    const summary=()=>w.get('.stats-hero-tokens').text()
    expect(summary()).toContain('100 output (incl. reasoning)')
    expect(summary()).toContain('80 of which reasoning')
    expect(w.get('.kpi-card--brand .kpi-card-num').text()).toMatch(/unknown/i)
    expect(w.findAll('.bar-row').some(r=>r.text().includes('105'))).toBe(true)
    if(state==='offline') expect(w.text()).toContain('Recorded costs are still shown')
    const all=summary()
    statsScope.value='agy'; await w.vm.$nextTick()
    expect(summary()).toBe(all)
    statsScope.value='all'; await w.vm.$nextTick()
    expect(summary()).toBe(all)
    w.unmount()
  })

  it.each([1.23,0])('keeps known $%s partial beside transcript-only activity', (known) => {
    pricingStatus.value={loaded:false,fetching:false,lastError:'offline',modelCount:0}
    const measured={dirName:'mixed',displayPath:'mixed',sessionCount:2,callCount:1,transcriptResponseCount:2,costUsd:known}
    fixture.extra={scope:'all',callCount:1,unpricedCallCount:0,unmeteredCallCount:0,estimatedCallCount:0,
      recordedCallCount:1,transcriptResponseCount:2,costUsd:known,
      projects:[measured,{...measured,dirName:'body',displayPath:'body',callCount:0,costUsd:0}],topSessions:[],byModel:[]}
    const w=mount(StatsView,{global:{directives:{tooltip:vTooltip},stubs:{StatsDailyChart:true,StatsModelChart:true,StatsActivityChart:true}}})
    const hero=w.get('.kpi-card--brand .kpi-card-num').text()
    expect(hero).toMatch(/\+$/); if(known) expect(hero).toContain('1.23')
    expect(w.findAll('.bar-row').find(r=>r.text().includes('mixed'))?.get('.bar-val').text()).toBe(hero)
    expect(w.findAll('.bar-row').find(r=>r.text().includes('body'))?.get('.bar-val').text()).toBe('—')
    expect(w.findAll('.kpi-card-num')[1].text()).toBe('1')
    expect(w.text()).toContain('1 calls use cost recorded by the agent')
    w.unmount()
  })

  it('shows known token counts by day when no model has a price', async () => {
    fixture.extra = {scope:'agy',estimatedCallCount:0,catalogCallCount:0,unpricedCallCount:3,
      unmeteredCallCount:0,costUsd:0,projects:[],topSessions:[],byModel:[],
      dailyActivity:[{date:'2026-12-05',callCount:3,tokens:155,costUsd:0,sessionCount:1,messageCount:0}]}
    statsScope.value='agy'
    const w=mount(StatsView,{global:{directives:{tooltip:vTooltip},stubs:{StatsDailyChart:true,StatsModelChart:true,StatsActivityChart:true}}})
    expect(w.get('.kpi-card--brand .kpi-card-num').text()).toMatch(/unknown/i)
    const daily=w.findAll('.bar-row').find(r=>r.text().includes('2026-12-05'))
    expect(daily?.text()).toContain('155')
    expect(w.get('.stats-hero-tokens').text()).toContain('uncached input')
    w.unmount()
  })

  it('keeps visible transcript-only responses separate from metered calls', () => {
    fixture.extra={scope:'agy',callCount:0,estimatedCallCount:0,unmeteredCallCount:0,transcriptResponseCount:2,
      projects:[],topSessions:[],byModel:[],dailyActivity:[]}
    statsScope.value='agy'
    const w=mount(StatsView,{global:{directives:{tooltip:vTooltip},stubs:{StatsDailyChart:true,StatsModelChart:true,StatsActivityChart:true}}})
    expect(w.get('.stats-coverage').text()).toContain('2 visible transcript messages')
    expect(w.find('.stats-hero-tokens').exists()).toBe(false)
    expect(w.find('.kpi-card--brand').exists()).toBe(false)
    w.unmount()
  })

  it('shows Grok Build scope, marks fallback pricing, and preserves Grok session agent', async () => {
    enabledAgents.value = {...enabledAgents.value, agy:false,grok:true}
    const wrapper = mount(StatsView, {
      global: {
        directives: { tooltip: vTooltip },
        stubs: {
          StatsDailyChart: true,
          StatsModelChart: true,
          StatsActivityChart: true,
        },
      },
    })

    expect(wrapper.find('.stats-pill-agent img[alt="Grok Build"]').exists()).toBe(true)
    expect(wrapper.find('.kpi-card--brand .kpi-card-num').text()).toBe('$1.23~')
    expect(wrapper.find('.stats-hero-warning.estimated').text()).toContain('3 calls use an official Grok Build price estimate')
    expect(wrapper.find('.stats-pricing-missing.estimated').text()).toContain('1 models use estimated pricing')

    await wrapper.find('.bar-list-sessions .bar-row').trigger('click')
    expect(wrapper.emitted('open-session')?.[0]).toEqual([
      'grok',
      '/safe/test/updates.jsonl',
      'Grok Build test',
    ])
  })
})
