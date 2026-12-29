import {useEffect,useRef,useState} from 'react'
import {invoke,isTauri} from '@tauri-apps/api/core'
import {Folder,FolderOpen,FileText,Clipboard,Inbox,Monitor,Download,Image,RefreshCw,X,Copy,CloudUpload} from 'lucide-react'
import {Optic} from './Optic'

type Plan=[string,string|number,[number,number,number|string|null,string?][]]
export function usePlans(active:boolean){
 const [plans,set]=useState<Plan[]>([])
 useEffect(()=>{
   if(!active||!isTauri())return
   const read=()=>invoke<Plan[]>('plans').then(set).catch(()=>set([]))
   read()
   const timer=setInterval(read,60000)
   return ()=>clearInterval(timer)
 },[active])
 return plans.flatMap(([provider,time,rows])=>rows.length===0?[{provider,cycle:'Chưa có số liệu',detail:'Chờ cập nhật',left:null,title:provider+' · Chưa có số liệu'}]:rows.map(([minutes,used,reset,model])=>{
    const seen=new Date(typeof time==="number"&&time<1e11?time*1000:time)
    const end=typeof reset==="string"?Date.parse(reset):reset&&reset<1e11?reset*1000:reset
    const expired=Date.now()> (end||(minutes?seen.getTime()+minutes*60000:Infinity))
    const left=expired?null:Math.round(Math.min(100,Math.max(0,100-used)))
    const cycle=model?model:!minutes?'Hạn mức':minutes%1440===0?minutes/1440+' ngày':minutes%60===0?minutes/60+' giờ':minutes+' phút'
    const format=(date:Date)=>date.toLocaleString('vi-VN',{day:'2-digit',month:'2-digit',hour:'2-digit',minute:'2-digit'})
    const detail=expired?'Chờ cập nhật':end?'Đặt lại '+format(new Date(end)):isNaN(seen.getTime())?'Chưa có thời điểm':'Ghi nhận '+format(seen)
    return {provider,cycle,detail,left,title:provider+' · '+cycle+' · '+(left===null?'':'còn '+left+'% · ')+detail}
 }))
}
export function Ring({left}:{left:number|null}){
 return <i className="quota" style={{background:'conic-gradient('+(left!==null&&left<15?'#c05a42':'#247ccb')+' '+(left||0)+'%,#34577e24 0)'}}><b>{left===null?'AI':left+'%'}</b></i>
}
const places=[['stash','Khay tạm',Inbox],['downloads','Tải xuống',Download],['docs','Tài liệu',Folder],['desktop','Desktop',Monitor],['pictures','Hình ảnh',Image],['clips','Bảng tạm',Clipboard]] as const
type Item=[string,string,boolean]

