use std::{path::{Path,PathBuf},fs,io::{Read,Seek,SeekFrom},sync::Mutex};
use serde_json::{Value,json};
use windows::{core::HSTRING,Win32::{System::{Ole::*,Com::IDataObject},UI::Shell::*}};

fn entries(path:&Path)->Vec<PathBuf>{
    fs::read_dir(path).into_iter().flatten().flatten().map(|e|e.path()).collect()
}
fn latest(path:&Path,n:usize)->Vec<PathBuf>{
    let mut list=entries(path);
    list.sort_unstable_by(|a,b|b.cmp(a));
    list.truncate(n);
    list
}
fn codex(root:&Path)->Option<Value>{
    let mut files=Vec::new();
    for year in latest(&root.join("sessions"),2){
        for month in latest(&year,2){
            for day in latest(&month,4){
                for path in entries(&day){
                    if path.extension().is_some_and(|ext|ext=="jsonl"){
                        if let Ok(time)=path.metadata().and_then(|m|m.modified()){files.push((time,path))}
                    }
                }
            }
        }
    }
    files.sort_by_key(|v|std::cmp::Reverse(v.0));
    for (_,path) in files.into_iter().take(12){
        let Ok(mut f)=fs::File::open(path) else{continue};
        if f.seek(SeekFrom::Start(f.metadata().ok()?.len().saturating_sub(1024*1024))).is_err(){continue}
        let mut bytes=Vec::new();
        if f.take(1024*1024).read_to_end(&mut bytes).is_err(){continue}
        for line in bytes.rsplit(|b|*b==b'\n'){
            if !line.windows(13).any(|s|s==br#""rate_limits""#){continue}
            let Ok(record)=serde_json::from_slice::<Value>(line) else{continue};
            let limits=&record["payload"]["rate_limits"];
            if limits["limit_id"].as_str().is_some_and(|id|id!="codex"&&!id.is_empty()){continue}
            let rows:Vec<_>=["primary","secondary"].iter().filter_map(|&key|{
                let w=&limits[key];
                Some(json!([w["window_minutes"].as_u64().unwrap_or(if key=="primary"{300}else{10080}),w["used_percent"].as_f64()?,w["resets_at"]]))
            }).collect();
            if !rows.is_empty(){return Some(json!(["Codex",record["timestamp"],rows]))}
        }
    }
    None
}
fn claude()->Option<Value>{
    let local=PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let mut dirs=entries(&local.join("Claude-Data"));
    dirs.push(PathBuf::from(std::env::var_os("APPDATA")?).join("Claude"));
    dirs.extend(entries(&local.join("Packages")).into_iter().filter(|d|d.file_name().unwrap_or_default().to_string_lossy().to_lowercase().starts_with("claude_")).map(|p|p.join(r"LocalCache\Roaming\Claude")));
    let (_,path)=dirs.into_iter().filter_map(|dir|{
        let p=dir.join("plan-usage-history.json");
        Some((p.metadata().ok()?.modified().ok()?,p))
    }).max()?;
    let data:Value=serde_json::from_reader(fs::File::open(path).ok()?).ok()?;
    let last=data["samples"].as_array()?.iter().max_by_key(|s|s["t"].as_u64())?;
    let rows:Vec<_>=[("fh",300),("sd",10080)].into_iter().filter_map(|(k,m)|Some(json!([m,last["u"][k].as_f64()?,null]))).collect();
    Some(json!(["Claude",last["t"],rows]))
}
#[tauri::command]
pub async fn plans()->Vec<Value>{
    tauri::async_runtime::spawn_blocking(||{
        let home=std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(||PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".codex"));
        let mut result:Vec<Value>=[codex(&home),claude(),crate::antigravity::plan()].into_iter().flatten().collect();
        let base=std::env::var_os("T3CODE_HOME").map(PathBuf::from).unwrap_or_else(||PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".t3"));
        for p in entries(&base.join("caches")){
            if !p.extension().is_some_and(|e|e=="json")||!p.metadata().is_ok_and(|m|m.len()<2097152){continue}
            let Some(cache)=fs::File::open(p).ok().and_then(|f|serde_json::from_reader::<_,Value>(f).ok()) else{continue};
            if cache["enabled"]==false{continue}
            let limits=&cache["usageLimits"];
            let Some(items)=limits["windows"].as_array() else{continue};
            let rows:Vec<_>=items.iter().filter_map(|item|Some(json!([item["windowDurationMins"].as_u64().unwrap_or(0),item["usedPercent"].as_f64()?,item["resetsAt"]]))).collect();
            if !rows.is_empty(){result.push(json!([format!("T3 · {}",cache["driver"].as_str().unwrap_or("AI")),limits["checkedAt"],rows]))}
        }
        result
    }).await.unwrap_or_default()
}

