mod antigravity;
mod extra;
mod desktop;
mod clipboard;
static GEOMETRY:AtomicUsize=AtomicUsize::new(0);
use std::sync::atomic::AtomicU8;
static SIDE:AtomicU8=AtomicU8::new(0);
use std::{process::Command,os::windows::process::CommandExt,sync::Mutex};
use windows::{core::w,Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Sessions,GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status},Win32::{
    Foundation::FILETIME, Media::Audio::{*,Endpoints::IAudioEndpointVolume},
    System::{Com::*,Threading::GetSystemTimes,Power::*,SystemInformation::*},
    Storage::FileSystem::GetDiskFreeSpaceExW
}};
use windows::Win32::{Graphics::Gdi::*,UI::WindowsAndMessaging::*};
use windows::Networking::Connectivity::{NetworkInformation,NetworkConnectivityLevel};

#[tauri::command]
async fn wifi()->Result<(String,u8),String>{
    let list=NetworkInformation::GetConnectionProfiles().map_err(|e|e.to_string())?;
    for profile in list {
        if profile.IsWlanConnectionProfile().unwrap_or(false) &&
            profile.GetNetworkConnectivityLevel().is_ok_and(|s|s!=NetworkConnectivityLevel::None){
            return Ok((profile.ProfileName().unwrap_or_default().to_string(),
                profile.GetSignalBars().and_then(|n|n.Value()).unwrap_or(0)));
        }
    }
    Ok((String::new(),0))
}

#[tauri::command]
fn memory_target(window:tauri::WebviewWindow,low:bool){
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::Interface;
    let _=window.with_webview(move|view|unsafe{
        if let Ok(core)=view.controller().CoreWebView2().and_then(|v|v.cast::<ICoreWebView2_19>()){
            let _=core.SetMemoryUsageTargetLevel(if low{COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW}else{COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL});
        }
    });
}

