export const native=!!window.__TAURI__;
export const invoke=(name,args={})=>native?window.__TAURI__.core.invoke(name,args):Promise.resolve(null);
export const listen=(event,fn)=>native?window.__TAURI__.event.listen(event,e=>fn(e.payload)):Promise.resolve(()=>{});
export async function load(){if(native)return invoke('load_state');const raw=localStorage.getItem('datwanguy-v1');return raw?JSON.parse(raw):null}
export async function save(data){if(native)return invoke('save_state',{data});localStorage.setItem('datwanguy-v1',JSON.stringify(data))}
export async function speak(text,s){if(!s.voice)return;try{if(native){await invoke('speak',{text,rate:s.rate,volume:s.volume,keepAlive:s.voiceKeepAlive??120});return}if('speechSynthesis'in window){speechSynthesis.cancel();const u=new SpeechSynthesisUtterance(text);u.rate=1+s.rate*.1;u.volume=s.volume/100;const voice=speechSynthesis.getVoices().find(v=>v.localService&&v.lang.startsWith('en'));if(voice)u.voice=voice;speechSynthesis.speak(u)}}catch(e){console.warn('Speech unavailable',e)}}
export function stopVoice(){if(native)return invoke('stop_speech');if('speechSynthesis'in window)speechSynthesis.cancel()}
