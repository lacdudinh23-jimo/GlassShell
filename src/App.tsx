import {Folders,Ring,useQuota,useClipboardTracker,FocusTools} from './Features'
import {BatteryCharging,Zap,PlugZap} from 'lucide-react'
import {Brightness} from './Brightness'
import {RadioButton} from './RadioButton'
import {Lagoon} from './Lagoon'
import {TideVolume} from './TideVolume'
import {Pin,PinOff,RefreshCw} from 'lucide-react'
import {Optic} from './Optic'
import {useEffect, useState, useRef} from 'react'
import {invoke,isTauri} from '@tauri-apps/api/core'
import {Orbit,PanelLeftClose,PanelLeftOpen,CalendarDays,CloudSun,CloudRain,Cloud,CloudLightning,MemoryStick,Cpu,HardDrive,ChevronLeft,LockKeyhole,RotateCcw,RotateCw,Moon,Timer,ChevronUp,WifiOff,Activity,AudioLines,BatteryMedium,Bluetooth,Calculator,Check,ChevronDown,ChevronRight,Clock3,Compass,Copy,Folder,Headphones,LayoutGrid,Monitor,Music2,NotebookPen,Palette,Pause,Play,Power,Search,Settings,SkipBack,SkipForward,SlidersHorizontal,SquareTerminal,Sun,Volume2,VolumeX,Wifi,X, type LucideIcon} from 'lucide-react'