fn foreground()->Option<(bool,usize,bool)>{
    unsafe{
        let f=GetForegroundWindow();
        if f.0.is_null(){return None}
        let mut pid=0;
        GetWindowThreadProcessId(f,Some(&mut pid));
        if pid==std::process::id(){return None}
        let mut class=[0u16;128];
        let len=GetClassNameW(f,&mut class);
        if matches!(String::from_utf16_lossy(&class[..len as usize]).as_str(),"Progman"|"WorkerW"|"Shell_TrayWnd"|"Shell_SecondaryTrayWnd"){return Some((false,0,false))}
        let mut r=RECT::default();
        GetWindowRect(f,&mut r).ok()?;
        let monitor=MonitorFromPoint(windows::Win32::Foundation::POINT::default(),MONITOR_DEFAULTTOPRIMARY);
        let mut info=MONITORINFO{cbSize:size_of::<MONITORINFO>() as u32,..Default::default()};
        if !GetMonitorInfoW(monitor,&mut info).as_bool(){return None}
        let screen=info.rcMonitor;
        let mid=(screen.left+screen.right)/2;
        let scale=DISPLAY_SCALE.load(Ordering::Relaxed) as i32;
        let y=info.rcWork.top;
        let hit=r.top<y+31*scale/100&&r.bottom>y&&r.left<mid+94*scale/100&&r.right>mid-94*scale/100;
        // Exclude maximised windows with resize borders.
        let full=r==screen && GetWindowLongW(f,GWL_STYLE) as u32 & WS_CAPTION.0==0;
        Some((hit,f.0 as usize,full))
    }
}
static DISPLAY_SCALE:AtomicUsize=AtomicUsize::new(100);
static OBSERVER:AtomicUsize=AtomicUsize::new(0);
#[tauri::command]
fn observe_desktop(window:tauri::WebviewWindow){
    use tauri::Manager;
    if window.label()!="main"{return}
    let Some(dock)=window.app_handle().get_webview_window("dock") else{return};
    let generation=OBSERVER.fetch_add(1,Ordering::Relaxed)+1;
    std::thread::spawn(move||{
        let mut previous=None;
        let mut full=false;
        let mut sequence=0;
        let mut saver=false;
        let mut count=0;
        while generation==OBSERVER.load(Ordering::Relaxed){
            if count%24==0{
                let mut power=SYSTEM_POWER_STATUS::default();
                if unsafe{GetSystemPowerStatus(&mut power)}.is_ok(){saver=power.SystemStatusFlag==1}
            }
            count+=1;
            let current=unsafe{windows::Win32::System::DataExchange::GetClipboardSequenceNumber()};
            if current!=sequence{
                sequence=current;
                let _=window.eval("window.dispatchEvent(new Event('clip-changed'))");
            }
            let state=foreground();
            let fullscreen=state.is_some_and(|v|v.2);
            if full!=fullscreen{
                full=fullscreen;
                for w in [&window,&dock]{
                    if let Ok(h)=w.hwnd(){unsafe{
                        let _=SetWindowPos(h,Some(if full{HWND_BOTTOM}else{HWND_TOPMOST}),0,0,0,0,SWP_NOSIZE|SWP_NOMOVE|SWP_NOACTIVATE|SWP_ASYNCWINDOWPOS);
                    }}
                }
            }
            if previous!=Some((state,saver)){
                previous=Some((state,saver));
                let (hit,id,_)=state.unwrap_or_default();
                let detail=format!("[{hit},{id},{full},{saver},{}]",state.is_some());
                for w in [&window,&dock]{
                    let _=w.eval(format!("window.dispatchEvent(new CustomEvent('desktop-change',{{detail:{detail}}}))"));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(if full||saver{650}else{360}));
        }
    });
}

#[tauri::command]
fn reveal(window:tauri::WebviewWindow,progress:f64,launcher:bool,hidden:bool)->Result<(),String>{
    let size=window.outer_size().map_err(|e|e.to_string())?;
    let (w,h)=(size.width as i32,size.height as i32);
    let t=progress.clamp(0.,1.);
    let dock=window.label()=="dock";
    let mut left=0;
    let mut right=w;
    let mut top=0;
    let mut bottom=h;
    let d;
    if dock {
        let side=SIDE.load(Ordering::SeqCst);
        let n=if side%2==0{w}else{h};
        let offset=((n-2) as f64*(1.-t)).round() as i32;
        match side{1=>bottom-=offset,2=>left+=offset,3=>top+=offset,_=>right-=offset}
        d=((n-offset) as f64*0.86) as i32;
    }else if launcher{
        top=h-(h as f64*t).round() as i32;
        d=(w as f64*0.084) as i32;
        bottom=h;
    }else{
        left=(w as f64*0.394*(1.-t)).round() as i32;
        right=w-left;
        let start=if hidden{2.}else{h as f64*31./450.};
        bottom=(start+(h as f64-start)*t).round() as i32;
        d=(w as f64*(0.038+0.025*t)).round() as i32;
        top=-d;
    }
    let hwnd=window.hwnd().map_err(|e|e.to_string())?;
    unsafe {
        let region=CreateRoundRectRgn(left,top,right+1,bottom+1,d,d);
        if SetWindowRgn(hwnd,Some(region),true)==0 {let _=DeleteObject(region.into());}
    }
    Ok(())
}

#[tauri::command]
fn layout(window:tauri::WebviewWindow,keep:bool,expanded:bool,launcher:bool,hidden:bool,animate:bool,side:u8)->Result<(),String>{
    let side=side.min(3);
    if window.label()=="dock"&&(SIDE.swap(side,Ordering::SeqCst)!=side||!keep){release_bar();}
    let m=window.primary_monitor().map_err(|e|e.to_string())?.ok_or("monitor")?;
    let a=m.work_area();
    let dock=window.label()=="dock";
    let scale=m.scale_factor().min(m.size().width as f64/950.).min(m.size().height as f64/610.);
    DISPLAY_SCALE.store((scale*100.) as usize,Ordering::Relaxed);
    let (w,h)=if dock {(56.,56.)}else if launcher{(730.,486.)}else if expanded {(886.,450.)}else{(188.,31.)};
    let width=(w*scale).round() as i32;
    let height=(h*scale).round() as i32;
    let work_right=a.position.x+a.size.width as i32;
    let work_bottom=a.position.y+a.size.height as i32;
    let inset=(64.*scale) as i32;
    let x=if launcher{match side{2=>work_right.min(m.position().x+m.size().width as i32-inset)-width-6,0=>a.position.x.max(m.position().x+inset)+6,_=>a.position.x+8}}else{m.position().x+(m.size().width as i32-width)/2};
    let y=if launcher{match side{3=>work_bottom-height-8,1=>a.position.y.max(m.position().y+inset)+6,_=>a.position.y+8}}else if side==1{a.position.y.max(m.position().y+(56.*scale) as i32)}else{a.position.y};
    let height=if !dock&&!expanded&&hidden{2}else{height};
    let hwnd=window.hwnd().map_err(|e|e.to_string())?;
    unsafe {
        let (x,y,width,height)=if dock{
            let p=m.position();
            let n=if expanded{width}else{2};
            let full=RECT{left:p.x,top:p.y,right:p.x+m.size().width as i32,bottom:p.y+m.size().height as i32};
            let mut rc=if keep{reserve_bar(hwnd,full,n,side)?}else{
                let mut free=RECT{left:a.position.x,top:a.position.y,right:work_right,bottom:work_bottom};
                edge_rect(&mut free,n,side);
                free
            };
            let gap=if expanded{(6.*scale) as i32}else{0};
            if side%2==0{rc.top+=gap;rc.bottom-=gap}else{rc.left+=gap;rc.right-=gap}
            (rc.left,rc.top,rc.right-rc.left,rc.bottom-rc.top)
        }else{(x,y,width,height)};
        SetWindowPos(hwnd,None,x,y,width,height,SWP_NOACTIVATE|SWP_NOZORDER).map_err(|e|e.to_string())?;
        if dock{
            let generation=GEOMETRY.fetch_add(1,Ordering::SeqCst)+1;
            let handle=hwnd.0 as usize;
            let dock_window=window.clone();
            // Explorer may shift a newly shown AppBar into its own reduced work area.
            std::thread::spawn(move||{
                for ms in [85,240,520]{
                    std::thread::sleep(std::time::Duration::from_millis(ms));
                    if GEOMETRY.load(Ordering::SeqCst)!=generation{return}
                    let Ok(h)=dock_window.hwnd() else{return};
                    if h.0 as usize!=handle{return}
                    let mut actual=RECT::default();
                    if GetWindowRect(h,&mut actual).is_ok()&&(actual.left,actual.top,actual.right-actual.left,actual.bottom-actual.top)!=(x,y,width,height){
                        let _=SetWindowPos(h,None,x,y,width,height,SWP_NOACTIVATE|SWP_NOZORDER|SWP_ASYNCWINDOWPOS);
                    }
                }
            });
        }
        if expanded {
            reveal(window.clone(),if animate{0.}else{1.},launcher,hidden)?;
        }else if dock {
            let _=SetWindowRgn(hwnd,None,true);
        }else if !dock {
            let d=((if expanded{56.}else{38.})*scale).round() as i32;
            let region=CreateRoundRectRgn(0,if launcher{0}else{-d},width+1,height+1+if launcher{d}else{0},d,d);
            if SetWindowRgn(hwnd,Some(region),true)==0 {let _=DeleteObject(region.into());}
        }
    }
    if !window.is_visible().unwrap_or(false){window.show().map_err(|e|e.to_string())?;}
    Ok(())
}

#[tauri::command]
fn profile()->String{std::env::var("USERNAME").unwrap_or_else(|_|"Windows".into())}

#[tauri::command]
fn navigate(app:tauri::AppHandle,page:&str)->Result<(),String>{
    use tauri::Manager;
    if !matches!(page,"closed"|"folders"|"home"|"apps"|"perf"|"theme"|"focus"){return Err("Unknown page".into())}
    let main=app.get_webview_window("main").ok_or("main")?;
    main.eval(format!("window.dispatchEvent(new CustomEvent('open-panel', {{detail:'{}'}}))",page)).map_err(|e|e.to_string())?;
    if page=="closed"{return Ok(())}
    main.set_focus().map_err(|e|e.to_string())
}

#[tauri::command]
fn launch(app:tauri::AppHandle,id:&str)->Result<(),String>{
    let mut cmd=Command::new("explorer.exe");
    match id {
        "exit"=>{release_bar();app.exit(0);return Ok(())},
        "start"|"view"|"notifications"|"desktop"|"quick"=>return extra::shortcut(id),
        "files"=>{},
        "web"=>{cmd.arg("https://www.google.com/");},
        "music"=>{cmd.arg("https://open.spotify.com/");},
        "mixer"|"clipboard"|"wallpaper"|"wifi"|"bluetooth"|"sound"|"display"|"settings"|"battery"=>{
            cmd.arg(match id{"mixer"=>"ms-settings:apps-volume","clipboard"=>"ms-settings:clipboard","wallpaper"=>"ms-settings:personalization-background","wifi"=>"ms-settings:network-wifi","bluetooth"=>"ms-settings:bluetooth","sound"=>"ms-settings:sound","display"=>"ms-settings:display","battery"=>"ms-settings:powersleep",_=>"ms-settings:"});
        },
        "calc"|"notes"|"paint"|"task"|"snip"|"terminal"=>{
            cmd=Command::new(match id{"calc"=>"calc.exe","notes"=>"notepad.exe","paint"=>"mspaint.exe","task"=>"Taskmgr.exe","snip"=>"SnippingTool.exe",_=>"wt.exe"});
        },
        _=>return Err("Unknown shortcut".into())
    }
    cmd.creation_flags(0x08000000).spawn().map(|_|()).map_err(|e|e.to_string())
}

fn ticks(t:FILETIME)->u64{(t.dwHighDateTime as u64)<<32|t.dwLowDateTime as u64}
static LAST:Mutex<Option<(u64,u64)>>=Mutex::new(None);
#[tauri::command]
fn stats(details:bool)->[f64;7]{
    let mut data=[-1.;7];
    unsafe {
        if details{
        let [mut i,mut k,mut u]=[FILETIME::default();3];
        if GetSystemTimes(Some(&mut i),Some(&mut k),Some(&mut u)).is_ok(){
            let (total,idle)=(ticks(k)+ticks(u),ticks(i));
            if let Some((t,p))=LAST.lock().unwrap().replace((total,idle)){
                if total>t {data[0]=(100.-100.*idle.saturating_sub(p) as f64/(total-t) as f64).clamp(0.,100.);}
            }
        }
        let mut mem=MEMORYSTATUSEX{dwLength:std::mem::size_of::<MEMORYSTATUSEX>() as u32,..Default::default()};
        if GlobalMemoryStatusEx(&mut mem).is_ok(){
            data[1]=(mem.ullTotalPhys-mem.ullAvailPhys) as f64/1073741824.;
            data[2]=mem.ullTotalPhys as f64/1073741824.;
        }
        let (mut free,mut size)=(0,0);
        if GetDiskFreeSpaceExW(w!("D:\\"),Some(&mut free),Some(&mut size),None).is_ok(){
            data[3]=free as f64/1073741824.;data[4]=size as f64/1073741824.;
        }
        }
        let mut battery=SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut battery).is_ok() && battery.BatteryLifePercent<=100 {data[5]=battery.BatteryLifePercent as f64;data[6]=match (battery.ACLineStatus,battery.BatteryFlag){(1,255)=>0.,(1,f) if f&8!=0=>1.,(1,_)=>2.,_=>0.};}
    }
    data
}

