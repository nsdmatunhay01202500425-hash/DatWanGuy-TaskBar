#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{fs,process::Child,sync::Mutex};
use tauri::{Emitter,Manager,PhysicalPosition,LogicalSize,State,WebviewWindow,WindowEvent};
use serde_json::Value;
mod desktop;
struct SpeechProcess { child: Child, last_request: std::time::Instant, retention: std::time::Duration }
struct Runtime { io: Mutex<()>, speech: Mutex<Option<SpeechProcess>> }
fn err(e: impl std::fmt::Display)->String {e.to_string()}
fn state_path(app:&tauri::AppHandle)->Result<std::path::PathBuf,String>{let p=app.path().app_data_dir().map_err(err)?;fs::create_dir_all(&p).map_err(err)?;Ok(p.join("state.json"))}
fn pet_data(data:&Value)->Value{serde_json::json!({"version":1,"settings":data["settings"],"tasks":data["tasks"],"checkin":data["checkin"],"snoozeUntil":data["snoozeUntil"]})}
#[tauri::command] fn load_state(app:tauri::AppHandle,window:WebviewWindow,rt:State<Runtime>)->Result<Option<Value>,String>{let _lock=rt.io.lock().map_err(err)?;let p=state_path(&app)?; match fs::read_to_string(p){Ok(s)=>{let data:Value=serde_json::from_str(&s).map_err(err)?;Ok(Some(if window.label()=="pet"{pet_data(&data)}else{data}))},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(err(e))}}
#[tauri::command] fn save_state(app:tauri::AppHandle,window:WebviewWindow,rt:State<Runtime>,data:Value)->Result<(),String>{if window.label()!="main" {return Err("Dashboard only".into())}let _lock=rt.io.lock().map_err(err)?;let s=serde_json::to_vec(&data).map_err(err)?;if s.len()>8_000_000{return Err("Local data limit reached; export and prune old records".into())}let p=state_path(&app)?;let tmp=p.with_extension("tmp");fs::write(&tmp,s).map_err(err)?;fs::rename(tmp,p).map_err(err)?;app.emit_to("pet","data-changed",pet_data(&data)).map_err(err)}
fn open_main(app:&tauri::AppHandle){if let Some(w)=app.get_webview_window("main"){let _=w.show();let _=w.unminimize();let _=w.set_focus();}}
#[tauri::command] fn open_dashboard(app:tauri::AppHandle){open_main(&app);}
#[tauri::command] fn pet_action(app:tauri::AppHandle,action:String)->Result<(),String>{open_main(&app);app.emit_to("main","pet-action",action).map_err(err)}
#[tauri::command] fn place_pet(app:tauri::AppHandle,x:f64,y:f64,width:f64,height:f64)->Result<(),String>{let w=app.get_webview_window("pet").ok_or("Missing companion")?;let m=w.primary_monitor().map_err(err)?.ok_or("No monitor")?;let a=m.work_area();let scale=m.scale_factor();let width=width.clamp(90.,320.);let height=height.clamp(70.,340.);let wanted=LogicalSize::new(width,height);let physical=wanted.to_physical::<u32>(scale);if w.inner_size().map_err(err)?!=physical{w.set_size(wanted).map_err(err)?;}let px=a.position.x+((a.size.width.saturating_sub(physical.width)) as f64*x.clamp(0.,1.)) as i32;let py=a.position.y+((a.size.height.saturating_sub(physical.height)) as f64*y.clamp(0.,1.)) as i32;w.set_position(PhysicalPosition::new(px,py)).map_err(err)?;Ok(())}
#[tauri::command] fn pet_visible(app:tauri::AppHandle,visible:bool)->Result<(),String>{let w=app.get_webview_window("pet").ok_or("Missing companion")?;app.emit_to("pet","tray-visibility",visible).map_err(err)?;if visible{w.show().map_err(err)}else{w.hide().map_err(err)}}
fn stop(rt:&Runtime)->Result<(),String>{if let Some(mut p)=rt.speech.lock().map_err(err)?.take(){let _=p.child.kill();let _=p.child.wait();}Ok(())}
#[tauri::command] fn stop_speech(rt:State<Runtime>)->Result<(),String>{stop(&rt)}
#[tauri::command] fn speak(rt:State<Runtime>,text:String,rate:i32,volume:u32,keep_alive:Option<u32>)->Result<(),String>{
 #[cfg(target_os="windows")] {
  use std::io::Write;
  use std::os::windows::process::CommandExt;
  use std::process::{Command,Stdio};
  let msg:String=text.chars().take(1800).collect();
  if msg.trim().is_empty(){return Ok(())}
  let rate=rate.clamp(-5,5);let volume=volume.min(100);
  let retention=keep_alive.unwrap_or(120).clamp(30,600);
  let mut payload=serde_json::to_vec(&serde_json::json!({"text":&msg,"rate":rate,"volume":volume,"keepAlive":retention})).map_err(err)?;
  payload.push(b'\n');
  let mut slot=rt.speech.lock().map_err(err)?;
  let send=|child:&mut Child|->bool{
    if !matches!(child.try_wait(),Ok(None)){return false}
    if let Some(pipe)=child.stdin.as_mut(){pipe.write_all(&payload).and_then(|_|pipe.flush()).is_ok()}else{false}
  };
  // Retire the old worker before its idle-exit boundary can race with a new send.
  // Its Python idle clock starts after playback, so this earlier clock is conservative.
  let ttl=std::time::Duration::from_secs(u64::from(retention));
  if let Some(p)=slot.as_mut(){
    if p.last_request.elapsed()<p.retention && send(&mut p.child){
      p.last_request=std::time::Instant::now();p.retention=ttl;return Ok(())
    }
  }
  if let Some(mut old)=slot.take(){let _=old.child.kill();let _=old.child.wait();}
  if let Some(local)=std::env::var_os("LOCALAPPDATA"){
   let root=std::path::PathBuf::from(local).join("DatWanGuy").join("voice");
   let python=root.join("venv").join("Scripts").join("python.exe");
   if python.is_file() && root.join("kokoro-v1.0.int8.onnx").is_file() && root.join("voices-v1.0.bin").is_file(){
    // Write the embedded source as a normal script, avoiding Windows multiline
    // command-line quoting and preserving the installed legacy test helper.
    let helper=root.join("worker.py");
    if let Err(e)=fs::write(&helper,include_str!("../../voice/speak.py")){return Err(format!("Cannot write Kokoro worker: {}",e))}
    let _=fs::write(root.join("worker-status.txt"),"Rust launching worker\n");
    if let Ok(mut child)=Command::new(python).args(["-I","-u"]).arg(&helper).arg("--worker")
       .env("DW_VOICE_ROOT",&root).env("ONNX_PROVIDER","CPUExecutionProvider")
       .creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(){
      if send(&mut child){*slot=Some(SpeechProcess{child,last_request:std::time::Instant::now(),retention:ttl});return Ok(())}
      let _=child.kill();let _=child.wait();
      let _=fs::write(root.join("worker-status.txt"),"Rust could not send initial speech request\n");
    }
   }
  }
  let child=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate=[int]$env:DW_RATE; $s.Volume=[int]$env:DW_VOLUME; $s.Speak($env:DW_TEXT); $s.Dispose()"])
   .env("DW_TEXT",&msg).env("DW_RATE",rate.to_string()).env("DW_VOLUME",volume.to_string())
   .creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
  *slot=Some(SpeechProcess{child,last_request:std::time::Instant::now(),retention:ttl});Ok(())
 }
 #[cfg(not(target_os="windows"))] {let _=(rt,text,rate,volume,keep_alive);Err("Native speech is Windows-only".into())}
}
#[tauri::command] fn exit_app(app:tauri::AppHandle,rt:State<Runtime>){let _=stop(&rt);app.exit(0);}
fn main(){tauri::Builder::default().manage(Runtime{io:Mutex::new(()),speech:Mutex::new(None)}).invoke_handler(tauri::generate_handler![load_state,save_state,open_dashboard,pet_action,place_pet,pet_visible,speak,stop_speech,exit_app,desktop::desktop_action]).setup(|app|{use tauri::menu::{Menu,MenuItem};use tauri::tray::TrayIconBuilder;let open=MenuItem::with_id(app,"open","Open DatWanGuy",true,None::<&str>)?;let show=MenuItem::with_id(app,"show","Show Mob",true,None::<&str>)?;let hide=MenuItem::with_id(app,"hide","Hide Mob",true,None::<&str>)?;let quit=MenuItem::with_id(app,"quit","Exit",true,None::<&str>)?;let menu=Menu::with_items(app,&[&open,&show,&hide,&quit])?;let mut tray=TrayIconBuilder::new().menu(&menu).tooltip("DatWanGuy").on_menu_event(|app,e|match e.id.as_ref(){"open"=>open_main(app),"show"=>{if let Some(w)=app.get_webview_window("pet"){let _=w.show();let _=app.emit_to("pet","tray-visibility",true);}},"hide"=>{if let Some(w)=app.get_webview_window("pet"){let _=app.emit_to("pet","tray-visibility",false);let _=w.hide();}},"quit"=>{let _=stop(&app.state::<Runtime>());app.exit(0);},_=>{}});if let Some(icon)=app.default_window_icon(){tray=tray.icon(icon.clone());}tray.build(app)?;Ok(())}).on_window_event(|w,e|{if let WindowEvent::CloseRequested{api,..}=e{api.prevent_close();let _=w.hide();}}).run(tauri::generate_context!()).expect("DatWanGuy startup failed");}
