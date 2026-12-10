<script setup lang="ts">
import { ref, shallowRef, watch, onBeforeUnmount } from 'vue'
import { agyHistoryPage, type AgyHistoryRow } from '../api'
import { formatTime } from '../format'
import { t } from '../i18n'
import { IconChat, IconChevronRight } from './icons'

const props = defineProps<{ revision: unknown }>()
const emit = defineEmits<{ (e:'open', row:AgyHistoryRow):void }>()
const rows = shallowRef<AgyHistoryRow[]>([])
const total = ref(0), offset = ref(0), loading = ref(false), error = ref('')
const pageSize = 12
let revision = 0

async function load(reset = false) {
  if (reset) {
    revision++
    rows.value = []
    total.value = offset.value = 0
  } else if (loading.value) return
  const current = revision
  loading.value = true
  error.value = ''
  try {
    const page = await agyHistoryPage(offset.value, pageSize)
    if (current !== revision) return
    const ids = new Set(rows.value.map(row => row.session.id))
    rows.value = [...rows.value, ...page.sessions.filter(row => !ids.has(row.session.id))]
    offset.value += page.sessions.length
    total.value = page.sessions.length ? page.total : offset.value
  } catch (e) {
    if (current === revision) error.value = String(e)
  } finally {
    if (current === revision) loading.value = false
  }
}
watch(() => props.revision, () => load(true), { immediate:true })
onBeforeUnmount(() => revision++)
</script>
<template>
  <section class="agy-history" :aria-label="t('agy.history')" :aria-busy="loading">
    <header><h2>{{ t('agy.history') }}</h2><span v-if="total">{{ total }}</span></header>
    <button v-for="row in rows" :key="row.session.id" class="agy-history-row"
      :title="row.session.title || row.session.id" @click="emit('open',row)">
      <IconChat class="agy-chat-mark" />
      <span class="agy-chat-title">{{ row.session.title || t('chat.tui.untitled') + ' · ' + row.session.id.slice(0,8) }}</span>
      <time>{{ formatTime(row.session.modified) }}</time>
      <IconChevronRight class="agy-row-arrow" />
    </button>
    <p v-if="error" role="alert" class="agy-status">{{ t('toast.loadSessionsFail', {e:error}) }}
      <button type="button" @click="load()">{{ t('common.refresh') }}</button></p>
    <p v-else-if="loading && !rows.length" class="agy-status">{{ t('common.loading') }}</p>
    <p v-else-if="!loading && !rows.length" class="agy-status">{{ t('sidebar.noSessions', {agent:'Antigravity'}) }}</p>
    <button v-if="!error && offset < total" class="agy-more" :disabled="loading" @click="load()">
      {{ loading ? t('common.loading') : t('chat.sessionNavigator.loadMore') }}
    </button>
  </section>
</template>
<style scoped>
.agy-history { width:100%; text-align:left; margin-top:20px; }
header { display:flex; align-items:baseline; gap:8px; border-bottom:1px solid var(--border); padding:0 8px 8px; }
h2 { margin:0; color:var(--text); font-size:14px; font-weight:600; line-height:1.5; }
header span,.agy-history-row time,.agy-status { color:var(--text-mute); font-size:12px; }
.agy-history-row { display:flex; align-items:center; gap:12px; width:100%; padding:10px 8px; min-height:40px; text-align:left; border:0; border-radius:6px; background:none; color:var(--text); font:inherit; cursor:pointer; }
.agy-history-row:hover,.agy-history-row:focus-visible { background:var(--surface-hover); }
.agy-chat-title { flex:1; overflow:hidden; white-space:nowrap; text-overflow:ellipsis; }
.agy-history-row time { flex:none; }
.agy-chat-mark,.agy-row-arrow { flex:none; height:15px; width:15px; color:var(--text-mute); }
.agy-row-arrow { width:12px; }
.agy-status { padding:8px; }
.agy-more,.agy-status button { color:var(--accent); background:none; border:0; cursor:pointer; font:inherit; padding:8px; }
</style>
