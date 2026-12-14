// Fixed Windows allowlist. No shell, arbitrary paths, or global key injection.
#[cfg(target_os="windows")]
mod platform {
    use std::{ffi::c_void, path::{Path, PathBuf}, process::Command, thread, time::Duration};
    use std::sync::atomic::{AtomicBool, Ordering};
    type Hwnd = *mut c_void;
    type Handle = *mut c_void;
    #[repr(C)]
    struct Rect { left:i32, top:i32, right:i32, bottom:i32 }
    #[repr(C)]
    struct GuiInfo {
        size:u32, flags:u32, active:Hwnd, focus:Hwnd, capture:Hwnd,
        menu_owner:Hwnd, move_size:Hwnd, caret:Hwnd, caret_rect:Rect,
    }
    #[link(name="user32")]
    extern "system" {
        fn MessageBoxW(hwnd:Hwnd, text:*const u16, caption:*const u16, flags:u32)->i32;
        fn GetForegroundWindow()->Hwnd;
        fn GetWindowTextW(hwnd:Hwnd, text:*mut u16, max:i32)->i32;
        fn GetWindowThreadProcessId(hwnd:Hwnd, pid:*mut u32)->u32;
        fn GetGUIThreadInfo(thread:u32, info:*mut GuiInfo)->i32;
        fn GetClassNameW(hwnd:Hwnd, name:*mut u16, max:i32)->i32;
        fn SendMessageTimeoutW(hwnd:Hwnd,msg:u32,wparam:usize,lparam:isize,flags:u32,timeout:u32,result:*mut usize)->isize;
    }
    #[link(name="kernel32")]
    extern "system" {
        fn OpenProcess(access:u32, inherit:i32, pid:u32)->Handle;
        fn QueryFullProcessImageNameW(process:Handle,flags:u32,name:*mut u16,size:*mut u32)->i32;
        fn CloseHandle(handle:Handle)->i32;
        fn GetSystemDirectoryW(buffer:*mut u16,size:u32)->u32;
    }
    static BUSY:AtomicBool=AtomicBool::new(false);
    struct Reset;
    impl Drop for Reset { fn drop(&mut self){ BUSY.store(false,Ordering::Release); } }
    fn wide(v:&str)->Vec<u16>{v.encode_utf16().chain(std::iter::once(0)).collect()}
    fn approve(message:&str)->bool{
        let text=wide(message);let title=wide("DatWanGuy - approve desktop action");
        // MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST
        unsafe{MessageBoxW(std::ptr::null_mut(),text.as_ptr(),title.as_ptr(),0x00050124)==6}
    }
    fn system_dir()->Result<PathBuf,String>{
        let mut buf=[0u16;32768];let len=unsafe{GetSystemDirectoryW(buf.as_mut_ptr(),buf.len() as u32)} as usize;
        if len==0||len>=buf.len(){return Err("Cannot locate the Windows system directory.".into())}
        Ok(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
    fn pid(hwnd:Hwnd)->u32{
        let mut p=0;unsafe{GetWindowThreadProcessId(hwnd,&mut p)};p
    }
    fn image(p:u32)->Option<PathBuf>{
        if p==0{return None}
        let h=unsafe{OpenProcess(0x1000,0,p)};if h.is_null(){return None}
        let mut name=vec![0u16;32768];let mut len=name.len() as u32;
        let ok=unsafe{QueryFullProcessImageNameW(h,0,name.as_mut_ptr(),&mut len)};
        unsafe{CloseHandle(h)};
        if ok==0||len as usize>=name.len(){None}else{Some(PathBuf::from(String::from_utf16_lossy(&name[..len as usize])))}
    }
    fn title(hwnd:Hwnd)->String{
        let mut name=[0u16;512];let n=unsafe{GetWindowTextW(hwnd,name.as_mut_ptr(),name.len() as i32)};
        String::from_utf16_lossy(&name[..n.max(0) as usize])
    }
    fn trusted_notepad(path:&Path)->bool{
        let p=path.to_string_lossy().to_lowercase();
        if !p.ends_with("\\notepad.exe"){return false}
        let system=system_dir().ok().map(|x|x.to_string_lossy().to_lowercase()+"\\notepad.exe");
        if system.as_deref()==Some(p.as_str()){return true}
        if let Some(root)=std::env::var_os("ProgramFiles"){
            let prefix=PathBuf::from(root).join("WindowsApps").to_string_lossy().to_lowercase()+"\\microsoft.windowsnotepad_";
            if p.starts_with(&prefix){return true}
        }
        false
    }
    fn insert(text:&str)->Result<String,String>{
        let hwnd=unsafe{GetForegroundWindow()};if hwnd.is_null(){return Err("No foreground window.".into())}
        let owner=pid(hwnd);
        if !image(owner).as_deref().map(trusted_notepad).unwrap_or(false){return Err("Foreground app is not a recognized Notepad. No text sent.".into())}
        let mut info:GuiInfo=unsafe{std::mem::zeroed()};info.size=std::mem::size_of::<GuiInfo>() as u32;
        if unsafe{GetGUIThreadInfo(0,&mut info)}==0||info.focus.is_null()||pid(info.focus)!=owner{return Err("Notepad editor is not focused. No text sent.".into())}
        let mut cls=[0u16;128];let n=unsafe{GetClassNameW(info.focus,cls.as_mut_ptr(),cls.len() as i32)};
        let class=String::from_utf16_lossy(&cls[..n.max(0) as usize]).to_lowercase();
        if !["edit","richedit50w","richeditd2dpt","richeditd2d"].contains(&class.as_str()){return Err("Focused control is not a supported Notepad editor. No text sent.".into())}
        if unsafe{GetForegroundWindow()}!=hwnd||pid(info.focus)!=owner{return Err("Target changed. No text sent.".into())}
        let input=wide(&text.replace("\r\n","\n").replace('\n',"\r\n"));
        let mut result=0usize;
        // EM_REPLACESEL sends literal text to a specific edit control, not global input.
        let sent=unsafe{SendMessageTimeoutW(info.focus,0x00C2,1,input.as_ptr() as isize,0x0002,2000,&mut result)};
        if sent==0{return Err("Editor did not acknowledge insertion; inspect Notepad before retrying.".into())}
        Ok("Plain text insertion sent to Notepad. Check the document.".into())
    }
    pub fn execute(kind:String,value:String)->Result<String,String>{
        if BUSY.compare_exchange(false,true,Ordering::Acquire,Ordering::Relaxed).is_err(){return Err("Another desktop action is in progress.".into())}
        let _reset=Reset;
        match kind.as_str(){
            "open"=>{
                let exe=match value.as_str(){"notepad"=>"notepad.exe","calculator"=>"calc.exe","paint"=>"mspaint.exe","explorer"=>"explorer.exe",_=>return Err("App is not approved.".into())};
                if !approve(&format!("Open {}? No files or arguments will be passed.",value)){return Err("Cancelled by user.".into())}
                let dir=system_dir()?;
                let path=if value=="explorer"{dir.parent().ok_or("Cannot locate Windows directory")?.join(exe)}else{dir.join(exe)};
                Command::new(path).spawn().map_err(|e|e.to_string())?;
                Ok(format!("Launch requested for {}.",value))
            },
            "type"=>{
                if value.trim().is_empty()||value.chars().count()>1000||value.chars().any(|c|c.is_control()&&c!='\n'&&c!='\r'&&c!='\t'){return Err("Invalid plain text.".into())}
                if !approve(&format!("Insert the following literal text into the focused Notepad editor? Selected text may be replaced.\n\n{}\n\nAfter Yes, switch to Notepad and click its document editor within 5 seconds.",value)){return Err("Cancelled by user.".into())}
                thread::sleep(Duration::from_secs(5));insert(&value)
            },
            "screen"=>{
                if !value.is_empty(){return Err("Screen inspection takes no input.".into())}
                if !approve("Inspect the foreground application and window title only? No screenshot or document contents will be read. After Yes, switch to the target window within 5 seconds."){return Err("Cancelled by user.".into())}
                thread::sleep(Duration::from_secs(5));let hwnd=unsafe{GetForegroundWindow()};
                if hwnd.is_null(){return Err("No foreground window.".into())}
                let app=image(pid(hwnd)).and_then(|p|p.file_name().map(|n|n.to_string_lossy().into_owned())).unwrap_or_else(||"Unknown application".into());
                Ok(format!("Foreground: {} | {}",app,title(hwnd)))
            },
            _=>Err("Unsupported desktop action.".into())
        }
    }
}
#[tauri::command]
pub async fn desktop_action(window:tauri::WebviewWindow,kind:String,value:String)->Result<String,String>{
    if window.label()!="main"{return Err("Dashboard only.".into())}
    #[cfg(target_os="windows")]
    { tauri::async_runtime::spawn_blocking(move||platform::execute(kind,value)).await.map_err(|e|e.to_string())? }
    #[cfg(not(target_os="windows"))]
    { let _=(kind,value);Err("Desktop actions require Windows.".into()) }
}
