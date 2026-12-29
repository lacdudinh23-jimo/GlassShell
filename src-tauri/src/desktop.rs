use std::{fs,path::PathBuf,process::{self,Command},thread,time::Duration,sync::OnceLock};
use windows::{core::{w,HSTRING},Win32::{Foundation::*,System::Threading::*,UI::{Shell::*,WindowsAndMessaging::*}}};

static PARENT:OnceLock<u32>=OnceLock::new();
pub fn managed()->bool{PARENT.get().is_some()}
fn dir()->PathBuf{PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("GlassShell")}
fn state()->PathBuf{dir().join("taskbar.state")}
fn log(msg:&str){
    let _=fs::write(dir().join("desktop-status.txt"),msg);
}
unsafe fn event(pid:u32,name:&str)->windows::core::Result<HANDLE>{
    CreateEventW(None,false,false,&HSTRING::from(format!(r"Local\GlassShell-{pid}-{name}")))
}
unsafe fn flags()->u32{
    let mut d=APPBARDATA{cbSize:size_of::<APPBARDATA>() as u32,..Default::default()};
    SHAppBarMessage(ABM_GETSTATE,&mut d) as u32
}
unsafe fn set_flags(value:u32){
    if flags()==value{return}
    let mut d=APPBARDATA{cbSize:size_of::<APPBARDATA>() as u32,lParam:LPARAM(value as isize),..Default::default()};
    SHAppBarMessage(ABM_SETSTATE,&mut d);
}
unsafe fn bar()->Option<HWND>{FindWindowW(w!("Shell_TrayWnd"),None).ok()}
unsafe fn restore(){
    let Some(original)=fs::read_to_string(state()).ok().and_then(|s|s.parse::<u32>().ok()) else{return};
    for _ in 0..12{
        if let Some(h)=bar(){
            set_flags(original);
            let _=ShowWindowAsync(h,SW_SHOWNA);
            thread::sleep(Duration::from_millis(150));
            if flags()==original && IsWindowVisible(h).as_bool(){
                let _=fs::remove_file(state());
                log("Windows taskbar restored");
                return
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
    log("Restore pending: run Glass Shell Restore again");
}

#[tauri::command]
pub fn desktop_pulse(window:tauri::WebviewWindow)->bool{
    let Some(&pid)=PARENT.get() else{return false};
    if !matches!(window.label(),"main"|"dock"){return false}
    if !window.is_visible().unwrap_or(false){return true}
    unsafe{
        if let Ok(h)=event(pid,window.label()){
            let _=SetEvent(h);
            let _=CloseHandle(h);
        }
    }
    true
}

unsafe fn supervise()->Result<(),Box<dyn std::error::Error>>{
    fs::create_dir_all(dir())?;
    let _single=CreateMutexW(None,false,w!(r"Local\GlassShellDesktop"))?;
    let exists=GetLastError()==ERROR_ALREADY_EXISTS;
    let pid=process::id();
    let stop=CreateEventW(None,false,false,w!(r"Local\GlassShellRestore"))?;
    if std::env::args().any(|v|v=="--restore"){
        if exists{SetEvent(stop)?}else{restore()}
        return Ok(())
    }
    if exists{return Ok(())}
    restore();
    if state().exists(){return Ok(())}
    let pulses=[event(pid,"main")?,event(pid,"dock")?];
    let mut child=Command::new(std::env::current_exe()?).arg("--managed").arg(pid.to_string()).spawn()?;
    let mut missed=[0u32;2];
    let mut ready=[false;2];
    let mut saved=None;
    let mut logged=false;
    let mut last_bar=0;
    log("Waiting for both Glass Shell windows");
    loop{
        if child.try_wait()?.is_some(){break}
        if WaitForSingleObject(stop,1000)==WAIT_OBJECT_0{break}
        for i in 0..2{
            if WaitForSingleObject(pulses[i],0)==WAIT_OBJECT_0{
                missed[i]=0;ready[i]=true;
            }else{missed[i]+=1;}
        }
        if missed.iter().any(|&v|v>if saved.is_some(){35}else{65}){break}
        if !ready.iter().all(|&v|v){continue}
        let Some(h)=bar() else{continue};
        if saved.is_none(){
            let original=flags();
            fs::write(state(),original.to_string())?;
            saved=Some(original);
        }
        if h.0 as usize!=last_bar{
            set_flags(saved.unwrap()|ABS_AUTOHIDE);
            last_bar=h.0 as usize;
        }
        if IsWindowVisible(h).as_bool(){let _=ShowWindowAsync(h,SW_HIDE);}
        if !logged&&!IsWindowVisible(h).as_bool(){
            logged=true;
            log(&format!("Active: guard {pid}, shell {}",child.id()));
        }
    }
    restore();
    Ok(())
}

// Installed copies start a supervisor. From the source tree the normal preview remains available.
pub fn dispatch()->bool{
    let args:Vec<_>=std::env::args().collect();
    unsafe{
        if args.get(1).is_some_and(|a|a=="--managed"){
            let Some(pid)=args.get(2).and_then(|v|v.parse::<u32>().ok()) else{return true};
            let Ok(parent)=OpenProcess(PROCESS_SYNCHRONIZE,false,pid) else{return true};
            let _=PARENT.set(pid);
            let handle=parent.0 as usize;
            thread::spawn(move||{
                WaitForSingleObject(HANDLE(handle as *mut _),INFINITE);
                restore();
                super::release_bar();
                process::exit(0);
            });
            return false
        }
        if args.iter().any(|v|v=="--desktop"||v=="--restore")||
           std::env::current_exe().is_ok_and(|p|p.with_file_name("desktop.mode").exists()){
            if let Err(e)=supervise(){restore();log(&e.to_string());}
            return true
        }
    }
    false
}
