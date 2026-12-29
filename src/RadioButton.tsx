import {useEffect,useRef,useState} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {Bluetooth,BluetoothOff,Wifi,WifiOff,Check,X,LoaderCircle} from 'lucide-react'

const holdMs=1200
type Props={
 id:'wifi'|'bluetooth'
 name:string
 enabled:boolean|null
 compact:boolean
 settings:()=>void
 notify:(message:string,off:boolean)=>void
}

export function RadioButton({id,name,enabled,compact,settings,notify}:Props){
 const label=id==='wifi'?'Wi-Fi':'Bluetooth'
 const mode=enabled===false?'off':name?'connected':enabled?'waiting':'unknown'
 const Icon=id==='wifi'?(mode==='off'?WifiOff:Wifi):(mode==='off'?BluetoothOff:Bluetooth)
 const description=mode==='off'?'Đã tắt':mode==='waiting'?'Đã bật · Chưa kết nối':mode==='connected'?name:'Chưa rõ trạng thái'
 const [holding,hold]=useState(false)
 const [state,show]=useState<'idle'|'busy'|'on'|'off'|'error'>('idle')
 const [status,describe]=useState('')
 const timer=useRef<number>()
 const feedback=useRef<number>()
 const pressed=useRef<number|null>(null)
 const started=useRef(0)
 function cancel(){
   window.clearTimeout(timer.current)
   pressed.current=null
   hold(false)
 }
 useEffect(()=>{
   window.addEventListener('blur',cancel)
   return ()=>{
    window.removeEventListener('blur',cancel)
    window.clearTimeout(timer.current)
    window.clearTimeout(feedback.current)
   }
 },[])
 async function toggle(){
   if(state==='busy')return
   window.clearTimeout(feedback.current)
   show('busy')
   try{
    const on=await invoke<boolean>('toggle_radio',{id})
    const message=label+(on?' đã bật':' đã tắt')
    show(on?'on':'off');describe(message);notify(message,!on)
   }catch(error){
    const message=label+': '+String(error)
    show('error');describe(message);notify(message,false)
   }
   feedback.current=window.setTimeout(()=>{show('idle');describe('')},2200)
 }
 const hint=label+' · '+description+' · Bấm để bật/tắt, giữ 1,2 giây để mở cài đặt'
 return <button className="connection" title={status||hint} aria-label={hint} data-connected={mode==='connected'} data-radio={mode}
   data-holding={holding} data-result={state} aria-busy={state==='busy'}
   onPointerDown={e=>{
    if(!e.isPrimary||e.button!==0||pressed.current!==null)return
    pressed.current=e.pointerId
    started.current=performance.now()
    hold(true)
    timer.current=window.setTimeout(()=>{cancel();settings()},holdMs)
   }}
   onPointerCancel={cancel} onPointerLeave={cancel}
   onPointerUp={e=>{
    if(pressed.current!==e.pointerId)return
    cancel()
    const box=e.currentTarget.getBoundingClientRect()
    if(e.clientX<box.left||e.clientX>box.right||e.clientY<box.top||e.clientY>box.bottom)return
    if(performance.now()-started.current>=holdMs)settings()
    else toggle()
   }}
   onClick={e=>{if(e.detail===0)toggle()}}
   onContextMenu={e=>e.preventDefault()}>
   <Icon/>
   {!compact&&<span>{mode==='connected'?name:mode==='waiting'?'Chưa kết nối':mode==='off'?'Đã tắt':label+' · ?'}</span>}
   {compact&&state==='idle'&&mode==='waiting'&&<b className="waitingDot" aria-hidden/>}
   {compact&&state==='idle'&&mode==='unknown'&&<i aria-hidden>?</i>}
   {holding&&<svg className="holdRing" viewBox="0 0 24 24" aria-hidden><circle cx="12" cy="12" r="10" pathLength="1"/></svg>}
   {state!=='idle'&&<i aria-hidden>{state==='busy'?<LoaderCircle/>:state==='error'?<X/>:state==='on'?<Check/>:'–'}</i>}
 </button>
}