export function useClipboardTracker(enabled:boolean){
 const [image,newImage]=useState(false)
 useEffect(()=>{
   if(!enabled||!isTauri())return
   let active=true,last=-1,busy=false,pending=false,timeout=0
   async function tick(){
     if(busy){pending=true;return}
     busy=true
     try{
       const [seq,picture]=await invoke<[number,boolean]>('clip_tick',{enabled:localStorage.clipTracking!=='off'})
       if(active&&last!==seq){
         if(last!==-1&&picture){
            newImage(true);window.clearTimeout(timeout)
            timeout=window.setTimeout(()=>newImage(false),8000)
         }else newImage(false)
         last=seq;window.dispatchEvent(new Event('new-clip'))
       }
     }catch{}finally{busy=false;if(pending&&active){pending=false;void tick()}}
   }
   tick()
   window.addEventListener("clip-changed",tick)
   const timer=setInterval(tick,30000)
   return ()=>{active=false;window.removeEventListener("clip-changed",tick);clearInterval(timer);window.clearTimeout(timeout)}
 },[enabled])
 return image
}
function Picture({id}:{id:string}){
 const [url,set]=useState('')
 useEffect(()=>{
    let active=true,src=''
    invoke<ArrayBuffer>('clip_image',{key:id}).then(raw=>{
      if(!active)return
      const png=new Uint8Array(raw)[0]===137
      src=URL.createObjectURL(new Blob([raw],{type:png?'image/png':'image/bmp'}))
      set(src)
    }).catch(()=>{})
    return ()=>{active=false;if(src)URL.revokeObjectURL(src)}
 },[id])
 return url?<img alt="Ảnh đã sao chép" draggable={false} src={url}/>:<Image/>
}
export function Folders({version,over,showClips}:{version:number,over:boolean,showClips:boolean}){
 const [id,select]=useState(showClips?'clips':'stash'),[rows,set]=useState<Item[]>([]),[error,warn]=useState(''),[rev,refresh]=useState(0)
 const [tracking,track]=useState(localStorage.clipTracking!=='off'),[history,win]=useState(false),[query,search]=useState('')
 const drag=useRef<{x:number,y:number}|null>(null)
 const moved=useRef(false)
 const [carry,carrying]=useState(false)
 const toStash=(x:number,y:number)=>!!document.elementFromPoint(x,y)?.closest('[data-tray="true"]')
 const clip=id==='clips',stash=id==='stash'
 useEffect(()=>{select(showClips?'clips':'stash')},[version,showClips])
 useEffect(()=>{search('');warn('');set([])},[id,history])
 useEffect(()=>{
  if(!clip||history||!tracking)return
  const read=()=>refresh(v=>v+1)
  window.addEventListener('new-clip',read)
  return ()=>window.removeEventListener('new-clip',read)
 },[clip,history,tracking])
 useEffect(()=>{
  let live=true
  const read=!clip?invoke<Item[]>('shelf',{id}):history?invoke<Item[]>('clips',{pick:null}):tracking?invoke<Item[]>('clip_list',{clear:false}):Promise.resolve([])
  read.then(items=>{if(live)set(items)}).catch(e=>{if(live)warn(String(e))})
  return ()=>{live=false}
 },[id,version,rev,tracking,history])
 function paste(){
   invoke<number>('paste_files').then(n=>{select('stash');search('');refresh(v=>v+1);warn('Đã thêm '+n+' tệp')}).catch(e=>warn(String(e)))
 }
 useEffect(()=>{
    if(!stash)return
    const key=(e:KeyboardEvent)=>{
       if(e.ctrlKey&&e.key.toLowerCase()==='v'&&!(e.target instanceof HTMLInputElement)){e.preventDefault();paste()}
    }
    window.addEventListener('keydown',key)
    return ()=>window.removeEventListener('keydown',key)
 },[stash])
 function action(path:string,action:string){
   warn('')
   const request=clip?(history?invoke('clips',{pick:path}):invoke('clip_pick',{key:path})):invoke('file_action',{id,path,action})
   request.then(()=>{if(action==='stash'){select('stash');search('');refresh(v=>v+1)}if(action==='forget')refresh(v=>v+1);if(clip)warn('Đã sao chép')}).catch(e=>warn(String(e)))
 }
 function toggle(){
   localStorage.clipTracking=tracking?'off':'on'
   track(!tracking);set([]);warn('')
   invoke('clip_tick',{enabled:!tracking}).then(()=>refresh(v=>v+1))
 }
 const shown=rows.filter(([,name])=>name.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()))
 return <section className="shelfView" data-carry={carry}><Optic liquid tint="#f7fbffab"/>
 <div className="places">{places.map(([key,label,Icon])=><button key={key} data-tray={key==='stash'} aria-pressed={id===key} onClick={()=>select(key)}><Icon/>{label}</button>)}</div>
 <section><div className="shelfHead"><b>{places.find(p=>p[0]===id)?.[1]}</b>
 <input aria-label="Lọc danh sách" placeholder="Tìm trong mục này…" value={query} onChange={e=>search(e.target.value)}/>
 {stash&&<button title="Dán tệp đã sao chép trong Explorer (Ctrl + V)" onClick={paste}><Clipboard/>Dán</button>}
 {stash&&<button className="addFile" onClick={()=>invoke<number>('pick_files').then(n=>{if(n)refresh(v=>v+1)}).catch(e=>warn(String(e)))}>+ Thêm tệp</button>}
 <button title="Làm mới" onClick={()=>{warn('');refresh(v=>v+1)}}><RefreshCw/></button>
 {!stash&&<button title="Mở trong Windows" onClick={()=>clip?invoke('launch',{id:'clipboard'}):action('','folder')}><FolderOpen/></button>}</div>
 <div className="clipTools">{clip&&<><button aria-pressed={!history} onClick={()=>win(false)}>Glass</button><button aria-pressed={history} onClick={()=>win(true)}>Win + V</button>
 {!history&&<><button onClick={toggle}>{tracking?'Tạm dừng & xóa':'Bật ghi nhớ'}</button>
 <button onClick={()=>invoke('clip_list',{clear:true}).then(()=>{set([]);warn('Đã dọn lịch sử Glass')})}>Dọn</button></>}</>}
 <small role="status">{error||(clip?(history?'Lịch sử Windows':'Tối đa 24 mục trong RAM · Bấm để sao chép'):stash?'Thả từ Explorer hoặc dán bằng Ctrl + V':'Kéo vào Khay tạm hoặc bấm biểu tượng khay để thêm')}</small></div>
 <div className="fileGrid">{shown.map(([path,name,dir])=><div key={path}>
 <button title={clip?name:path} className={clip&&dir?'clipPicture':''}
 onPointerDown={e=>{moved.current=false;if(!clip&&e.button===0){drag.current={x:e.clientX,y:e.clientY};e.currentTarget.setPointerCapture(e.pointerId)}}}
 onPointerUp={e=>{
    if(drag.current&&moved.current&&toStash(e.clientX,e.clientY))action(path,'stash')
    drag.current=null;carrying(false)
 }}
 onPointerCancel={()=>{drag.current=null;carrying(false)}}
 onPointerMove={e=>{
    const p=drag.current
    if(!p||e.buttons!==1||Math.hypot(e.clientX-p.x,e.clientY-p.y)<=5)return
    moved.current=true
    const inside=e.clientX>8&&e.clientX<innerWidth-8&&e.clientY>8&&e.clientY<innerHeight-8
    if(!stash&&inside){carrying(true);return}
    drag.current=null;carrying(false)
    if(e.currentTarget.hasPointerCapture(e.pointerId))e.currentTarget.releasePointerCapture(e.pointerId)
    action(path,'drag')
 }}
 onClick={e=>{if(!moved.current||!e.detail)action(path,'show')}}>
 {clip?(dir?<Picture id={path}/>:<Copy/>):dir?<Folder fill="#ffe1a1"/>:<FileText/>}{!(clip&&dir)&&<span>{name}</span>}</button>
 {!clip&&!stash&&<button title="Thêm vào Khay tạm" onClick={()=>action(path,'stash')}><Inbox/></button>}
 {stash&&<button title="Bỏ khỏi khay" onClick={()=>action(path,'forget')}><X/></button>}</div>)}</div>
 {(!shown.length||over)&&<div className="dropHere"><CloudUpload/><b>{over?'Thả vào khay tạm':query?'Không có kết quả':stash?'Thả tệp hoặc thư mục vào đây':clip?tracking||history?'Chưa có mục nào':'Đã tạm dừng':'Thư mục trống'}</b>{stash&&<small>Kéo ra ứng dụng khác để sao chép hoặc bấm Thêm tệp.</small>}</div>}
 </section></section>
}

