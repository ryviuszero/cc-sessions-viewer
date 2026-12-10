<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { codexSidebarIndex, type CodexSidebarIndex, type CodexSidebarRow } from '../api'
import { activitySections, defaultSections, type Section, type View } from '../codexSidebar'
import { t } from '../i18n'
import { lang } from '../settings'
import { IconChevronRight, IconFolder } from './icons'
const props = defineProps<{revision:unknown;includeInternal:boolean;includeArchived:boolean;currentId?:string;view:View}>()
const emit=defineEmits<{(e:'open',row:CodexSidebarRow):void}>()
const data=shallowRef<CodexSidebarIndex>()
const sections=computed(()=>!data.value?[]:props.view==='activity'?activitySections(data.value):defaultSections(data.value))
const overrides=ref(new Map<string,boolean>())
const expanded=(key:string,initial:boolean)=>overrides.value.get(key)??initial
function toggle(key:string,initial:boolean){overrides.value.set(key,!expanded(key,initial))}
function label(s:Section) {
  if(s.custom) return s.label
  if(s.label) return t('codexTree.'+s.label)
  return new Intl.DateTimeFormat(lang.value,{weekday:'long'}).format(s.day)
}
const loading=ref(true), error=ref(''), retry=ref(0)
watch(()=>[props.revision,props.includeInternal,props.includeArchived,retry.value],async(_,prev,onCleanup)=>{
  let valid=true; onCleanup(()=>{valid=false})
  if(prev && (prev[1]!==props.includeInternal||prev[2]!==props.includeArchived)) data.value=undefined
  loading.value=true; error.value=''
  try{const next=await codexSidebarIndex(props.includeInternal,props.includeArchived);if(valid)data.value=next}
  catch(e){if(valid)error.value=String(e)}
  finally{if(valid)loading.value=false}
},{immediate:true})
</script>
<template>
  <nav class="proj-list codex-tree" :aria-label="t('codexTree.'+view)" :aria-busy="loading">
    <div v-if="error" class="tree-status" role="alert">{{ t('codexTree.failed') }}
      <button @click="retry++" :title="error">{{ t('common.refresh') }}</button>
    </div>
    <div v-else-if="loading && !data" class="tree-status">{{ t('common.loading') }}</div>
    <div v-else-if="!sections.length" class="tree-status">{{ view==='activity'?t('codexTree.noActivity'):t('sidebar.noSessions',{agent:'Codex'}) }}</div>
    <section v-for="s in sections" :key="s.id" class="chat-section">
      <h3 v-if="view==='activity'" class="section-label">{{ label(s) }}</h3>
      <button v-else class="section-toggle section-label" :aria-expanded="expanded(s.id,!s.folded)" @click="toggle(s.id,!s.folded)">
        {{ label(s) }} <IconChevronRight class="chevron" />
      </button>
      <template v-if="view==='activity'||expanded(s.id,!s.folded)">
        <template v-for="item in s.entries" :key="item.key">
          <button v-if="item.kind==='chat'" class="tree-chat" :aria-current="item.row.id===currentId?'page':undefined"
            :title="item.row.title" @click="emit('open',item.row)"><span>{{ item.row.title }}</span><i v-if="item.row.unread" class="unread" :aria-label="t('codexTree.unread')"/></button>
          <template v-else>
            <button class="tree-project" :aria-expanded="expanded(item.key,item.expanded)" :title="item.title" @click="toggle(item.key,item.expanded)">
              <IconFolder class="folder"/><span>{{ item.title }}</span><IconChevronRight class="chevron"/>
            </button>
            <div v-if="expanded(item.key,item.expanded)" class="project-chats">
              <button v-for="r in item.rows" :key="r.id" class="tree-chat" :aria-current="r.id===currentId?'page':undefined"
                :title="r.title" @click="emit('open',r)"><span>{{ r.title }}</span><i v-if="r.unread" class="unread" :aria-label="t('codexTree.unread')"/></button>
              <div v-if="!item.rows.length" class="tree-status">{{ t('codexTree.emptyProject') }}</div>
            </div>
          </template>
        </template>
      </template>
    </section>
  </nav>
</template>
<style scoped>
.codex-tree{overflow-y:auto;padding:2px 8px 14px}
.chat-section+.chat-section{margin-top:10px}
.section-label{font:inherit;font-weight:600;font-size:12px;line-height:1.5;color:var(--text-2,currentColor);margin:0;padding:5px 7px;opacity:.75}
.section-toggle,.tree-chat,.tree-project{display:flex;align-items:center;gap:7px;width:100%;border:0;border-radius:6px;background:transparent;text-align:left;cursor:pointer}
.section-toggle{text-align:left}
.chevron{width:11px;height:11px;flex:none;opacity:.68}
[aria-expanded=true]>.chevron{transform:rotate(90deg)}
.tree-chat,.tree-project{padding:5px 8px;min-height:29px;color:inherit;font:inherit;font-size:13px;line-height:1.45}
.tree-chat span,.tree-project span{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.folder{width:15px;height:15px;flex:none;opacity:.72}.unread{width:6px;height:6px;background:var(--accent,#438679);border-radius:50%}
.tree-chat:hover,.tree-project:hover,.section-toggle:hover,.tree-chat[aria-current=page]{background:var(--hover,rgba(128,128,128,.13))}
.tree-chat[aria-current=page]{font-weight:600}.project-chats{padding-left:15px}
.tree-status{padding:8px;font-size:13px;opacity:.76}.tree-status button{text-decoration:underline}
</style>