#[tauri::command]
fn volume(value:Option<u8>,toggle:bool)->Result<(u8,bool),String>{
    unsafe {
        let init=CoInitializeEx(None,COINIT_APARTMENTTHREADED).is_ok();
        let result=(||->windows::core::Result<_>{
            let devices:IMMDeviceEnumerator=CoCreateInstance(&MMDeviceEnumerator,None,CLSCTX_ALL)?;
            let device=devices.GetDefaultAudioEndpoint(eRender,eMultimedia)?;
            let endpoint:IAudioEndpointVolume=device.Activate(CLSCTX_ALL,None)?;
            if let Some(v)=value{endpoint.SetMasterVolumeLevelScalar(v.min(100) as f32/100.,std::ptr::null())?;}
            if toggle{endpoint.SetMute(!endpoint.GetMute()?.as_bool(),std::ptr::null())?;}
            Ok(((endpoint.GetMasterVolumeLevelScalar()?*100.).round() as u8,endpoint.GetMute()?.as_bool()))
        })();
        if init {CoUninitialize();}
        result.map_err(|e|e.to_string())
    }
}
#[tauri::command]
async fn media(action:String)->Result<(String,String,bool),String>{
    async fn query(action:&str)->windows::core::Result<(String,String,bool)>{
        let s=Sessions::RequestAsync()?.await?.GetCurrentSession()?;
        match action{
            "next"=>{s.TrySkipNextAsync()?.await?;},
            "prev"=>{s.TrySkipPreviousAsync()?.await?;},
            "play"=>{s.TryTogglePlayPauseAsync()?.await?;},
            _=>{}
        }
        let m=s.TryGetMediaPropertiesAsync()?.await?;
        Ok((m.Title()?.to_string(),m.Artist()?.to_string(),s.GetPlaybackInfo()?.PlaybackStatus()?==Status::Playing))
    }
    query(&action).await.map_err(|e|e.to_string())
}

