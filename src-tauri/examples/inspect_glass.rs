#[path="../src/antigravity.rs"] mod antigravity;
#[allow(dead_code)]
mod checks{
 include!("../src/extra.rs");
 pub fn run(){
    let plans=tauri::async_runtime::block_on(plans());
    for plan in plans{println!("{}: {} windows",plan[0],plan[2].as_array().unwrap().len());}
    for id in ["docs","downloads","pictures","desktop"]{
        assert!(folder(id).unwrap().is_dir());
        println!("{}: accessible",id);
    }
    let sample=std::env::current_exe().unwrap();
    remember(vec![sample.clone(),sample.clone()]);
    assert_eq!(tauri::async_runtime::block_on(shelf("stash".into())).len(),1);
    forget(&sample);
    assert!(sample.is_file()&&STASH.lock().unwrap().is_empty());
    println!("Stash OK");
 }
}
fn main(){checks::run()}