const dock=location.search.includes('dock')
const native=isTauri()
const shortcuts:[string,string,LucideIcon,string][]=[
 ['files','File Explorer',Folder,'#ffbd46'],['web','Trình duyệt',Compass,'#49a7ff'],
 ['music','Spotify Web',AudioLines,'#33ce85'],['notes','Notepad',NotebookPen,'#a18bff'],
 ['terminal','Terminal',SquareTerminal,'#45516b'],['snip','Chụp màn hình',Copy,'#ff786c'],
 ['calc','Máy tính',Calculator,'#48b3c5'],['paint','Paint',Palette,'#f197b0'],
 ['task','Task Manager',Activity,'#5591e8'],['settings','Cài đặt',Settings,'#8291a5'],
 ['view','Cửa sổ & desktop',LayoutGrid,'#317abd'],['desktop','Hiện desktop',Monitor,'#3378bc'],['notifications','Thông báo',CalendarDays,'#8567b4'],['mixer','Âm lượng từng ứng dụng',SlidersHorizontal,'#398483'],['quick','Cài đặt nhanh',Settings,'#346abb'],
 ['sound','Âm thanh',Headphones,'#b789ed'],['display','Màn hình',Monitor,'#d99155']
]
type Page='switch'|'folders'|'focus'|'perf'|'home'|'apps'|'closed'|'theme'
type Song=[string,string,boolean]
const themes=[['Bầu trời','#9ccbfb'],['Cực quang','#8debd4'],['Hoàng hôn','#ffb38e'],['Tử đinh hương','#c6afff'],['Đại dương','#8ccfff']]
const clean=(s:string)=>s.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase().replace(/đ/g,'d')
function Calendar({now}:{now:Date}){
 const [delta,move]=useState(0)
 const d=new Date(now.getFullYear(),now.getMonth()+delta,1)
 const count=new Date(d.getFullYear(),d.getMonth()+1,0).getDate()
 const offset=(d.getDay()+6)%7
 return <section className="calendar tile"><Optic liquid tint="#fbfbffb8"/><div><button title="Tháng trước" onClick={()=>move(delta-1)}><ChevronLeft/></button><button title="Hôm nay" onClick={()=>move(0)}>Tháng {d.getMonth()+1} · {d.getFullYear()}</button><button title="Tháng sau" onClick={()=>move(delta+1)}><ChevronRight/></button></div>
 <div className="days">{'T2 T3 T4 T5 T6 T7 CN'.split(' ').map(v=><b key={v}>{v}</b>)}
 {Array.from({length:count+offset},(_,i)=><span key={i} className={!delta&&i-offset+1===now.getDate()?'today':''}>{i<offset?'':i-offset+1}</span>)}</div></section>
}
function PowerMenu(){
 const [error,report]=useState(false)
 const busy=useRef(false)
 const actions:[number,string,LucideIcon][]=[[1,'Khóa máy',LockKeyhole],[2,'Ngủ',Moon],[3,'Khởi động lại',RotateCw],[4,'Tắt máy',Power]]
 const action=(id:number)=>{
   if(busy.current)return
   busy.current=true
   invoke('power_action',{id}).catch(()=>{busy.current=false;report(true)})
 }
 useEffect(()=>{
  const key=(e:KeyboardEvent)=>{if(e.key==='Escape')action(0)}
  const blur=()=>action(0)
  window.addEventListener('keydown',key);window.addEventListener('blur',blur)
  return ()=>{window.removeEventListener('keydown',key);window.removeEventListener('blur',blur)}
 },[])
 return <section className="powerMenu" aria-label="Nguồn"><Optic liquid tint="#34275255"/><div><b>{error?'Không thể thực hiện':'Nguồn'}</b><button title="Đóng" onClick={()=>action(0)}><X/></button></div>
 <section>{actions.map(([id,label,Icon])=><button key={id} onClick={()=>action(id)}><i><Icon/></i>{label}</button>)}</section></section>
}
function useFocusTimer(){
 const [length,select]=useState(Number(localStorage.sessionMinutes)||25)
 const [until,deadline]=useState(Number(localStorage.sessionUntil)||0)
 const [left,remaining]=useState(Number(localStorage.sessionLeft??length*60))
 const running=until>0
 useEffect(()=>{
  if(!running||dock)return
  const tick=()=>{
   const n=Math.max(0,Math.ceil((until-Date.now())/1000))
   remaining(n)
   if(!n){deadline(0);localStorage.sessionUntil='0';localStorage.sessionLeft='0'}
  }
  tick()
  const timer=setInterval(tick,500)
  return ()=>clearInterval(timer)
 },[until])
 const reset=(minutes:number)=>{
  select(minutes);remaining(minutes*60);deadline(0)
  localStorage.sessionMinutes=String(minutes);localStorage.sessionUntil='0';localStorage.sessionLeft=String(minutes*60)
 }
 const toggle=()=>{
  const end=running?0:Date.now()+(left||length*60)*1000
  localStorage.sessionUntil=String(end);localStorage.sessionLeft=String(left);deadline(end)
 }
 const display=[Math.floor(left/60),left%60].map(n=>String(n).padStart(2,'0')).join(':')
 return {display,running,view:<div className="timer tile">
 <div className="dial" style={{background:'conic-gradient(#4282be '+100*left/(length*60)+'%,#dbe6f3 0)'}}><div><strong>{display}</strong><small>{running?'Đang tập trung':left===0?'Hoàn thành':'Hẹn giờ tập trung'}</small></div></div>
 <div><h2>Thời gian tập trung</h2><div className="lengths">{[15,25,45,60].map(n=><button key={n} aria-pressed={length===n} onClick={()=>reset(n)}>{n} phút</button>)}</div>
 <button className="start" onClick={toggle}>{running?<Pause/>:<Play/>}{running?'Tạm dừng':left&&left<length*60?'Tiếp tục':'Bắt đầu'}</button>
 <button title="Đặt lại" onClick={()=>reset(length)}><RotateCcw/></button></div></div>}
}
function Album({song}:{song:Song|null}){
 const [image,show]=useState('')
 const title=song?.[0],artist=song?.[1]
 useEffect(()=>{
  show('')
  if(!native||title===undefined)return
  let live=true,url=''
  invoke<ArrayBuffer>('artwork',{title,artist:artist||''}).then(data=>{
    if(!live||!data.byteLength)return
    url=URL.createObjectURL(new Blob([data]));show(url)
  }).catch(()=>{})
  return ()=>{live=false;if(url)URL.revokeObjectURL(url)}
 },[title,artist])
 return <div className="cover">{image?<img className="art" src={image} alt="" onError={()=>show('')}/>:<div className="noArt"><Music2/></div>}</div>
}
export default function App(){
 return location.search.includes('power')?<PowerMenu/>:<Shell/>
}
type Task=[number,number,string,boolean,string]
function TaskIcon({task:[id,pid,title,active],activate}:{task:Task,activate:()=>void}){
 const [icon,setIcon]=useState('')
 useEffect(()=>{
  let live=true
  invoke<ArrayBuffer>('task_icon',{id,pid}).then(data=>{
    if(!live||data.byteLength!==48*48*4)return
    const canvas=document.createElement('canvas')
    canvas.width=canvas.height=48
    canvas.getContext('2d')?.putImageData(new ImageData(new Uint8ClampedArray(data),48,48),0,0)
    setIcon(canvas.toDataURL())
  }).catch(()=>{})
  return ()=>{live=false}
 },[id,pid])
 return <button title={title} aria-label={title} aria-current={active} data-running="true" onClick={activate}>
 {icon?<img alt="" src={icon}/>:<span>{title.trim().slice(0,1).toUpperCase()}</span>}</button>
}
type Entry=[string,string]
function savedPins():Entry[]{
 try{return JSON.parse(localStorage.glassPins||'[]')}catch{return []}
}
const images=new Map<string,string>()
function StartIcon({item:[id,label]}:{item:Entry}){
 const ref=useRef<HTMLSpanElement>(null)
 const [image,setImage]=useState(images.get(id))
 const quick=shortcuts.find(s=>s[0]===id)
 useEffect(()=>{
  if(!native||image||quick||!ref.current)return
  let live=true
  const observer=new IntersectionObserver(([e])=>{
   if(!e.isIntersecting)return
   observer.disconnect()
   invoke<ArrayBuffer>('start_icon',{key:id.slice(4)}).then(data=>{
    if(!data.byteLength)return
    const size=Math.sqrt(data.byteLength/4)
    const canvas=document.createElement('canvas')
    canvas.width=canvas.height=size
    canvas.getContext('2d')?.putImageData(new ImageData(new Uint8ClampedArray(data),size,size),0,0)
    const url=canvas.toDataURL()
    if(images.size>=72)images.delete(images.keys().next().value!)
    images.set(id,url)
    if(live)setImage(url)
   }).catch(()=>{})
  })
  observer.observe(ref.current)
  return ()=>{live=false;observer.disconnect()}
 },[id,quick,image])
 if(quick){const Icon=quick[2];return <span style={{backgroundColor:quick[3]}}><Icon/></span>}
 return image?<img src={image} alt=""/>:<span ref={ref}>{label[0]?.toUpperCase()}</span>
}
function useApps(){
 const [library,fill]=useState<Entry[]>([])
 const [pins,save]=useState<Entry[]>(savedPins)
 const [status,note]=useState('')
 const [version,refresh]=useState(0)
 useEffect(()=>{
  const sync=(event:StorageEvent)=>{
   if(event.key==='glassPins')save(savedPins())
   if(dock&&event.key==='appLibrary')refresh(v=>v+1)
  }
  window.addEventListener('storage',sync)
  if(!dock&&native){
    note('Đang đọc Start Menu…')
    invoke<Entry[]>('installed').then(entries=>{
      const list=entries.map(([id,label]):Entry=>['win:'+id,label])
      fill(list);localStorage.appLibrary=String(Date.now());note('')
    }).catch(()=>note('Không đọc được Start Menu'))
  }
  return ()=>window.removeEventListener('storage',sync)
 },[version])
 const toggle=(entry:Entry)=>{
  const next=pins.some(p=>p[0]===entry[0])?pins.filter(p=>p[0]!==entry[0]):[...pins,entry]
  save(next);localStorage.glassPins=JSON.stringify(next)
 }
 const reorder=(from:number,to:number)=>{
    const next=pins.slice()
    next.splice(to,0,...next.splice(from,1))
    save(next);localStorage.glassPins=JSON.stringify(next)
 }
 return {library,pins,toggle,status,reorder,reload:()=>refresh(v=>v+1)}
}
function TaskList({items,pins,run,toggle,horizontal,reorder}:{reorder:(from:number,to:number)=>void,horizontal:boolean,items:Task[],pins:Entry[],run:(id:string)=>void,toggle:(entry:Entry)=>void}){
 const list=useRef<HTMLDivElement>(null)
 const clickBlocked=useRef(false)
 const [target,mark]=useState(-1)
 const origin=useRef(0)
 const [height,measure]=useState(240)
 useEffect(()=>{
  const observer=new ResizeObserver(([entry])=>measure(horizontal?entry.contentRect.width:entry.contentRect.height))
  observer.observe(list.current!)
  return ()=>observer.disconnect()
 },[horizontal])
 const active=items.find(t=>t[3])?.[0]
 useEffect(()=>{list.current?.querySelector('[aria-current=true]')?.scrollIntoView({block:'nearest',inline:'nearest'})},[active,items.length,pins.length,height])
 const last=useRef(new Map<string,number>())
 const norm=(s:string)=>clean(s).replace(/\.exe$/,'').replace(/[^a-z0-9]/g,'')
 const aliases:Record<string,string>={files:'explorer',notes:'notepad',task:'taskmgr',paint:'mspaint',snip:'snippingtool',terminal:'windowsterminal',settings:'systemsettings',calc:'calculatorapp'}
 const groups=new Map<string,Task[]>()
 for(const t of items){
  const exe=norm(t[4])
  const pin=pins.find(([key,label])=>{
    if(!exe)return false
    if(!key.startsWith('win:'))return aliases[key]===exe
    const id=key.slice(4).split(/[\\/]/).pop()||''
    return norm(id)===exe||norm(label)===exe||norm(id.replace(/^electron\.app\./i,''))===exe
  })
  const key=pin?.[0]??(!exe||['applicationframehost','rundll32','javaw','python','pythonw'].includes(exe)?'window:'+t[0]:'exe:'+exe)
  const bucket=groups.get(key)||[]
  bucket.push(t);groups.set(key,bucket)
 }
 const switchTo=(key:string,group:Task[])=>{
   const index=group.findIndex(t=>t[3]||t[0]===last.current.get(key))
   const [id,pid]=group[(index+1)%group.length]
   last.current.set(key,id)
   invoke('activate',{id,pid}).catch(()=>{})
 }
 const unpinned=Array.from(groups).filter(([key])=>!pins.some(p=>p[0]===key))
 const count=unpinned.length+pins.length
 const rows=Math.min(5,count)
 const size=Math.max(1,Math.min(count>5?45:48,Math.floor((height-12)/Math.max(1,rows))))
 return <div ref={list} className="taskSpace"><div className="tasks" onWheel={e=>{if(horizontal&&e.deltaY)e.currentTarget.scrollLeft+=e.deltaY}} data-scroll={count>5} aria-label="Ứng dụng" role="group" style={{'--task':size+'px',[horizontal?'width':'height']:rows*size+12} as React.CSSProperties}>
 <Lagoon vertical={!horizontal} group="taskTrack" selected={[...pins.map(p=>p[0]),...unpinned.map(([id])=>id)].findIndex(id=>groups.get(id)?.some(t=>t[3]))}>
 {pins.map((entry,i)=>{
  const group=groups.get(entry[0])||[]
  return <button className="pinnedApp" data-target={target===i} onPointerDown={e=>{
    if(e.button!==0)return
    clickBlocked.current=false
    origin.current=horizontal?e.clientX:e.clientY
    e.currentTarget.setPointerCapture(e.pointerId)
  }} onPointerMove={e=>{
    if(e.buttons!==1||!e.currentTarget.hasPointerCapture(e.pointerId))return
    const delta=(horizontal?e.clientX:e.clientY)-origin.current
    if(Math.abs(delta)>6)clickBlocked.current=true
    if(clickBlocked.current)mark(Math.max(0,Math.min(pins.length-1,i+Math.round(delta/size))))
  }} onPointerUp={()=>{if(target>=0&&target!==i)reorder(i,target);mark(-1)}} onPointerCancel={()=>mark(-1)} data-running={group.length>0} aria-current={group.some(t=>t[3])} key={entry[0]} title={entry[1]+(group.length?' · '+group.length+' cửa sổ':'')+' · Kéo để sắp xếp · Chuột phải để bỏ ghim'} onClick={e=>{if(!e.detail||!clickBlocked.current)group.length?switchTo(entry[0],group):run(entry[0])}} onContextMenu={e=>{e.preventDefault();toggle(entry)}}><StartIcon item={entry}/></button>
 })}
 {unpinned.map(([key,group])=><TaskIcon key={key} task={group.find(t=>t[3])||group[0]} activate={()=>switchTo(key,group)}/>)}</Lagoon></div></div>
}
function stable<T>(value:T){
 return (old:T)=>JSON.stringify(old)===JSON.stringify(value)?old:value
}
function Shell(){
 const [fullscreen,game]=useState(false),[saving,savePower]=useState(false)
 const [side,place]=useState(Number(localStorage.railSide)||0)
 const horizontal=side%2===1
 const [switcher,enable]=useState(localStorage.glassAlt==='1')
 const [desktopMode,managed]=useState(false)
 const [reflow,refreshArea]=useState(0)
 const [version,bump]=useState(0),[over,dragging]=useState(false)
 const [windows,showWindows]=useState<Task[]>([]),[cursor,index]=useState(0)
 const [page,set]=useState<Page>('closed'),[query,search]=useState(''),[now,time]=useState(new Date())
 const [info,update]=useState([-1,-1,-1,-1,-1,-1]),[song,track]=useState<Song|null>(null)
 const [vol,audio]=useState<[number,boolean]>([-1,false]),[notice,msg]=useState('')
 const [accent,tint]=useState(localStorage.accent||themes[0][1]),[opacity,shade]=useState(Number(localStorage.glassOpacity)||74)
 const [wide,widen]=useState(localStorage.hideRail!=='1'),[auto,hide]=useState(localStorage.hideRail==='1')
 const [name,identify]=useState('Windows')
 const focus=useFocusTimer()
 const {library,pins,toggle,status,reorder,reload}=useApps()
 const quota=useQuota((dock&&wide&&!fullscreen)||page==='perf')
 const startWasOpen=useRef(false)
 const newShot=useClipboardTracker(!dock)
 const [showClips,openClips]=useState(false)
 const [allApps,showAll]=useState(false)
 const apps=page==='apps'
 const open=page!=='closed'

 const [devices,bt]=useState<string[]>([])
 const [power,setPower]=useState<[boolean|null,boolean|null]>([null,null])
 const [network,net]=useState<[string,number]|null>(null)


 const [hidden,occlude]=useState(false)
 const [closing,fold]=useState(false)
 const hovering=useRef(false), activePage=useRef<Page>(page), focusId=useRef<number>()
 const phase=useRef(0)
 const pending=useRef<number>(), guard=useRef(false)
 const cancel=()=>window.clearTimeout(pending.current)
 const [tasks,showTasks]=useState<Task[]>([])
 const powerOpen=useRef(false),panelOpen=useRef(false)
 const releaseLater=(delay=300)=>{
  cancel()
  if(!auto)return
  pending.current=window.setTimeout(()=>{
   if(!hovering.current&&!powerOpen.current&&!panelOpen.current)fold(true)
  },delay)
 }
 useEffect(()=>{
  if(!native||dock)return
  localStorage.panelVisible=open?'1':'0'
  localStorage.glassPage=page
 },[open,page])
 useEffect(()=>{
  if(!dock||!native||fullscreen)return
  let live=true
  let order:number[]=[]
  let first=true
  async function read(){
   try{
    const items=await invoke<Task[]>('tasks')
    if(!live)return
    const ids=items.map(t=>t[0])
    const added=ids.filter(id=>!order.includes(id))
    order=[...order.filter(id=>ids.includes(id)),...added]
    items.sort((a,b)=>order.indexOf(a[0])-order.indexOf(b[0]))
    showTasks(stable(items))
    if(added.length&&!first&&auto){
      fold(false);widen(true);releaseLater(3500)
    }
    first=false
   }catch{}
  }
  const done=()=>{powerOpen.current=false;releaseLater()}
  const sync=(event:StorageEvent)=>{
    if(event.key==='railSide')place(Number(event.newValue)||0)
    if(event.key!=='panelVisible')return
    panelOpen.current=event.newValue==='1'
    if(panelOpen.current)cancel();else releaseLater()
  }
  window.addEventListener('storage',sync)
  window.addEventListener('power-closed',done)
  read()
  const timer=setInterval(read,saving?3000:wide?1500:2200)
  return ()=>{live=false;clearInterval(timer);window.removeEventListener('storage',sync);window.removeEventListener('power-closed',done)}
 },[auto,fullscreen,saving,wide])
 const go=(p:Page)=>{
   cancel();fold(false);activePage.current=p;set(p);search('');showAll(false);openClips(false)
 }
 useEffect(()=>{
   if(!native||dock)return
   function drop(e:Event){
     const stage=(e as CustomEvent).detail
     dragging(stage==='enter')
     if(stage!=='leave'){go('folders');if(stage==='drop')bump(v=>v+1)}
   }
   window.addEventListener('shelf-drop',drop)
   return ()=>window.removeEventListener('shelf-drop',drop)
 },[])
 useEffect(()=>{
   if(!native||dock)return
   invoke('switcher',{enabled:switcher}).catch(()=>{enable(false);localStorage.glassAlt='0';msg('Không thể bật Alt+Tab')})
   if(!switcher)return
   let list:Task[]=[],pos=0,queue=Promise.resolve()
   const change=(e:Event)=>{
     const delta=(e as CustomEvent<number>).detail
     queue=queue.then(async()=>{
       if(delta===0||delta===2){
         const task=list[pos]
         list=[]
         if(activePage.current==='switch')go('closed')
         if(delta===0&&task)await invoke('activate',{id:task[0],pid:task[1]})
         return
       }
       if(!list.length){
          list=await invoke<Task[]>('tasks')
          if(!list.length)return
          pos=Math.max(0,list.findIndex(t=>t[3]))
          showWindows(list);go('switch')
       }
       pos=(pos+delta+list.length)%list.length
       index(pos)
     }).catch(()=>{list=[];go('closed')})
   }
   window.addEventListener('switch-task',change)
   return ()=>window.removeEventListener('switch-task',change)
 },[switcher])
 useEffect(()=>{
   if(!apps)return
   const hideStart=()=>{if(!hovering.current&&activePage.current==='apps')fold(true)}
   window.addEventListener('blur',hideStart)
   return ()=>window.removeEventListener('blur',hideStart)
 },[apps])
 const close=()=>{
   cancel()
   if(dock){if(auto)fold(true);return}
   guard.current=hovering.current
   if(activePage.current!=='closed')fold(true)
 }
 const leave=()=>{
   hovering.current=false;guard.current=false;cancel()
   if(['folders','switch','perf','theme','focus'].includes(activePage.current))return
   if(open&&!apps&&activePage.current!=='apps'&&!closing)pending.current=window.setTimeout(close,300)
 }
 const openPill=()=>{go(newShot?'folders':'home');if(newShot)openClips(true)}
 const enter=()=>{
   hovering.current=true;cancel()
   if(closing&&!guard.current)fold(false)
   if(!open&&!guard.current)pending.current=window.setTimeout(openPill,hidden?130:60)
 }
 useEffect(()=>{
   if(!native)return
   function change(e:Event){
      const [hit,id,full,saver,external]=(e as CustomEvent<[boolean,number,boolean,boolean,boolean]>).detail
      game(full);savePower(saver)
      if(dock||!external)return
      occlude(hit)
      if(focusId.current!==id&&!over&&activePage.current!=="folders"&&activePage.current!=="switch"&&!apps&&!hovering.current&&open&&!closing)close()
      focusId.current=id
   }
   window.addEventListener('desktop-change',change)
   return ()=>window.removeEventListener('desktop-change',change)
 },[open,closing,over,apps])
 useEffect(()=>{if(native&&!dock)void invoke('observe_desktop')},[])
 useEffect(()=>{
   if(!native)return
   let timer=0,low=false
   const target=(value:boolean)=>{
     if(value===low)return
     low=value;void invoke('memory_target',{low}).catch(()=>{})
   }
   const idle=(event:PointerEvent)=>{
      if(event.relatedTarget)return
      clearTimeout(timer)
      if(fullscreen||(!open&&!dock)||(dock&&!wide))target(true)
      else timer=window.setTimeout(()=>target(true),saving?6000:15000)
   }
   const wake=()=>{clearTimeout(timer);target(false);timer=window.setTimeout(()=>target(true),saving?6000:15000)}
   window.addEventListener('pointerover',wake)
   window.addEventListener('pointerout',idle)
   if(fullscreen)target(true)
   else timer=window.setTimeout(()=>target(true),saving?6000:15000)
   return ()=>{
     clearTimeout(timer);window.removeEventListener('pointerover',wake);window.removeEventListener('pointerout',idle)
     target(false)
   }
 },[open,wide,fullscreen,saving])
 useEffect(()=>{
   if(!native)return
   let live=true,interval=0,check=0
   const ping=()=>invoke<boolean>('desktop_pulse')
   ping().then(on=>{
     if(!on||!live)return
     managed(true)
     if(!dock&&localStorage.managedAlt===undefined){localStorage.managedAlt='1';enable(true)}
     else if(!dock)enable(localStorage.managedAlt==='1')
     interval=window.setInterval(()=>void ping().catch(()=>{}),3000)
     check=window.setTimeout(()=>refreshArea(n=>n+1),3800)
   }).catch(()=>{})
   return ()=>{live=false;clearInterval(interval);clearTimeout(check)}
 },[])
 const expanded=dock?wide:open
 const tucked=!expanded&&hidden&&!newShot
 useEffect(()=>{
   let stopped=false,frame=0
   const reduced=matchMedia('(prefers-reduced-motion: reduce)').matches
   const end=closing?0:1
   const finish=()=>{
    if(stopped||!closing)return
    if(dock){widen(false);fold(false)}else go('closed')
   }
   async function move(){
    if(!native){finish();return}
    const start=phase.current
    if(!closing)await invoke('layout',{side,keep:dock&&!auto,expanded,launcher:apps,hidden:hidden&&!newShot,animate:expanded&&!reduced&&start===0})
    if(stopped)return
    if(!expanded){phase.current=0;return}
    const duration=(dock?205:closing?255:375)*Math.abs(end-start)
    const origin=performance.now()
    const tick=async(now:number)=>{
     if(stopped)return
     const t=reduced||!duration?1:Math.min(1,Math.max(0,(now-origin)/duration))
     const ease=closing?t*t*(3-2*t):1-Math.pow(1-t,4)
     phase.current=start+(end-start)*ease
     await invoke('reveal',{progress:phase.current,launcher:apps,hidden}).catch(()=>{})
     if(stopped)return
     if(t<1)frame=requestAnimationFrame(tick)
     else finish()
    }
    frame=requestAnimationFrame(tick)
   }
   move().catch(()=>{msg('Không thể đặt vị trí cửa sổ');finish()})
   return ()=>{stopped=true;cancelAnimationFrame(frame)}
 },[expanded,apps,closing,tucked,auto,side,reflow])
 useEffect(()=>cancel,[])
 useEffect(()=>{
  if(native&&!fullscreen&&(dock?wide:page==='home'||page==='perf')){
   let live=true
   let generation=0
   const read=()=>{
    const request=++generation
    const current=()=>live&&request===generation
    invoke<[boolean|null,boolean|null]>('radio_states').then(v=>{if(current())setPower(stable(v))}).catch(()=>{if(current())setPower([null,null])})
    invoke<string[]>('bluetooth').then(v=>{if(current())bt(stable(v))}).catch(()=>{if(current())bt([])})
    invoke<[string,number]>('wifi').then(v=>{if(current())net(stable<[string,number]|null>(v))}).catch(()=>{if(current())net(null)})
   }
   read()
   const timer=setInterval(read,saving?20000:dock?10000:5000)
   const sync=(e:StorageEvent)=>{if(e.key==='radioChanged')read()}
   window.addEventListener('storage',sync)
   window.addEventListener('refresh-radio',read)
   return ()=>{live=false;clearInterval(timer);window.removeEventListener('storage',sync);window.removeEventListener('refresh-radio',read)}
  }
 },[page,wide,saving,fullscreen])
 const [recent,history]=useState<string[]>(()=>JSON.parse(localStorage.glassRecent||'[]'))
 const [selected,pick]=useState(0)
 useEffect(()=>pick(0),[query,apps])
 const run=(id:string)=>{
  if(!native){msg('Mở trong Glass Shell để dùng phím tắt này');return}
  (id.startsWith('win:')?invoke('start_app',{key:id.slice(4)}):invoke('launch',{id})).then(()=>{
    if(apps){const next=[id,...recent.filter(v=>v!==id)].slice(0,6);history(next);localStorage.glassRecent=JSON.stringify(next)}
    close()
  }).catch(()=>msg('Không mở được ứng dụng'))
 }
 const sound=(value:number|null=null,toggle=false)=>invoke<[number,boolean]>('volume',{value,toggle}).then(v=>audio(stable(v))).catch(()=>audio([-1,false]))
 const music=(action='')=>invoke<Song>('media',{action}).then(v=>track(stable<Song|null>(v))).catch(()=>track(null))

 useEffect(()=>{
  if(native&&!dock)invoke<string>('profile').then(identify)
  function route(e:Event){
   const next=(e as CustomEvent<Page>).detail
   if(next==='closed'||activePage.current===next)close()
   else go(next)
  }
  function sync(){tint(localStorage.accent||themes[0][1]);shade(Number(localStorage.glassOpacity)||74)}
  window.addEventListener('open-panel',route)
  window.addEventListener('storage',sync)
  return ()=>{window.removeEventListener('open-panel',route);window.removeEventListener('storage',sync)}
 },[closing])
 useEffect(()=>{
  if(fullscreen||(dock&&!wide))return
  const details=page==='home'||page==='perf'
  let live=true
  function refresh(){
   const stamp=new Date()
   time(old=>Math.floor(old.getTime()/60000)===Math.floor(stamp.getTime()/60000)?old:stamp)
   if(native){
    if(details||dock||!open)invoke<number[]>('stats',{details}).then(v=>{if(live)update(stable(v))})
    if(details||dock)sound()
    if(page==='home')music()
   }
  }
  refresh()
  const timer=setInterval(refresh,details?3000:saving?20000:dock?6500:15000)
  return ()=>{live=false;clearInterval(timer)}
 },[page,wide,fullscreen,saving])
 useEffect(()=>{
  const resize=()=>document.documentElement.style.setProperty('--scale',String(Math.min(innerWidth/(dock?(horizontal?700:wide?56:2):apps?730:open?886:188),innerHeight/(dock?(horizontal?wide?56:2:600):apps?486:open?450:31),1)))
  resize();window.addEventListener('resize',resize)
  const key=(e:KeyboardEvent)=>{if(e.key==='Escape')close()}
  window.addEventListener('keydown',key)
  return ()=>{window.removeEventListener('resize',resize);window.removeEventListener('keydown',key)}
 },[open,apps,wide,side])
 useEffect(()=>{if(notice){const t=setTimeout(()=>msg(''),2400);return ()=>clearTimeout(t)}},[notice])
 const [cpu,ram,total,free,size,battery,charging]=info
 const direct=charging===2
 const batteryTitle=(direct?'Dùng nguồn ngoài · Pin không nạp thêm':charging===1?'Đang sạc':'Pin')+' · '+battery+'%'
 const clock=now.toLocaleTimeString('vi-VN',{hour:'2-digit',minute:'2-digit'})
 const date=now.toLocaleDateString('vi-VN',{weekday:'long',day:'numeric',month:'long'})
 const q=clean(query.trim())
 const all:Entry[]=apps?[...library,...shortcuts.filter(s=>!library.some(v=>v[1]===s[1])).map(([id,label]):Entry=>[id,label])]:[]
 const rank=([id,label]:Entry)=>(pins.some(p=>p[0]===id)?0:2)+(clean(label).startsWith(q)?0:1)
 const filtered=all.filter(([id,label])=>clean(label+' '+(id.startsWith('win:')?'':id)).includes(q)).sort((a,b)=>rank(a)-rank(b)||a[1].localeCompare(b[1],'vi'))

 const vars={'--accent':accent,'--tint':opacity/100} as React.CSSProperties
 const jump=(page:Page)=>native?invoke('navigate',{page}):go(page)
 const pages:[Page,string,LucideIcon][]=[['home','Tổng quan',LayoutGrid],['perf','Hiệu năng',Activity],['folders','Thư mục',Folder],['focus','Tập trung',Timer],['theme','Giao diện',Palette]]
 const networkName=network?.[0]||''
 const btName=devices.join(', ')
 const radio=(id:'wifi'|'bluetooth',name:string,compact=dock)=><RadioButton id={id} name={name} enabled={power[id==='wifi'?0:1]} compact={compact}
   settings={()=>run(id)} notify={(message,off)=>{
     if(off){if(id==='wifi')net(['',0]);else bt([])}
     msg(message)
     localStorage.radioChanged=String(Date.now())
     window.dispatchEvent(new Event('refresh-radio'))
   }}/>
 const radios=<>{radio('wifi',networkName)}{radio('bluetooth',btName)}</>
 if(dock)return <aside data-horizontal={horizontal} style={vars} className={wide?'rail':'edge'} data-closing={closing} onMouseEnter={()=>{hovering.current=true;cancel();fold(false);if(!wide)pending.current=window.setTimeout(()=>widen(true),125)}} onMouseLeave={()=>{hovering.current=false;cancel();if(wide&&auto)releaseLater(260)}}>
 {wide&&<><Optic liquid tint="#f4f9ff35" blur={5}/><div className="dockLead"><button className="logo" title="Glass Start" onPointerDown={()=>{startWasOpen.current=localStorage.glassPage==='apps'}} onClick={e=>{const opened=(e.detail>0&&startWasOpen.current)||localStorage.glassPage==='apps';startWasOpen.current=false;jump(opened?'closed':'apps')}}><svg viewBox="0 0 24 24" fill="currentColor"><path d="M2 2h9v9H2zM13 2h9v9h-9zM2 13h9v9H2zM13 13h9v9h-9z"/></svg></button>
 <button className="dockSettings" title="Cài đặt Windows" onClick={()=>run('settings')}><Settings/></button>
 <button className="railTime" title={date} onClick={()=>jump('home')}>{clock.slice(0,2)}<b>{clock.slice(3)}</b>{horizontal&&<small>{now.toLocaleDateString('vi-VN',{day:'2-digit',month:'2-digit'})}</small>}</button>
 </div>
 <TaskList reorder={reorder} horizontal={horizontal} items={tasks} pins={pins} run={run} toggle={toggle}/>
 <div className="dockEnd"><button className="planButton" title={quota.caption} aria-label={quota.caption} onClick={()=>jump('perf')}><Ring left={quota.primary?.left??null}/><small>{quota.provider==='Antigravity'?'AG':quota.provider.slice(0,6)}</small></button>
 <nav>{radios}<button title="Bật / tắt tiếng" onClick={()=>sound(null,true)}>{vol[1]?<VolumeX/>:<Volume2/>}</button>
 {battery>=0&&<button className="cell" data-charge={charging===1} title={batteryTitle} data-direct={direct} onClick={()=>run('battery')}>{direct?<PlugZap/>:charging===1?<BatteryCharging/>:<svg viewBox="0 0 26 15" aria-hidden><rect x="1" y="1" width="21" height="13" rx="3" fill="none" stroke="currentColor" strokeWidth="1.6"/><rect x="3" y="3" width={17*battery/100} height="9" rx="1.5" fill={battery<20?'#af354f':'currentColor'}/><path stroke="currentColor" strokeWidth="2" d="M24 5v5"/></svg>}{battery}%</button>}</nav>
 <button className="keep" role="switch" aria-label="Giữ thanh bên" aria-checked={!auto} title={auto?'Giữ thanh bên · Tắt':'Giữ thanh bên · Bật'} onClick={()=>{cancel();localStorage.hideRail=auto?'0':'1';hide(!auto);fold(!auto);if(auto)widen(true)}}><span/></button>
 <button className="power" title="Nguồn" aria-label="Nguồn" onClick={()=>{cancel();powerOpen.current=true;fold(false);invoke('power_menu').catch(()=>{powerOpen.current=false;releaseLater()})}}><Power/></button></div></>}</aside>
  const controls=<div className="controls"><button title="Bài trước" disabled={!song} onClick={()=>music('prev')}><SkipBack/></button><button className="play" title={song?'Phát / Tạm dừng':'Mở Spotify Web'} onClick={()=>song?music('play'):run('music')}>{song?.[2]?<Pause/>:<Play/>}</button><button title="Bài sau" disabled={!song} onClick={()=>music('next')}><SkipForward/></button></div>

 const metrics:[string,number,string,LucideIcon,string][]=[
 ['CPU',cpu,Math.round(cpu)+'%',Cpu,'var(--accent)'],['RAM',ram<0?-1:100*ram/total,ram.toFixed(1)+' / '+Math.round(total)+' GB',MemoryStick,'#c9b7ef'],
 ['Ổ D',free<0?-1:100*(1-free/size),Math.round(free)+' GB trống',HardDrive,'#ffb69e'],['Pin',battery,battery+'%',direct?PlugZap:charging===1?BatteryCharging:BatteryMedium,direct?'#2777bd':charging===1?'#149c62':'#9bdec8']]
 const gauges=metrics.map(([label,n,value,Icon,color])=><div key={label} className="meter" data-charge={label==="Pin"&&charging===1} data-direct={label==="Pin"&&direct} title={label==='Pin'?batteryTitle:label+' · '+(n<0?'—':value)}><i style={{background:'conic-gradient('+color+' '+Math.max(0,n)+'%,#657f9e29 0)',color}}><Icon/></i><span>{label}<b>{n<0?'—':value}</b></span></div>)
 const player=<div className="player tile"><Optic liquid tint="#f7f7ffb8"/><Album song={song}/>
 <div className="details"><h2>{song?.[0]||'Chưa phát nhạc'}</h2><p>{song?.[1]||(!song?'Mở Spotify Web':'Windows Media')}</p>{controls}
 </div><TideVolume volume={vol[0]} muted={vol[1]} toggle={()=>sound(null,true)} change={n=>{audio([n,vol[1]]);sound(n)}}/></div>
 const theme=<section className="theme" key="theme"><h2>Màu kính</h2><div className="palette">{themes.map(([label,color])=><button key={color} aria-pressed={color===accent} onClick={()=>{localStorage.accent=color;tint(color)}}><i style={{background:color}}>{color===accent&&<Check/>}</i>{label}</button>)}</div>
 <label>Độ đậm của nền <b>{opacity}%</b><input type="range" min="45" max="100" value={opacity} style={{backgroundSize:(opacity-45)/55*100+'% 100%'}} onChange={e=>{localStorage.glassOpacity=e.target.value;shade(+e.target.value)}}/></label>
 <div className="positions"><strong>Vị trí Dock</strong>{['Trái','Trên','Phải','Dưới'].map((name,i)=><button key={i} aria-pressed={side===i} onClick={()=>{localStorage.railSide=String(i);place(i)}}>{name}</button>)}<button role="switch" aria-checked={switcher} onClick={()=>{localStorage[desktopMode?'managedAlt':'glassAlt']=switcher?'0':'1';enable(!switcher)}}>Alt+Tab · {switcher?'Glass':'Windows'}</button></div>
 <div className="actions">
 <button onClick={()=>run('wallpaper')}><Monitor/>Hình nền Windows</button><button onClick={()=>run('exit')}><X/>Đóng Glass Shell</button></div></section>
 const suggested=!apps?[]:[...recent.map(key=>all.find(e=>e[0]===key)),...all.filter(e=>/brave|chrome|antigravity|codex|spotify|visual studio code|explorer|notepad/i.test(e[1])),...shortcuts.map(s=>[s[0],s[1]] as Entry)]
 const seen=new Set<string>()
 function unique(rows:(Entry|undefined)[],max=Infinity){
   const out:Entry[]=[]
   for(const entry of rows)if(entry&&!seen.has(entry[0])&&out.length<max){out.push(entry);seen.add(entry[0])}
   return out
 }
 const math=q.match(/^(-?\d+(?:[.,]\d+)?)\s*([+*/x-])\s*(-?\d+(?:[.,]\d+)?)$/)
 const a=Number(math?.[1].replace(',','.')),b=Number(math?.[3].replace(',','.'))
 const answer=math?({'+':a+b,'-':a-b,'*':a*b,x:a*b,'/':a/b} as Record<string,number>)[math[2]]:NaN
 const sections:[string,Entry[]][]=!apps?[]:!q&&allApps?[['Tất cả ứng dụng',filtered]]:q?[['Phù hợp nhất',filtered.slice(0,1)],['Kết quả khác',filtered.slice(1)]]:[['Đã ghim',unique(pins,12)],['Gợi ý & gần đây',unique(suggested,6)],['Công cụ Windows',unique(shortcuts.slice(8).map(([id,name])=>[id,name] as Entry))],['Tất cả ứng dụng',unique(filtered)]]
 const choices=sections.flatMap(s=>s[1])
 let k=0
 const launcher=<section className="launcher" data-tiles={!q&&!allApps} key="apps"><Optic liquid blur={10} tint="#eef6ff99"/>
 <label><Search/><input autoFocus placeholder="Tìm ứng dụng, cài đặt và công cụ…" value={query} onChange={e=>search(e.target.value)} onKeyDown={e=>{
 if(e.nativeEvent.isComposing||!choices.length)return
 if(e.key==='Enter')run(choices[selected]?.[0]||choices[0][0])
 const cols=q||allApps?3:6
 const step=({ArrowUp:-cols,ArrowDown:cols,ArrowLeft:-1,ArrowRight:1} as Record<string,number>)[e.key]
 if(step&&(!query||Math.abs(step)===3)){e.preventDefault();pick(Math.max(0,Math.min(choices.length-1,selected+step)))}
 }}/>
 <button title="Đọc lại Start Menu" onClick={reload}><RefreshCw/></button><button title="Đóng" onClick={close}><X/></button></label>
 <section className="startTop"><strong>Glass Start</strong><button onClick={()=>{search('');showAll(!allApps)}}>{allApps?'Quay lại':'Tất cả ứng dụng'}<ChevronRight/></button></section>
 <div className="catalog" key={q+allApps}>{Number.isFinite(answer)&&<h3>{query} = {answer.toLocaleString("vi-VN",{maximumFractionDigits:10})}</h3>}{status&&<b>{status}</b>}{sections.map(([heading,entries])=>entries.length>0&&<section key={heading}><h3>{heading}<span>{entries.length}</span></h3><div>{entries.map(entry=>{
  const [id,label]=entry,marked=pins.some(v=>v[0]===id),idx=k++
  return <section className="result" key={id} data-selected={selected===idx} ref={el=>{if(el&&idx===selected&&document.activeElement?.tagName==='INPUT'&&el.dataset.seen!==String(selected)){el.scrollIntoView({block:'nearest'});el.dataset.seen=String(selected)}else if(el&&idx!==selected)delete el.dataset.seen}}><button className="startApp" title={label} onClick={()=>run(id)}><StartIcon item={entry}/><b>{label}</b></button>
  <button className="marker" aria-pressed={marked} title={(marked?'Bỏ ghim ':'Ghim ')+label} onClick={()=>toggle(entry)}>{marked?<PinOff/>:<Pin/>}</button></section>
 })}</div></section>)}{!choices.length&&!status&&!math&&<p>Không tìm thấy ứng dụng.</p>}</div>
 <footer className="startFoot"><b>{name.slice(0,1).toUpperCase()}</b><strong>{name}</strong><button onClick={()=>go('folders')}><Folder/>Thư mục</button><button onClick={()=>go('theme')}><Palette/>Giao diện</button><button onClick={()=>run('settings')}><Settings/>Cài đặt</button></footer></section>
 return <main style={vars} className={apps?'apps':open?'sheet':'pill'} data-closing={closing} data-tucked={tucked} onMouseEnter={enter} onMouseLeave={leave}>
 {!open?<button onClick={openPill}><Orbit/><b>{newShot?'Ảnh mới':focus.running?focus.display:clock}</b>{newShot?<Copy/>:<AudioLines/>}{battery>=0?<span title={batteryTitle} data-direct={direct} data-charge={charging===1}>{direct?<PlugZap/>:charging===1&&<Zap/>}{battery}%</span>:<Wifi/>}</button>:apps?launcher:<>
 <header><Optic liquid tint="#f4f9ff35" blur={5}/><Lagoon selected={pages.findIndex(([id])=>id===page)}>{pages.map(([id,label,Icon])=><button key={id} aria-pressed={page===id} onClick={()=>go(id)}><Icon/>{label}</button>)}
 </Lagoon><button title="Ứng dụng" onClick={()=>go('apps')}><Search/></button>


 <button title="Thu gọn" onClick={close}><ChevronUp/></button></header>
 <article key={page} className={page}>
 {page==='home'?<>
 <button className="sky tile" onClick={()=>go('focus')}><Timer/><span>{focus.display}<small>{focus.running?'Đang tập trung':'Tập trung'}</small></span></button>
 <div className="user tile"><Optic liquid tint="#f7fbff80"/><span>{name.slice(0,1).toUpperCase()}</span><div><b>{name}</b><small>{date}</small></div>
 {radios}<button title="Cài đặt Windows" onClick={()=>run('settings')}><Settings/></button></div>
 <div className="time tile"><Optic liquid tint="#ffffff99"/><CalendarDays/><strong>{clock.slice(0,2)}</strong><strong>{clock.slice(3)}</strong><span>{now.getDate()}/{now.getMonth()+1}</span></div>
 <Calendar now={now}/><button title="Hiệu năng" className="gauges tile" onClick={()=>go('perf')}>{gauges}</button>{player}<Brightness/></>:page==='perf'?<><div className="resources">{gauges}</div>{quota.view}<div className="actions">{radio('wifi',networkName,false)}<button onClick={()=>run('task')}><Activity/>Task Manager</button><button onClick={()=>run('battery')}><BatteryMedium/>Nguồn và pin</button><button onClick={()=>run('sound')}><Headphones/>Âm thanh</button></div></>:page==='folders'?<Folders version={version} over={over} showClips={showClips}/>:page==='switch'?<div className="switchGrid">{windows.map((task,i)=><section key={task[0]} ref={el=>{if(i===cursor)el?.scrollIntoView({block:'nearest'})}} aria-current={cursor===i}><TaskIcon task={task} activate={()=>invoke('activate',{id:task[0],pid:task[1]}).then(close)}/><span>{task[2]}</span></section>)}</div>:page==='focus'?<FocusTools timer={focus.view}/>:theme}
 </article></>}
 {notice&&<output>{notice}</output>}</main>
}