use windows::Win32::{UI::Shell::{SHAppBarMessage,APPBARDATA,ABM_NEW,ABM_REMOVE,ABM_QUERYPOS,ABM_SETPOS,ABE_LEFT,ABE_TOP,ABE_RIGHT,ABE_BOTTOM},Foundation::{HWND,RECT},System::Shutdown::LockWorkStation};
use std::sync::atomic::{AtomicUsize,Ordering};
static RESERVED:AtomicUsize=AtomicUsize::new(0);
fn release_bar(){
    let old=RESERVED.swap(0,Ordering::SeqCst);
    if old!=0{
        let mut data=APPBARDATA{cbSize:std::mem::size_of::<APPBARDATA>() as u32,hWnd:HWND(old as *mut _),..Default::default()};
        unsafe{SHAppBarMessage(ABM_REMOVE,&mut data);}
    }
}
fn edge_rect(rc:&mut RECT,n:i32,side:u8){
    match side{1=>rc.bottom=rc.top+n,2=>rc.left=rc.right-n,3=>rc.top=rc.bottom-n,_=>rc.right=rc.left+n}
}
fn reserve_bar(hwnd:HWND,mut rc:RECT,width:i32,side:u8)->Result<RECT,String>{
    edge_rect(&mut rc,width,side);
    let mut data=APPBARDATA{cbSize:std::mem::size_of::<APPBARDATA>() as u32,hWnd:hwnd,uCallbackMessage:WM_APP+342,uEdge:[ABE_LEFT,ABE_TOP,ABE_RIGHT,ABE_BOTTOM][side as usize],rc,..Default::default()};
    unsafe{
        if RESERVED.load(Ordering::SeqCst)==0{
            if SHAppBarMessage(ABM_NEW,&mut data)==0{return Err("Không thể ghim thanh bên".into())}
            RESERVED.store(hwnd.0 as usize,Ordering::SeqCst);
        }
        if SHAppBarMessage(ABM_QUERYPOS,&mut data)==0{release_bar();return Err("Không thể xác định mép màn hình".into())}
        edge_rect(&mut data.rc,width,side);
        if SHAppBarMessage(ABM_SETPOS,&mut data)==0{release_bar();return Err("Không thể giữ vị trí Dock".into())}
    }
    Ok(data.rc)
}

