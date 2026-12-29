import {useEffect,useRef,useState,type CSSProperties} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {Moon,Sun} from 'lucide-react'
import {Optic} from './Optic'

export function Brightness(){
 const [level,set]=useState<number|null>(null)
 const [failed,error]=useState(false)
 const revision=useRef(0),confirmed=useRef<number|null>(null)
 const busy=useRef(false),pending=useRef<number|null>(null)
 useEffect(()=>{
  let live=true
  const read=async()=>{
   if(busy.current)return
   const version=revision.current
   try{
    const current=await invoke<number>('brightness',{value:null})
    if(live&&version===revision.current){confirmed.current=current;set(current);error(false)}
   }catch{if(live&&version===revision.current)error(true)}
  }
  read()
  const timer=setInterval(read,5000)
  return ()=>{live=false;clearInterval(timer)}
 },[])
 async function change(n:number){
  revision.current++;set(n);pending.current=n
  if(busy.current)return
  busy.current=true
  try{
   while(pending.current!==null){
    const value=pending.current
    pending.current=null
    confirmed.current=await invoke<number>('brightness',{value})
   }
   error(false)
  }catch{pending.current=null;set(confirmed.current);error(true)}
  finally{busy.current=false}
 }
 const n=level??50
 return <div className="brightness" style={{'--light':n/100} as CSSProperties}>
  <Optic liquid blur={5} tint="#ffffff66"/>
  <Sun className="daylight"/>
  {failed&&level===null?<button onClick={()=>invoke('launch',{id:'display'})}>Mở cài đặt màn hình</button>:
  <label className="lightTrack">
    <i/><b/>
    <input type="range" dir="rtl" min="1" max="100" value={n} disabled={level===null}
      aria-label="Độ sáng màn hình" aria-valuetext={n+'%'} title="Kéo trái để sáng hơn, kéo phải để tối hơn"
      onChange={e=>change(+e.target.value)}/>
  </label>}
  <Moon className="nightlight"/>
  <span title={failed?"Không cập nhật được độ sáng, hãy thử lại":undefined}>{level===null?"—":n+"%"}{failed&&level!==null?"!":""}</span>
 </div>
}


