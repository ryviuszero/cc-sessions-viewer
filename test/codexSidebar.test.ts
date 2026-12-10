import { describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { defaultSections,activitySections,emptyLayout } from '../src/codexSidebar'
import CodexChatTree from '../src/components/CodexChatTree.vue'
import { codexSidebarIndex,type CodexSidebarIndex } from '../src/api'
vi.mock('../src/api',()=>({codexSidebarIndex:vi.fn()}))
const ms=(d:number)=>new Date(2026,11,d,12).getTime()
const row=(id:string,projectId:string|null,day:number)=>({id,projectId,cwd:'/work/'+id,title:'Chat '+id,modified:ms(day),createdMs:ms(1),unread:false,running:false,archived:false,scheduled:false})
const index:CodexSidebarIndex={projects:{p:{name:'Atlas',rootPaths:[]},old:{name:'Old project',rootPaths:[]}},layout:{...emptyLayout(),
  pinned:['t:pinned'],sections:[{id:'custom:past',name:'History',items:['t:custom','p:old'],collapsed:true}],
  projectOrder:['p','old'],projectExpanded:{p:true},sectionOrder:['custom:past']},
  rows:[row('pinned','p',10),{...row('priority',null,10),unread:true},row('custom',null,8),row('direct',null,9),row('project','p',4),
    row('old','old',3),{...row('archive','p',10),archived:true},row('too-old',null,3)]}
describe('Codex navigation',()=>{
  it('honors placement, expansion and item order without duplicating pinned or custom items',()=>{
    const s=defaultSections(index)
    expect(s.map(x=>x.id)).toEqual(['pinned','custom:past','threads','chats','archive'])
    expect(s.map(x=>x.entries.map(e=>e.key))).toEqual([['t:pinned'],['t:custom','p:old'],['p:p'],['t:priority','t:direct','t:too-old'],['t:archive']])
    expect(s[1].folded).toBe(true)
    expect(s[2].entries[0]).toMatchObject({expanded:true,rows:[{id:'project'}]})
    expect(s[4].folded).toBe(true)
  })
  it('uses last activity across projects, seven local dates inclusive, never archive or duplicate priority',()=>{
    const s=activitySections({...index,rows:[...index.rows,{...row('automation',null,10),scheduled:true}]},ms(10))
    expect(s.map(x=>x.id)).toEqual(['priority','day:0','day:1','day:2','day:6'])
    expect(s.flatMap(x=>x.entries.map(e=>e.key))).toEqual(['t:priority','t:pinned','t:direct','t:custom','t:project'])
  })
  it('opens titles in either view without a date expansion or a second index fetch',async()=>{
    vi.spyOn(Date,'now').mockReturnValue(ms(10));vi.mocked(codexSidebarIndex).mockResolvedValue(index)
    try{
      const w=mount(CodexChatTree,{props:{view:'default',revision:0,includeInternal:false,includeArchived:true}})
      await flushPromises()
      await w.get('button[title="Chat direct"]').trigger('click')
      expect(w.find('button[title="Chat archive"]').exists()).toBe(false)
      await w.setProps({view:'activity'})
      expect(w.find('button[aria-expanded]').exists()).toBe(false)
      await w.get('button[title="Chat direct"]').trigger('click')
      expect(w.emitted('open')).toEqual([[index.rows[3]],[index.rows[3]]])
      expect(codexSidebarIndex).toHaveBeenCalledTimes(1)
      w.unmount()
    }finally{vi.restoreAllMocks()}
  })
})