#[tauri::command]
async fn artwork(title:String,artist:String)->Result<tauri::ipc::Response,String>{
    fn read(title:String,artist:String)->windows::core::Result<Vec<u8>>{
        let session=Sessions::RequestAsync()?.join()?.GetCurrentSession()?;
        let info=session.TryGetMediaPropertiesAsync()?.join()?;
        if info.Title()?.to_string()!=title || info.Artist()?.to_string()!=artist{return Ok(vec![])}
        let stream=info.Thumbnail()?.OpenReadAsync()?.join()?;
        let size=stream.Size()?;
        if size==0 || size>8*1024*1024{return Ok(vec![])}
        let reader=windows::Storage::Streams::DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let count=reader.LoadAsync(size as u32)?.join()?;
        let mut bytes=vec![0;count as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    }
    tauri::async_runtime::spawn_blocking(move||read(title,artist)).await.map_err(|e|e.to_string())?.map(tauri::ipc::Response::new).map_err(|e|e.to_string())
}

#[tauri::command]
async fn power_menu(window:tauri::WebviewWindow)->Result<(),String>{
    use tauri::Manager;
    if window.label()!="dock"{return Err("dock".into())}
    let app=window.app_handle();
    if let Some(existing)=app.get_webview_window("power"){
        return existing.close().map_err(|e|e.to_string())
    }
    let dock=window.outer_position().map_err(|e|e.to_string())?;
    let size=window.outer_size().map_err(|e|e.to_string())?;
    let scale=window.scale_factor().map_err(|e|e.to_string())?;
    let menu=tauri::WebviewWindowBuilder::new(app,"power",tauri::WebviewUrl::App("index.html?power".into()))
        .title("Nguồn").transparent(true).decorations(false).resizable(false).shadow(false)
        .visible(false).always_on_top(true).skip_taskbar(true).inner_size(288.,302.).build().map_err(|e|e.to_string())?;
    let pos=tauri::PhysicalPosition::new(match SIDE.load(Ordering::SeqCst){0=>dock.x+size.width as i32,2=>dock.x-(288.*scale) as i32,_=>dock.x+size.width as i32-(288.*scale) as i32},match SIDE.load(Ordering::SeqCst){1=>dock.y+size.height as i32,3=>dock.y-(302.*scale) as i32,_=>dock.y+size.height as i32-(302.*scale) as i32});
    menu.set_position(pos).map_err(|e|e.to_string())?;
    menu.show().map_err(|e|e.to_string())?;
    menu.set_focus().map_err(|e|e.to_string())
}
#[tauri::command]
fn power_action(window:tauri::WebviewWindow,id:i32)->Result<(),String>{
    if window.label()!="power"{return Err("power".into())}
    let hwnd=window.hwnd().map_err(|e|e.to_string())?;
    if id!=0{unsafe{show_power(hwnd,id)}.map_err(|e|e.to_string())?;}
    window.close().map_err(|e|e.to_string())
}
unsafe fn show_power(hwnd:HWND,id:i32)->windows::core::Result<()>{
    match id{
        1=>LockWorkStation()?,
        2=>{if !SetSuspendState(false,false,false){return Err(windows::core::Error::from_thread())}},
        id @ (3|4)=>{
            let prompt=if id==3{w!("Khởi động lại máy ngay? Hãy lưu công việc trước khi xác nhận.")}else{w!("Tắt máy ngay? Hãy lưu công việc trước khi xác nhận.")};
            if MessageBoxW(Some(hwnd),prompt,w!("Glass Shell"),MB_YESNO|MB_DEFBUTTON2|MB_ICONWARNING)==IDYES{
                let result=Command::new(r"C:\Windows\System32\shutdown.exe").args([if id==3{"/r"}else{"/s"},"/t","0"]).creation_flags(0x08000000).status();
                if !result.is_ok_and(|s|s.success()){return Err(windows::core::Error::from_thread())}
            }
        },
        _=>{}
    }
    Ok(())
}

use windows::Win32::Foundation::{LPARAM,WPARAM};
#[tauri::command]
async fn bluetooth()->Vec<String>{
    use windows::Devices::{Bluetooth::{BluetoothDevice,BluetoothLEDevice,BluetoothConnectionStatus},Enumeration::DeviceInformation};
    let connected=BluetoothConnectionStatus::Connected;
    let mut names=Vec::new();
    for selector in [BluetoothDevice::GetDeviceSelectorFromConnectionStatus(connected),BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(connected)].into_iter().flatten(){
        let Ok(request)=DeviceInformation::FindAllAsyncAqsFilter(&selector) else{continue};
        let Ok(list)=request.await else{continue};
        for idx in 0..list.Size().unwrap_or(0){
            if let Ok(name)=list.GetAt(idx).and_then(|d|d.Name()){
                let name=name.to_string();
                if !name.is_empty()&&!names.contains(&name){names.push(name)}
            }
        }
    }
    names
}

unsafe fn process_path(pid:u32)->String{
    use windows::Win32::System::Threading::{OpenProcess,PROCESS_QUERY_LIMITED_INFORMATION,QueryFullProcessImageNameW,PROCESS_NAME_FORMAT};
    let Ok(handle)=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,false,pid) else{return String::new()};
    let mut buf=[0u16;1024];
    let mut len=buf.len() as u32;
    let result=QueryFullProcessImageNameW(handle,PROCESS_NAME_FORMAT(0),windows::core::PWSTR(buf.as_mut_ptr()),&mut len);
    let _=windows::Win32::Foundation::CloseHandle(handle);
    if result.is_err(){return String::new()}
    String::from_utf16_lossy(&buf[..len as usize])
}
unsafe fn executable(pid:u32)->String{
    std::path::Path::new(&process_path(pid)).file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}