static STASH:Mutex<Vec<PathBuf>>=Mutex::new(Vec::new());
pub fn remember(paths:Vec<PathBuf>){
    let mut list=STASH.lock().unwrap();
    for p in paths{
        list.retain(|old|old!=&p);
        list.insert(0,p);
    }
    list.truncate(100);
}
pub fn forget(p:&Path){STASH.lock().unwrap().retain(|v|v!=p);}
fn folder(id:&str)->Option<PathBuf>{
    use windows::Win32::System::Com::CoTaskMemFree;
    let guid=match id{"docs"=>FOLDERID_Documents,"desktop"=>FOLDERID_Desktop,"downloads"=>FOLDERID_Downloads,"pictures"=>FOLDERID_Pictures,_=>return None};
    unsafe{
        let ptr=SHGetKnownFolderPath(&guid,KF_FLAG_DEFAULT,None).ok()?;
        let path=ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.0.cast()));
        path.map(PathBuf::from)
    }
}
#[tauri::command]
pub async fn shelf(id:String)->Vec<(String,String,bool)>{
    tauri::async_runtime::spawn_blocking(move||{
        let mut list=if let Some(dir)=folder(&id){entries(&dir)}else{STASH.lock().unwrap().clone()};
        if id!="stash"{list.sort_by_cached_key(|p|std::cmp::Reverse(p.metadata().and_then(|m|m.modified()).ok()))}
        list.into_iter().filter(|p|!p.ends_with("desktop.ini")).take(150).map(|p|(p.to_string_lossy().into_owned(),p.file_name().unwrap_or_default().to_string_lossy().into_owned(),p.is_dir())).collect()
    }).await.unwrap_or_default()
}
#[tauri::command]
pub async fn file_action(window:tauri::WebviewWindow,id:String,path:String,action:String)->Result<(),String>{
    let p=PathBuf::from(path);
    if action=="forget"{forget(&p);return Ok(())}
    let dir=folder(&id);
    if action=="folder"{
        std::process::Command::new("explorer.exe").arg(dir.ok_or("folder")?).spawn().map_err(|e|e.to_string())?;
        return Ok(())
    }
    if !(STASH.lock().unwrap().contains(&p)||dir.as_deref().is_some_and(|d|p.parent()==Some(d)))||!p.exists(){return Err("Tệp không còn ở vị trí này".into())}
    if action=="stash"{remember(vec![p]);return Ok(())}
    if action=="show"{
        let mut cmd=std::process::Command::new("explorer.exe");
        if !p.is_dir(){cmd.arg("/select,");}
        cmd.arg(p).spawn().map_err(|e|e.to_string())?;
        return Ok(())
    }
    if action!="drag"{return Err("action".into())}
    let hwnd=window.hwnd().map_err(|e|e.to_string())?.0 as usize;
    let (tx,rx)=std::sync::mpsc::channel();
    window.run_on_main_thread(move||unsafe{
        let result=(||->windows::core::Result<()>{
            let obj=drag_object(&p)?;
            let _=ReleaseCapture();
            let owner=windows::Win32::Foundation::HWND(hwnd as *mut _);
            SHDoDragDrop(Some(owner),&obj,None,DROPEFFECT_COPY)?;
            Ok(())
        })();
        let _=tx.send(result.map_err(|e|e.to_string()));
    }).map_err(|e|e.to_string())?;
    tauri::async_runtime::spawn_blocking(move||rx.recv().unwrap_or_else(|_|Err("Kéo tệp bị gián đoạn".into()))).await.map_err(|e|e.to_string())?
}

