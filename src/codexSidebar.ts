import type { CodexLayout, CodexSidebarIndex, CodexSidebarRow } from './api'
export type View = 'default' | 'activity'
export type Entry = {kind:'chat'; key:string; row:CodexSidebarRow} | {kind:'project'; key:string; title:string; rows:CodexSidebarRow[]; expanded:boolean}
export interface Section {id:string; label:string; custom?:boolean; entries:Entry[]; folded:boolean; day?:number}
export const emptyLayout = ():CodexLayout => ({
  sections:[], pinned:[], sectionOrder:[], projectOrder:[], projectThreads:{}, projectExpanded:{}, collapsed:[], flat:false,
})
const chat = (row:CodexSidebarRow):Entry => ({kind:'chat',key:'t:'+row.id,row})
const recent = (a:CodexSidebarRow,b:CodexSidebarRow) => b.modified-a.modified || a.id.localeCompare(b.id)
export function defaultSections(index:CodexSidebarIndex):Section[] {
  const {layout:l,projects}=index
  const rows=[...index.rows].sort(recent), live=rows.filter(r=>!r.archived)
  const byId=new Map(live.map(r=>[r.id,r]))
  const claimed=new Set([...l.pinned,...l.sections.flatMap(s=>s.items)])
  const byProject=new Map<string,CodexSidebarRow[]>()
  for(const r of live) if(r.projectId && !claimed.has('t:'+r.id)) {
    const list=byProject.get(r.projectId) ?? []
    list.push(r); byProject.set(r.projectId,list)
  }
  const used=new Set<string>()
  function take(key:string):Entry[] {
    if(used.has(key)) return []
    const id=key.slice(2)
    if(key.startsWith('t:')) {
      const row=byId.get(id); if(!row) return []
      used.add(key); return [chat(row)]
    }
    if(!key.startsWith('p:') || !projects[id]) return []
    used.add(key)
    const group=[...(byProject.get(id) ?? [])]
    const rank=new Map((l.projectThreads[id] ?? []).map((id,i)=>[id,i]))
    group.sort((a,b)=>(rank.get(a.id)??Infinity)-(rank.get(b.id)??Infinity) || recent(a,b))
    return [{kind:'project', key, title:projects[id].name,rows:group,expanded:l.projectExpanded[id]??false}]
  }
  const mk=(id:string,label:string,entries:Entry[]):Section=>({id,label,entries,folded:l.collapsed.includes(id)})
  const pins=mk('pinned','pinned',l.pinned.flatMap(take))
  const custom=l.sections.map(s=>({id:s.id,label:s.name,custom:true,folded:s.collapsed,entries:s.items.flatMap(take)}))
  const order=[...new Set([...l.projectOrder,...Object.keys(projects).sort((a,b)=>projects[a].name.localeCompare(projects[b].name))])]
  const inProject=(r:CodexSidebarRow)=>!!r.projectId && !!projects[r.projectId]
  const folders=mk('threads','projects',l.flat?[]:order.flatMap(id=>take('p:'+id)))
  const recents=mk('chats','recent',live.filter(r=>!claimed.has('t:'+r.id) && (!inProject(r) || (l.flat && !claimed.has('p:'+r.projectId)))).map(chat))
  const parts=[pins,...custom,folders,recents]
  const orderKeys=l.sectionOrder.some(k=>['pinned','threads','chats'].includes(k)) ? l.sectionOrder : ['pinned',...l.sectionOrder,'threads','chats']
  const sort=new Map([...new Set([...orderKeys,...parts.map(s=>s.id)])].map((id,i)=>[id,i]))
  // Without an explicit order the custom sections sit between pins and projects.
  if(l.sectionOrder.length) parts.sort((a,b)=>sort.get(a.id)!-sort.get(b.id)!)
  const archived=rows.filter(r=>r.archived)
  if(archived.length) parts.push({...mk('archive','archive',archived.map(chat)),folded:true})
  return parts.filter(s=>s.entries.length || s.custom)
}

function calendarDay(ms:number) {
  const d=new Date(ms)
  return Date.UTC(d.getFullYear(),d.getMonth(),d.getDate())/86400000
}
export function activitySections(index:CodexSidebarIndex,now=Date.now()):Section[] {
  const today=calendarDay(now)
  const sections=new Map<number,Section>()
  const priority:Section={id:'priority',label:'priority',folded:false,entries:[]}
  for(const r of [...index.rows].sort(recent)){
    const age=today-calendarDay(r.modified)
    if(r.archived || r.scheduled || age<0 || age>6 || !Number.isFinite(age)) continue
    if(r.unread || r.running){priority.entries.push(chat(r));continue}
    let s=sections.get(age)
    if(!s){s={id:'day:'+age,label:age===0?'today':age===1?'yesterday':'',day:r.modified,folded:false,entries:[]};sections.set(age,s)}
    s.entries.push(chat(r))
  }
  return [priority,...sections.values()].filter(s=>s.entries.length)
}