type Task = (usize,u32,String,bool,String);
unsafe fn task(hwnd:HWND)->Option<Task>{
    let mut pid=0;
    GetWindowThreadProcessId(hwnd,Some(&mut pid));
    if pid==0||pid==std::process::id()||!IsWindowVisible(hwnd).as_bool(){return None}
    let style=GetWindowLongW(hwnd,GWL_EXSTYLE) as u32;
    if style & WS_EX_TOOLWINDOW.0!=0 || (style & WS_EX_APPWINDOW.0==0 && GetWindow(hwnd,GW_OWNER).is_ok()){return None}
    let mut class=[0u16;128];
    let len=GetClassNameW(hwnd,&mut class) as usize;
    if matches!(String::from_utf16_lossy(&class[..len]).as_str(),"Progman"|"WorkerW"|"Shell_TrayWnd"|"Shell_SecondaryTrayWnd"|"Windows.UI.Core.CoreWindow"){return None}
    let mut label=[0u16;512];
    let n=GetWindowTextW(hwnd,&mut label) as usize;
    if n==0{return None}
    Some((hwnd.0 as usize,pid,String::from_utf16_lossy(&label[..n]),GetForegroundWindow()==hwnd,executable(pid)))
}
#[tauri::command]
fn tasks()->Vec<Task>{
    unsafe extern "system" fn collect(hwnd:HWND,p:LPARAM)->windows::core::BOOL{
        if let Some(t)=task(hwnd){(*(p.0 as *mut Vec<Task>)).push(t)}
        true.into()
    }
    let mut items=Vec::new();
    unsafe{let _=EnumWindows(Some(collect),LPARAM(&mut items as *mut Vec<Task> as isize));}
    items
}
#[tauri::command]
fn activate(id:usize,pid:u32)->Result<(),String>{
    unsafe{
        let h=HWND(id as *mut _);
        if task(h).map(|t|t.1)!=Some(pid){return Err("Window closed".into())}
        if IsIconic(h).as_bool(){let _=ShowWindowAsync(h,SW_RESTORE);}
        let _=SetForegroundWindow(h);
    }
    Ok(())
}
#[tauri::command]
async fn task_icon(id:usize,pid:u32)->Result<tauri::ipc::Response,String>{
    tauri::async_runtime::spawn_blocking(move||unsafe{
        let h=HWND(id as *mut _);
        if task(h).map(|t|t.1)!=Some(pid){return vec![]}
        let mut icon=0;
        for kind in [1,2,0]{
            let _=SendMessageTimeoutW(h,WM_GETICON,WPARAM(kind),LPARAM(0),SMTO_ABORTIFHUNG,70,Some(&mut icon));
            if icon!=0{break}
        }
        if icon==0{icon=GetClassLongPtrW(h,GCLP_HICON);}
        if icon==0{icon=GetClassLongPtrW(h,GCLP_HICONSM);}
        struct OwnedIcon(HICON);
        impl Drop for OwnedIcon{fn drop(&mut self){if !self.0.0.is_null(){unsafe{let _=DestroyIcon(self.0);}}}}
        let mut fallback=OwnedIcon(HICON::default());
        if icon==0{
            let path=process_path(pid);
            if path.is_empty(){return vec![]}
            windows::Win32::UI::Shell::ExtractIconExW(&windows::core::HSTRING::from(path),0,Some(&mut fallback.0),None,1);
            icon=fallback.0.0 as usize;
            if icon==0{return vec![]}
        }
        let mut info=BITMAPINFO::default();
        info.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:48,biHeight:-48,biPlanes:1,biBitCount:32,..Default::default()};
        let mut ptr=std::ptr::null_mut();
        let Ok(bmp)=CreateDIBSection(None,&info,DIB_RGB_COLORS,&mut ptr,None,0) else{return vec![]};
        let dc=CreateCompatibleDC(None);
        let old=SelectObject(dc,bmp.into());
        let mut bytes=vec![];
        if !ptr.is_null()&&DrawIconEx(dc,0,0,HICON(icon as *mut _),48,48,0,None,DI_NORMAL).is_ok(){
            let _=GdiFlush();
            bytes=std::slice::from_raw_parts(ptr as *const u8,48*48*4).to_vec();
            for px in bytes.chunks_exact_mut(4){px.swap(0,2)}
            if bytes.chunks_exact(4).all(|p|p[3]==0){bytes.clear()}
        }
        let _=SelectObject(dc,old);
        let _=DeleteDC(dc);
        let _=DeleteObject(bmp.into());
        bytes
    }).await.map(tauri::ipc::Response::new).map_err(|e|e.to_string())
}


