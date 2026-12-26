import { reactive, ref } from 'vue'
import { api, errorText, type Config, type History, type RecordKind } from './api'

export const history=reactive<Record<string,History>>({})
export const config=ref<Config|null>(null)
export const historyError=reactive<Record<string,string>>({})
const revisions=new Map<string,number>()
export async function refreshHistory(id:string){
 const revision=(revisions.get(id)??0)+1
 revisions.set(id,revision)
 try{
  const next=await api.history(id)
  if(revisions.get(id)!==revision)return
  history[id]=next
  historyError[id]=''
 }catch(e){
  if(revisions.get(id)===revision)historyError[id]=errorText(e)
 }
}

export interface RemoveRequest {id:string;kind:RecordKind;recordId:string;description:string}
export const removal=ref<RemoveRequest|null>(null)
export const consent=ref<{task:'analyze'|'lookup';run:()=>void}|null>(null)
export const showSettings=ref(false)
export function requestAI(task:'analyze'|'lookup',run:()=>void){
 if(!config.value){showSettings.value=true;return}
 consent.value={task,run}
}