use windows::{ApplicationModel::DataTransfer::{Clipboard,StandardDataFormats,SetHistoryItemAsContentStatus},Win32::{Foundation::{LPARAM,WPARAM,LRESULT},UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}}};
#[tauri::command]
pub async fn clips(pick:Option<String>)->Result<Vec<(String,String)>,String>{
    if !Clipboard::IsHistoryEnabled().unwrap_or(false){return Err("Bật lịch sử bảng tạm trong Windows (Win + V)".into())}
    async fn read(pick:Option<String>)->windows::core::Result<Vec<(String,String)>>{
        let mut result=Vec::new();
        let items=Clipboard::GetHistoryItemsAsync()?.await?.Items()?;
        for idx in 0..items.Size()?{
            let item=items.GetAt(idx)?;
            let key=item.Id()?.to_string();
            if let Some(id)=&pick{
                if id==&key&&Clipboard::SetHistoryItemAsContent(&item)?==SetHistoryItemAsContentStatus::Success{return Ok(result)}
            }else{
                let content=item.Content()?;
                let label=if content.Contains(&StandardDataFormats::Text()?)?{
                    content.GetTextAsync()?.join()?.to_string().chars().take(160).collect()
                }else if content.Contains(&StandardDataFormats::Bitmap()?)?{"Hình ảnh".into()}else{"Tệp hoặc dữ liệu".into()};
                result.push((key,label))
            }
        }
        if pick.is_some(){return Err(windows::core::Error::empty())}
        Ok(result)
    }
    read(pick).await.map_err(|_|"Không đọc được lịch sử bảng tạm".into())
}
use std::sync::atomic::{AtomicBool,Ordering::Relaxed};
static ENABLED:AtomicBool=AtomicBool::new(false);
static ALT_MODE:AtomicBool=AtomicBool::new(false);
static WIN_ALONE:AtomicBool=AtomicBool::new(false);
static SWITCHING:AtomicBool=AtomicBool::new(false);
static EVENTS:std::sync::OnceLock<std::sync::mpsc::Sender<i32>>=std::sync::OnceLock::new();
unsafe extern "system" fn switch_key(code:i32,w:WPARAM,l:LPARAM)->LRESULT{
    if code>=0&&ENABLED.load(Relaxed){
        let key=(*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode as u16;
        let down=matches!(w.0 as u32,WM_SYSKEYDOWN|WM_KEYDOWN);
        if crate::desktop::managed()&&(*(l.0 as *const KBDLLHOOKSTRUCT)).flags.0&LLKHF_INJECTED.0==0{
            if key==VK_LWIN.0||key==VK_RWIN.0{
                if down{
                    if GetAsyncKeyState(key as i32)>=0{
                        WIN_ALONE.store([VK_MENU,VK_CONTROL,VK_SHIFT].iter().all(|v|GetAsyncKeyState(v.0 as i32)>=0),Relaxed);
                    }
                }else if WIN_ALONE.swap(false,Relaxed){
                    // Preserve the Windows key down for shortcuts. Cancel only the standalone Start action.
                    let mask=VIRTUAL_KEY(0xe8);
                    let input=[(mask,KEYBD_EVENT_FLAGS(0)),(mask,KEYEVENTF_KEYUP),(VIRTUAL_KEY(key),KEYEVENTF_EXTENDEDKEY|KEYEVENTF_KEYUP)].map(|(v,flags)|INPUT{
                        r#type:INPUT_KEYBOARD,Anonymous:INPUT_0{ki:KEYBDINPUT{wVk:v,dwFlags:flags,..Default::default()}}
                    });
                    if SendInput(&input,std::mem::size_of::<INPUT>() as i32)==3{
                        if let Some(tx)=EVENTS.get(){let _=tx.send(3);}
                        return LRESULT(1)
                    }
                }
            }else if down{WIN_ALONE.store(false,Relaxed)}
        }
        if ALT_MODE.load(Relaxed)&&key==VK_TAB.0&&down&&GetAsyncKeyState(VK_MENU.0 as i32)<0&&GetAsyncKeyState(VK_CONTROL.0 as i32)>=0{
            SWITCHING.store(true,Relaxed);
            if let Some(tx)=EVENTS.get(){let _=tx.send(if GetAsyncKeyState(VK_SHIFT.0 as i32)<0{-1}else{1});}
            return LRESULT(1)
        }
        if SWITCHING.load(Relaxed){
            let cancel=key==VK_ESCAPE.0&&down;
            if cancel||(!down&&[VK_MENU,VK_LMENU,VK_RMENU].iter().any(|k|k.0==key)){
                SWITCHING.store(false,Relaxed);
                if let Some(tx)=EVENTS.get(){let _=tx.send(if cancel{2}else{0});}
                if cancel{return LRESULT(1)}
            }
        }
    }
    CallNextHookEx(None,code,w,l)
}
#[tauri::command]
pub fn switcher(window:tauri::WebviewWindow,enabled:bool)->Result<(),String>{
    if window.label()!="main"{return Err("main".into())}
    static HOOK:Mutex<Option<usize>>=Mutex::new(None);
    let mut hook=HOOK.lock().unwrap();
    ALT_MODE.store(enabled,Relaxed);
    if !enabled&&!crate::desktop::managed(){
        ENABLED.store(false,Relaxed);
        SWITCHING.store(false,Relaxed);
        if let Some(h)=hook.take(){unsafe{let _=UnhookWindowsHookEx(HHOOK(h as *mut _));}}
        return Ok(())
    }
    if hook.is_some(){return Ok(())}
    EVENTS.get_or_init(||{
        let (tx,rx)=std::sync::mpsc::channel::<i32>();
        std::thread::spawn(move||{
            for n in rx{
                if n==3{
                    let _=window.eval("window.dispatchEvent(new CustomEvent('open-panel',{detail:'apps'}))");
                    let _=window.set_focus();
                    continue
                }
                let _=window.eval(format!("window.dispatchEvent(new CustomEvent('switch-task',{{detail:{n}}}))"));}
        });
        tx
    });
    *hook=Some(unsafe{SetWindowsHookExW(WH_KEYBOARD_LL,Some(switch_key),None,0)}.map_err(|e|e.to_string())?.0 as usize);
    ENABLED.store(true,Relaxed);
    Ok(())
}

pub fn shortcut(id:&str)->Result<(),String>{
    let (modifier,key)=match id{
        "start"=>(VK_LCONTROL,VK_ESCAPE),
        "view"=>(VK_LWIN,VK_TAB),
        "notifications"=>(VK_LWIN,VK_N),
        "desktop"=>(VK_LWIN,VK_D),
        "quick"=>(VK_LWIN,VK_A),
        _=>return Err("shortcut".into())
    };
    unsafe{
        if [VK_CONTROL,VK_SHIFT,VK_MENU,VK_RWIN,VK_LWIN].iter().any(|k|GetAsyncKeyState(k.0 as i32)<0){return Err("Nhả phím bổ trợ để tiếp tục".into())}
        let input=[(modifier,false),(key,false),(key,true),(modifier,true)].map(|(v,up)|INPUT{
            r#type:INPUT_KEYBOARD,
            Anonymous:INPUT_0{ki:KEYBDINPUT{wVk:v,dwFlags:if up{KEYEVENTF_KEYUP}else{KEYBD_EVENT_FLAGS(0)},..Default::default()}}
        });
        if SendInput(&input,std::mem::size_of::<INPUT>() as i32)!=4{return Err("Windows shortcut".into())}
    }
    Ok(())
}

#[tauri::command]
pub async fn pick_files(window:tauri::WebviewWindow)->Result<usize,String>{
    use windows::Win32::System::Com::{CoCreateInstance,CLSCTX_INPROC_SERVER,CoTaskMemFree};
    let owner=window.hwnd().map_err(|e|e.to_string())?.0 as usize;
    let (tx,rx)=std::sync::mpsc::channel();
    window.run_on_main_thread(move||unsafe{
        let pick=(||->windows::core::Result<Vec<PathBuf>>{
            let dialog:IFileOpenDialog=CoCreateInstance(&FileOpenDialog,None,CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()?|FOS_ALLOWMULTISELECT|FOS_FORCEFILESYSTEM|FOS_FILEMUSTEXIST)?;
            dialog.Show(Some(windows::Win32::Foundation::HWND(owner as *mut _)))?;
            let items=dialog.GetResults()?;
            let mut paths=Vec::new();
            for idx in 0..items.GetCount()?{
                let name=items.GetItemAt(idx)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path=name.to_string();
                CoTaskMemFree(Some(name.0.cast()));
                paths.push(PathBuf::from(path?));
            }
            Ok(paths)
        })();
        let result=match pick{
            Ok(paths)=>{let count=paths.len();remember(paths);Ok(count)}
            Err(e) if e.code().0 as u32==0x800704c7=>Ok(0),
            Err(e)=>Err(e.to_string())
        };
        let _=tx.send(result);
    }).map_err(|e|e.to_string())?;
    tauri::async_runtime::spawn_blocking(move||rx.recv().unwrap_or_else(|_|Err("Không mở được hộp chọn tệp".into()))).await.map_err(|e|e.to_string())?
}

unsafe fn drag_object(path:&Path)->windows::core::Result<IDataObject>{
    let item:IShellItem=SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()),None)?;
    item.BindToHandler(None,&BHID_DataObject)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn explorer_drop_formats(){
        use windows::Win32::System::Com::{FORMATETC,TYMED_HGLOBAL,DVASPECT_CONTENT};
        unsafe{
            OleInitialize(None).unwrap();
            let format=FORMATETC{cfFormat:CF_HDROP.0,dwAspect:DVASPECT_CONTENT.0,lindex:-1,tymed:TYMED_HGLOBAL.0 as u32,..Default::default()};
            for path in [std::env::current_exe().unwrap(),std::env::temp_dir()]{
                let obj=drag_object(&path).unwrap();
                obj.QueryGetData(&format).ok().unwrap();
                let mut medium=obj.GetData(&format).unwrap();
                assert_eq!(DragQueryFileW(HDROP(medium.u.hGlobal.0),u32::MAX,None),1);
                ReleaseStgMedium(&mut medium);
            }
            OleUninitialize();
        }
    }
}