type Todo={id:number,text:string,done:boolean}
export function FocusTools({timer}:{timer:React.ReactNode}){
 const [tab,choose]=useState(0)
 const [items,update]=useState<Todo[]>(()=>JSON.parse(localStorage.glassTodos||'[]'))
 const [entry,type]=useState('')
 const [from,start]=useState(Number(localStorage.glassWatchStart)||0)
 const [elapsed,record]=useState(Number(localStorage.glassWatchMs)||0)
 const [now,tick]=useState(Date.now)
 useEffect(()=>{
    if(!from||tab!==1)return
    tick(Date.now())
    const handle=setInterval(()=>tick(Date.now()),100)
    return ()=>clearInterval(handle)
 },[tab,from])
 function save(next:Todo[]){update(next);localStorage.glassTodos=JSON.stringify(next)}
 function watch(time:number,ms:number){
   start(time);record(ms);tick(Date.now())
   localStorage.glassWatchStart=String(time);localStorage.glassWatchMs=String(ms)
 }
 const ms=elapsed+(from?Math.max(0,now-from):0)
 const clock=[ms/3600000,ms/60000%60,ms/1000%60].map(n=>String(Math.floor(n)).padStart(2,'0')).join(':')
 return <section className="focusTools">
 <div className="focusNav">{['Hẹn giờ','Bấm giờ','Việc cần làm'].map((label,i)=><button key={label} aria-pressed={tab===i} onClick={()=>choose(i)}>{label}</button>)}</div>
 {tab===0?timer:tab===1?<section className="stopwatch"><strong>{clock}<small>.{Math.floor(ms/100)%10}</small></strong>
 <div><button onClick={()=>from?watch(0,elapsed+Date.now()-from):watch(Date.now(),elapsed)}>{from?'Tạm dừng':elapsed?'Tiếp tục':'Bắt đầu'}</button>
 <button onClick={()=>watch(0,0)}>Đặt lại</button></div></section>:
 <section className="todo"><form onSubmit={e=>{e.preventDefault();if(entry.trim()){save([{id:Date.now(),text:entry.trim(),done:false},...items]);type('')}}}>
 <input value={entry} maxLength={240} onChange={e=>type(e.target.value)} placeholder="Thêm việc cần làm…"/><button>Thêm</button></form>
 <div>{items.map(task=><div key={task.id}><label><input type="checkbox" checked={task.done} onChange={()=>save(items.map(t=>t===task?{...t,done:!t.done}:t))}/><span>{task.text}</span></label><button title="Bỏ việc này" onClick={()=>save(items.filter(t=>t!==task))}><X/></button></div>)}</div></section>}
 </section>
}
export function useQuota(active:boolean){
 const plans=usePlans(active)
 const [provider,select]=useState(localStorage.aiProvider||'Codex')
 const [model,choose]=useState(localStorage.aiModel||'')
 useEffect(()=>{
   const sync=(e:StorageEvent)=>{
     if(e.key==='aiProvider')select(e.newValue||'Codex')
     if(e.key==='aiModel')choose(e.newValue||'')
   }
   window.addEventListener('storage',sync)
   return ()=>window.removeEventListener('storage',sync)
 },[])
 const services=Array.from(new Set(['Codex','Antigravity','Claude',...plans.map(p=>p.provider)]))
 const rows=plans.filter(p=>p.provider===provider&&p.cycle!=='Chưa có số liệu')
 const models=provider==='Antigravity'&&rows.length>0
 const primary=(models&&rows.find(p=>p.cycle===model))||rows.find(p=>p.left!==null)||rows[0]
 const visible=models?[primary]:rows
 const caption=provider+' · '+(primary?.left==null?'Chờ cập nhật':primary.left+'% còn lại')
 const view=<section className="plans quotaPicker">
 <div className="quotaTabs"><strong>Hạn mức AI</strong>{services.map(id=><button key={id} aria-pressed={provider===id} onClick={()=>{localStorage.aiProvider=id;select(id)}}>{id}</button>)}</div>
 <div className="quotaRows">
 {models&&<select aria-label="Mô hình Antigravity" value={primary.cycle} onChange={e=>{localStorage.aiModel=e.target.value;choose(e.target.value)}}>{rows.map(p=><option key={p.cycle}>{p.cycle}</option>)}</select>}
 {visible.map((p,i)=><div className="quotaItem" key={i} title={p.title}><Ring left={p.left}/><span>{models?'Hạn mức':p.cycle}{p.left!==null?' · còn '+p.left+'%':''}<small>{p.detail}</small></span></div>)}
 {!rows.length&&<span>Chưa có dữ liệu hạn mức từ {provider} trên máy.</span>}
 </div></section>
 return {view,caption,primary,provider}
}