type Entry=(String,String);
static CATALOG:Mutex<Vec<Entry>>=Mutex::new(Vec::new());
#[tauri::command]
async fn installed()->Result<Vec<Entry>,String>{
    tauri::async_runtime::spawn_blocking(||{
        let output=Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
            .args(["-NoProfile","-NonInteractive","-Command",r#"$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); Get-StartApps | ForEach-Object { $_.AppID + [char]9 + $_.Name }"#])
            .creation_flags(0x08000000).output().map_err(|e|e.to_string())?;
        if !output.status.success(){return Err("Không đọc được Start Menu".to_string())}
        let mut apps=Vec::new();
        for line in String::from_utf8_lossy(&output.stdout).lines(){
            if let Some((key,label))=line.trim_start_matches('\u{feff}').split_once('\t'){
                if !key.is_empty()&&!label.is_empty()&&!apps.iter().any(|(id,_):&Entry|id==key){
                    apps.push((key.to_owned(),label.to_owned()));
                }
            }
        }
        if apps.is_empty(){return Err("Start Menu trống".to_string())}
        *CATALOG.lock().unwrap()=apps.clone();
        Ok(apps)
    }).await.map_err(|e|e.to_string())?
}
fn app_path(key:&str)->Result<String,String>{
    if !CATALOG.lock().unwrap().iter().any(|(id,_)|id==key){return Err("Ứng dụng không còn trong Start Menu".into())}
    Ok(format!(r"shell:AppsFolder\{}",key))
}
#[tauri::command]
fn start_app(key:String)->Result<(),String>{
    Command::new(r"C:\Windows\explorer.exe").arg(app_path(&key)?).spawn().map(|_|()).map_err(|e|e.to_string())
}
#[tauri::command]
async fn start_icon(key:String)->Result<tauri::ipc::Response,String>{
    use windows::{core::HSTRING,Win32::{Foundation::SIZE,UI::Shell::{SHCreateItemFromParsingName,IShellItemImageFactory,SIIGBF_ICONONLY}}};
    let path=app_path(&key)?;
    tauri::async_runtime::spawn_blocking(move||unsafe{
        let init=CoInitializeEx(None,COINIT_MULTITHREADED).is_ok();
        let data=(||->windows::core::Result<Vec<u8>>{
            let factory:IShellItemImageFactory=SHCreateItemFromParsingName(&HSTRING::from(path),None)?;
            let bitmap=factory.GetImage(SIZE{cx:48,cy:48},SIIGBF_ICONONLY)?;
            let mut desc=BITMAP::default();
            GetObjectW(bitmap.into(),std::mem::size_of::<BITMAP>() as i32,Some((&mut desc as *mut BITMAP).cast()));
            let n=desc.bmWidth;
            let mut data=Vec::new();
            if n==desc.bmHeight && (1..=256).contains(&n){
                let mut info=BITMAPINFO::default();
                info.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:n,biHeight:-n,biPlanes:1,biBitCount:32,..Default::default()};
                let dc=CreateCompatibleDC(None);
                data.resize((n*n*4) as usize,0u8);
                if GetDIBits(dc,bitmap,0,n as u32,Some(data.as_mut_ptr().cast()),&mut info,DIB_RGB_COLORS)!=n{data.clear()}
                let _=DeleteDC(dc);
                for px in data.chunks_exact_mut(4){px.swap(0,2)}
                if data.chunks_exact(4).all(|px|px[3]==0){data.clear()}
            }
            let _=DeleteObject(bitmap.into());
            Ok(data)
        })();
        if init{CoUninitialize()}
        data.map(tauri::ipc::Response::new).map_err(|e|e.to_string())
    }).await.map_err(|e|e.to_string())?
}

use windows::Devices::Radios::{Radio,RadioAccessStatus,RadioKind,RadioState};

fn find_radio(kind:RadioKind)->Result<Radio,String>{
    let radios=Radio::GetRadiosAsync().and_then(|op|op.join()).map_err(|e|e.to_string())?;
    let mut off=None;
    for radio in radios {
        if radio.Kind().ok()!=Some(kind){continue}
        match radio.State(){
            Ok(RadioState::On)=>return Ok(radio),
            Ok(RadioState::Off)=>off=Some(radio),
            _=>{}
        }
    }
    off.ok_or_else(||"Windows không tìm thấy bộ điều hợp khả dụng".into())
}

#[tauri::command]
async fn radio_states()->[Option<bool>;2]{
    let mut states=[None,None];
    let Ok(request)=Radio::GetRadiosAsync() else{return states};
    let Ok(radios)=request.await else{return states};
    for radio in radios{
        let index=match radio.Kind(){
            Ok(RadioKind::WiFi)=>0,
            Ok(RadioKind::Bluetooth)=>1,
            _=>continue,
        };
        match radio.State(){
            Ok(RadioState::On)=>states[index]=Some(true),
            Ok(RadioState::Off|RadioState::Disabled) if states[index].is_none()=>states[index]=Some(false),
            _=>{}
        }
    }
    states
}

#[tauri::command]
async fn toggle_radio(window:tauri::WebviewWindow,id:String)->Result<bool,String>{
    let kind=match id.as_str(){
        "wifi"=>RadioKind::WiFi,
        "bluetooth"=>RadioKind::Bluetooth,
        _=>return Err("Thiết bị không hỗ trợ".into())
    };
    // Windows may show its consent prompt, so start the request on the UI thread.
    let (send,receive)=std::sync::mpsc::channel();
    window.run_on_main_thread(move||{let _=send.send(Radio::RequestAccessAsync());}).map_err(|e|e.to_string())?;
    tauri::async_runtime::spawn_blocking(move||{
        let denied="Windows chưa cho phép bật/tắt thiết bị";
        let access=receive.recv().map_err(|_|denied)?.and_then(|op|op.join()).map_err(|_|denied)?;
        if access!=RadioAccessStatus::Allowed{return Err(denied.to_string())}
        let radio=find_radio(kind)?;
        let target=match radio.State().map_err(|e|e.to_string())?{
            RadioState::On=>RadioState::Off,
            RadioState::Off=>RadioState::On,
            _=>return Err("Thiết bị bị khóa".to_string())
        };
        let result=radio.SetStateAsync(target).and_then(|op|op.join()).map_err(|e|e.to_string())?;
        if result!=RadioAccessStatus::Allowed{return Err(denied.to_string())}
        for _ in 0..25{
            if radio.State().ok()==Some(target){return Ok(target==RadioState::On)}
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err("Windows chưa xác nhận thay đổi".to_string())
    }).await.map_err(|e|e.to_string())?
}

// The internal display exposes its brightness through root\WMI.
unsafe fn panel_level(value:Option<u8>)->windows::core::Result<u32>{
    use windows::{core::{BSTR,Error},Win32::System::{Wmi::*,Rpc::{RPC_C_AUTHN_WINNT,RPC_C_AUTHZ_NONE},Variant::VARIANT}};
    let locator:IWbemLocator=CoCreateInstance(&WbemLocator,None,CLSCTX_INPROC_SERVER)?;
    let empty=BSTR::new();
    let svc=locator.ConnectServer(&BSTR::from(r"ROOT\WMI"),&empty,&empty,&empty,0,&empty,None)?;
    CoSetProxyBlanket(&svc,RPC_C_AUTHN_WINNT,RPC_C_AUTHZ_NONE,None,RPC_C_AUTHN_LEVEL_CALL,RPC_C_IMP_LEVEL_IMPERSONATE,None,EOAC_NONE)?;
    let query=if value.is_some(){"SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE"}else{"SELECT * FROM WmiMonitorBrightness WHERE Active=TRUE"};
    let results=svc.ExecQuery(&BSTR::from("WQL"),&BSTR::from(query),WBEM_FLAG_FORWARD_ONLY,None)?;
    let mut row=[None];
    let mut count=0;
    results.Next(1500,&mut row,&mut count).ok()?;
    let panel=row[0].take().ok_or_else(Error::empty)?;
    let mut data=VARIANT::default();
    if let Some(level)=value{
        panel.Get(w!("__PATH"),0,&mut data,None,None)?;
        let path=BSTR::try_from(&data)?;
        let mut class=None;
        svc.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"),WBEM_GENERIC_FLAG_TYPE(0),None,Some(&mut class),None)?;
        let mut input=None;
        class.ok_or_else(Error::empty)?.GetMethod(w!("WmiSetBrightness"),0,&mut input,std::ptr::null_mut())?;
        let args=input.ok_or_else(Error::empty)?.SpawnInstance(0)?;
        args.Put(w!("Timeout"),0,&VARIANT::from(0i32),0)?;
        args.Put(w!("Brightness"),0,&VARIANT::from(level),0)?;
        // The monitor provider can succeed without a numeric ReturnValue.
        svc.ExecMethod(&path,&BSTR::from("WmiSetBrightness"),WBEM_GENERIC_FLAG_TYPE(0),None,&args,None,None)?;
        return Ok(level as u32)
    }
    panel.Get(w!("CurrentBrightness"),0,&mut data,None,None)?;
    u32::try_from(&data)
}
#[tauri::command]
async fn brightness(value:Option<u8>)->Result<u32,String>{
    tauri::async_runtime::spawn_blocking(move||unsafe{
        let init=CoInitializeEx(None,COINIT_MULTITHREADED).is_ok();
        let result=panel_level(value.map(|v|v.clamp(1,100)));
        if init{CoUninitialize()}
        result.map_err(|e|e.to_string())
    }).await.map_err(|e|e.to_string())?
}

pub fn run(){
    if desktop::dispatch(){return}
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![desktop::desktop_pulse,clipboard::paste_files,clipboard::clip_list,clipboard::clip_tick,clipboard::clip_image,clipboard::clip_pick,extra::pick_files,extra::switcher,extra::clips,extra::plans,extra::shelf,extra::file_action,brightness,radio_states,toggle_radio,bluetooth,installed,start_app,start_icon,tasks,task_icon,activate,artwork,power_action,power_menu,memory_target,observe_desktop,reveal,profile,navigate,wifi,layout,launch,stats,volume,media])
        .build(tauri::generate_context!()).expect("Glass Shell")
        .run(|app,event|match event{
            tauri::RunEvent::WindowEvent{label,event:tauri::WindowEvent::DragDrop(drop),..} | tauri::RunEvent::WebviewEvent{label,event:tauri::WebviewEvent::DragDrop(drop),..} if label=="main"||label=="dock"=>{
                use tauri::Manager;
                let stage=match drop{
                    tauri::DragDropEvent::Enter{..}=>"enter",
                    tauri::DragDropEvent::Drop{paths,..}=>{extra::remember(paths);"drop"},
                    tauri::DragDropEvent::Leave=>"leave",
                    _=>return,
                };
                if let Some(main)=app.get_webview_window("main"){let _=main.eval(format!("window.dispatchEvent(new CustomEvent('shelf-drop',{{detail:'{stage}'}}))"));}
            },
            tauri::RunEvent::WindowEvent{label,event:tauri::WindowEvent::Destroyed,..} if label=="power"=>{
                use tauri::Manager;
                if let Some(dock)=app.get_webview_window("dock"){let _=dock.eval("window.dispatchEvent(new Event('power-closed'))");}
            },
            tauri::RunEvent::ExitRequested{..}|tauri::RunEvent::Exit=>release_bar(),
            tauri::RunEvent::WindowEvent{label,event:tauri::WindowEvent::CloseRequested{..},..} if label=="dock"=>release_bar(),
            _=>{}
        });
}
#[cfg(test)]
mod bar_tests {
    use super::*;
    #[test]
    fn dock_edges(){
        let expected=[(-1920,30,-1850,1020),(-1920,30,0,100),(-70,30,0,1020),(-1920,950,0,1020)];
        for side in [0,1,2,3,0]{
            let mut r=RECT{left:-1920,top:30,right:0,bottom:1020};
            for _ in 0..3{edge_rect(&mut r,70,side);}
            assert_eq!((r.left,r.top,r.right,r.bottom),expected[side as usize]);
        }
    }

    #[test]
    #[ignore="temporarily reserves an AppBar on the interactive desktop"]
    fn windows_appbar_cycle(){
        unsafe{
            #[link(name="user32")]
            extern "system"{fn SetThreadDpiAwarenessContext(ctx:isize)->isize;}
            let old=SetThreadDpiAwarenessContext(-4);
            assert_ne!(old,0);
            let hwnd=CreateWindowExW(WS_EX_TOOLWINDOW,w!("STATIC"),w!("Glass Shell layout check"),WS_POPUP,0,0,1,1,None,None,None,None).unwrap();
            struct Cleanup(HWND);
            impl Drop for Cleanup{fn drop(&mut self){release_bar();unsafe{let _=DestroyWindow(self.0);}}}
            let _guard=Cleanup(hwnd);
            let monitor=MonitorFromPoint(windows::Win32::Foundation::POINT::default(),MONITOR_DEFAULTTOPRIMARY);
            let bounds=||{
                let mut m=MONITORINFO{cbSize:std::mem::size_of::<MONITORINFO>() as u32,..Default::default()};
                assert!(GetMonitorInfoW(monitor,&mut m).as_bool());
                (m.rcMonitor,m.rcWork)
            };
            let (full,initial)=bounds();println!("monitor={full:?} before={initial:?}");
            let pause=||std::thread::sleep(std::time::Duration::from_millis(180));
            for side in [0,1,2,3]{
                let a=reserve_bar(hwnd,full,70,side).unwrap();
                pause();
                let b=reserve_bar(hwnd,full,70,side).unwrap();
                pause();
                let (_,work)=bounds();
                println!("side={side} bar={b:?} work={work:?}");
                assert_eq!(a,b);
                assert_eq!(match side{0=>work.left-initial.left,1=>work.top-initial.top,2=>initial.right-work.right,_=>initial.bottom-work.bottom},70);
                release_bar();
                pause();
                assert_eq!(bounds().1,initial);
            }
        }
    }
}
