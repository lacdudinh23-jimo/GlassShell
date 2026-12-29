use std::{ffi::{c_char,c_void,CString},path::Path,ptr::null_mut};
use base64::{Engine,engine::general_purpose::STANDARD};
use serde_json::{json,Value};

#[link(name="winsqlite3")]
extern "C"{
    fn sqlite3_open_v2(path:*const c_char,db:*mut *mut c_void,flags:i32,vfs:*const c_char)->i32;
    fn sqlite3_close(db:*mut c_void)->i32;
    fn sqlite3_prepare_v2(db:*mut c_void,sql:*const c_char,len:i32,stmt:*mut *mut c_void,tail:*mut *const c_char)->i32;
    fn sqlite3_step(stmt:*mut c_void)->i32;
    fn sqlite3_column_blob(stmt:*mut c_void,col:i32)->*const u8;
    fn sqlite3_column_bytes(stmt:*mut c_void,col:i32)->i32;
    fn sqlite3_finalize(stmt:*mut c_void)->i32;
}

fn snapshot(path:&Path)->Option<Vec<u8>>{
    if !path.is_file(){return None}
    let name=CString::new(path.to_str()?).ok()?;
    let sql=c"SELECT value FROM ItemTable WHERE key='antigravityUnifiedStateSync.userStatus'";
    let (mut db,mut stmt)=(null_mut(),null_mut());
    let mut out=None;
    unsafe{
        // SQLITE_OPEN_READONLY. Only copy the status row while the statement is alive.
        if sqlite3_open_v2(name.as_ptr(),&mut db,1,std::ptr::null())==0 &&
           sqlite3_prepare_v2(db,sql.as_ptr(),-1,&mut stmt,null_mut())==0 && sqlite3_step(stmt)==100{
            let p=sqlite3_column_blob(stmt,0);
            let n=sqlite3_column_bytes(stmt,0);
            if !p.is_null()&&(1..=1048576).contains(&n){out=Some(std::slice::from_raw_parts(p,n as usize).to_vec())}
        }
        if !stmt.is_null(){sqlite3_finalize(stmt);}
        if !db.is_null(){sqlite3_close(db);}
    }
    out
}
fn number(buf:&mut &[u8])->Option<u64>{
    let mut v=0;
    for i in 0..10{
        let (&b,rest)=buf.split_first()?;
        *buf=rest;
        v|=((b&127) as u64)<<(7*i);
        if b<128{return Some(v)}
    }
    None
}
// Walk just the requested protobuf field, ignoring unrelated account fields.
fn field<'a>(buf:&mut &'a [u8],tag:u64)->Option<&'a [u8]>{
    while !buf.is_empty(){
        let key=number(buf)?;
        let n=match key&7{
            0=>{number(buf)?;continue},1=>8,2=>number(buf)? as usize,5=>4,_=>return None
        };
        let (bytes,rest)=buf.split_at_checked(n)?;
        *buf=rest;
        if key==tag{return Some(bytes)}
    }
    None
}
fn nested(mut b:&[u8],path:&[u64])->Option<Vec<u8>>{
    for id in path{b=field(&mut b,id*8+2)?}
    Some(b.to_vec())
}
fn model(mut m:&[u8])->Option<Value>{
    let label=std::str::from_utf8(field(&mut m,10)?).ok()?;
    let mut q=field(&mut m,122)?;
    let fraction=f32::from_le_bytes(field(&mut q,13)?.try_into().ok()?);
    let mut timestamp=field(&mut q,18)?;
    if number(&mut timestamp)?!=8||!(0.0..=1.0).contains(&fraction){return None}
    let reset=number(&mut timestamp)?;
    Some(json!([0,100.0*(1.0-fraction),reset,label]))
}
fn rows(data:Vec<u8>)->Option<Vec<Value>>{
    let wrapper=STANDARD.decode(data).ok()?;
    let status=STANDARD.decode(nested(&wrapper,&[1,2,1])?).ok()?;
    let list=nested(&status,&[33])?;
    let mut input=list.as_slice();
    let mut result=vec![];
    while let Some(m)=field(&mut input,10){
        if let Some(row)=model(m){result.push(row)}
    }
    Some(result)
}
pub fn plan()->Option<Value>{
    let root=std::path::PathBuf::from(std::env::var_os("APPDATA")?);
    let list=["Antigravity IDE","Antigravity"].iter().filter_map(|dir|{
        let path=root.join(dir).join("User/globalStorage/state.vscdb");
        rows(snapshot(&path)?)
    }).max_by_key(|list|list.iter().filter_map(|v|v[2].as_u64()).max())?;
    Some(json!(["Antigravity",null,list]))
}

#[test]
fn check_quota(){
    let row=model(&[10,1,65,122,9,13,0,0,0,63,18,2,8,42]).unwrap();
    assert_eq!(row,json!([0,50.0,42,"A"]));
    assert!(model(&[10,1,65,122,0]).is_none());
    if let Some(p)=plan(){println!("Antigravity quota rows: {}",p[2].as_array().unwrap().len())}
}

