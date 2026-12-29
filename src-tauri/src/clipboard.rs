use std::sync::Mutex;
use windows::{core::{w,Result},Win32::{Foundation::{GlobalFree,HANDLE,HGLOBAL,HWND},System::{DataExchange::*,Memory::*,Ole::{CF_UNICODETEXT,CF_DIB,CF_HDROP}}}};

const MAX:usize=32*1024*1024;
#[derive(Default)]
struct Store{last:u32,items:Vec<Entry>}
struct Entry{id:u32,format:u32,data:Vec<u8>,label:String,image:bool}
static CLIPS:Mutex<Store>=Mutex::new(Store{last:0,items:Vec::new()});
struct Open;
impl Drop for Open{fn drop(&mut self){unsafe{let _=CloseClipboard();}}}
unsafe fn open(owner:Option<HWND>)->Result<Open>{
    for _ in 0..6{
        if OpenClipboard(owner).is_ok(){return Ok(Open)}
        std::thread::sleep(std::time::Duration::from_millis(8))
    }
    OpenClipboard(owner)?;
    Ok(Open)
}
unsafe fn bytes(format:u32)->Option<Vec<u8>>{
    let h=HGLOBAL(GetClipboardData(format).ok()?.0);
    let len=GlobalSize(h);
    if len==0||len>MAX{return None}
    let p=GlobalLock(h);
    if p.is_null(){return None}
    let data=std::slice::from_raw_parts(p.cast::<u8>(),len).to_vec();
    let _=GlobalUnlock(h);
    Some(data)
}
fn unicode(data:&[u8])->String{
    let chars=data.chunks_exact(2).map(|c|u16::from_le_bytes([c[0],c[1]])).take_while(|v|*v!=0);
    String::from_utf16_lossy(&chars.collect::<Vec<_>>())
}
unsafe fn capture(id:u32)->Option<Entry>{
    let has=|name|IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok();
    if has(w!("ExcludeClipboardContentFromMonitorProcessing"))||has(w!("Clipboard Viewer Ignore"))
        ||bytes(RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"))).is_some_and(|v|v.first()==Some(&0))
        ||bytes(RegisterClipboardFormatW(w!("Chromium internal source URL"))).is_some_and(|v|v.starts_with(b"https://passwords.google.com/")){return None}
    let png=RegisterClipboardFormatW(w!("PNG"));
    for format in [CF_HDROP.0 as u32,CF_UNICODETEXT.0 as u32,CF_DIB.0 as u32,png]{
        if IsClipboardFormatAvailable(format).is_err(){continue}
        let Some(data)=bytes(format) else{continue};
        let image=format==CF_DIB.0 as u32||format==png;
        let label=if image{"Ảnh đã sao chép".to_string()}else if format==CF_HDROP.0 as u32{
            if data.len()<20{continue}
            let offset=u32::from_le_bytes(data[..4].try_into().ok()?) as usize;
            let path=unicode(data.get(offset..)?);
            format!("Tệp · {}",path.rsplit('\\').next().unwrap_or(""))
        }else{
            if data.len()>500_000{continue}
            unicode(&data).chars().take(180).collect()
        };
        if !label.is_empty(){return Some(Entry{id,format,data,label,image})}
    }
    None
}
fn update(store:&mut Store)->Result<()>{
    unsafe{
        if store.last==GetClipboardSequenceNumber(){return Ok(())}
        let _guard=open(None)?;
        let id=GetClipboardSequenceNumber();
        if let Some(item)=capture(id){
            store.items.retain(|e|e.format!=item.format||e.data!=item.data);
            store.items.insert(0,item);
            store.items.truncate(24);
            while store.items.iter().map(|e|e.data.len()).sum::<usize>()>MAX{store.items.pop();}
        }
        store.last=GetClipboardSequenceNumber();
    }
    Ok(())
}
fn bitmap(dib:&[u8])->Option<Vec<u8>>{
    let field=|i:usize|u32::from_le_bytes(dib[i..i+4].try_into().unwrap());
    if dib.len()<40{return None}
    let header=field(0);
    if !(40..=124).contains(&header){return None}
    let bits=u16::from_le_bytes([dib[14],dib[15]]);
    let palette=match field(32){0 if bits<=8=>1u32<<bits,v=>v};
    let masks=if header==40&&field(16)==3{12}else{0};
    let offset=header.checked_add(palette.checked_mul(4)?)?.checked_add(masks)?;
    if offset as usize>=dib.len(){return None}
    let mut bmp=b"BM".to_vec();
    bmp.extend_from_slice(&(14+dib.len() as u32).to_le_bytes());
    bmp.extend_from_slice(&[0;4]);
    bmp.extend_from_slice(&(14+offset).to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}
#[tauri::command]
pub async fn clip_list(clear:bool)->std::result::Result<Vec<(String,String,bool)>,String>{
    tauri::async_runtime::spawn_blocking(move||{
        let mut store=CLIPS.lock().unwrap();
        if clear{store.items.clear();store.last=unsafe{GetClipboardSequenceNumber()};}
        else{update(&mut store).map_err(|e|e.to_string())?;}
        Ok(store.items.iter().map(|e|(e.id.to_string(),e.label.clone(),e.image)).collect())
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub fn clip_image(key:String)->std::result::Result<tauri::ipc::Response,String>{
    let store=CLIPS.lock().unwrap();
    let e=store.items.iter().find(|e|e.id.to_string()==key&&e.image).ok_or("Ảnh đã hết hạn")?;
    let data=if e.format==CF_DIB.0 as u32{bitmap(&e.data).ok_or("Định dạng ảnh không hỗ trợ")?}else{e.data.clone()};
    Ok(tauri::ipc::Response::new(data))
}
#[tauri::command]
pub fn clip_pick(window:tauri::WebviewWindow,key:String)->std::result::Result<(),String>{
    let hwnd=window.hwnd().map_err(|e|e.to_string())?;
    let mut store=CLIPS.lock().unwrap();
    let entry=store.items.iter().find(|e|e.id.to_string()==key).ok_or("Mục đã hết hạn")?;
    unsafe{
        let _guard=open(Some(hwnd)).map_err(|e|e.to_string())?;
        let mem=GlobalAlloc(GMEM_MOVEABLE,entry.data.len()).map_err(|e|e.to_string())?;
        let ptr=GlobalLock(mem);
        if ptr.is_null(){let _=GlobalFree(Some(mem));return Err("Không đủ bộ nhớ".into())}
        std::ptr::copy_nonoverlapping(entry.data.as_ptr(),ptr.cast(),entry.data.len());
        let _=GlobalUnlock(mem);
        if let Err(e)=EmptyClipboard().and_then(|_|SetClipboardData(entry.format,Some(HANDLE(mem.0)))){
            let _=GlobalFree(Some(mem));return Err(e.to_string())
        }
        drop(_guard);
        store.last=GetClipboardSequenceNumber();
    }
    Ok(())
}
#[tauri::command]
pub async fn clip_tick(enabled:bool)->(u32,bool){
    tauri::async_runtime::spawn_blocking(move||{
    let mut store=CLIPS.lock().unwrap();
    if enabled{let _=update(&mut store);}else{store.items.clear();store.last=unsafe{GetClipboardSequenceNumber()};}
    (store.last,store.items.first().is_some_and(|e|e.id==store.last&&e.image))
    }).await.unwrap_or_default()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn clipboard_formats(){
        let text:Vec<_>="Tiếng Việt 🪟\0x".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(unicode(&text),"Tiếng Việt 🪟");
        let mut dib=vec![0u8;44];dib[0]=40;dib[14]=32;dib[4]=1;dib[8]=1;dib[12]=1;
        let bmp=bitmap(&dib).unwrap();
        assert_eq!(&bmp[..2],b"BM");assert_eq!(bmp[10],54);assert_eq!(bmp.len(),58);
        assert!(bitmap(&dib[..10]).is_none());
    }
}
#[tauri::command]
pub fn paste_files()->std::result::Result<usize,String>{
    use windows::Win32::UI::Shell::{HDROP,DragQueryFileW};
    unsafe{
        let _guard=open(None).map_err(|_|"Bảng tạm đang bận")?;
        let handle=GetClipboardData(CF_HDROP.0 as u32).map_err(|_|"Hãy sao chép tệp từ Explorer trước")?;
        let data=HDROP(handle.0);
        let mut paths=vec![];
        for i in 0..DragQueryFileW(data,u32::MAX,None).min(100){
            let n=DragQueryFileW(data,i,None);
            if n==0||n>32767{continue}
            let mut buf=vec![0;n as usize+1];
            if DragQueryFileW(data,i,Some(&mut buf))==n{
                paths.push(std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])));
            }
        }
        let count=paths.len();
        if count==0{return Err("Không có tệp trong bảng tạm".into())}
        super::extra::remember(paths);
        Ok(count)
    }
}

