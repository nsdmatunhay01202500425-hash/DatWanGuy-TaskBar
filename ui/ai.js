const cfg={provider:'local',key:'',model:'mob-ai',keepAlive:300,context:2048};
export const config=cfg;
export async function ask(prompt,{maxTokens=384,json=false}={}){if(cfg.provider==='local')throw Error('Select an AI provider in Settings first.');const model=cfg.model.trim();if(!/^[a-zA-Z0-9_.:/-]{1,100}$/.test(model))throw Error('Enter a valid model name.');let url,body,headers={'Content-Type':'application/json'};if(cfg.provider==='gemini'){if(!cfg.key)throw Error('Enter your Gemini API key.');url='https://generativelanguage.googleapis.com/v1beta/models/'+encodeURIComponent(model)+':generateContent';headers['x-goog-api-key']=cfg.key;body={contents:[{parts:[{text:prompt}]}],generationConfig:{maxOutputTokens:3000}}}else{url='http://127.0.0.1:11434/api/generate';body={model,prompt,stream:false,keep_alive:cfg.keepAlive,options:{num_ctx:cfg.context,num_predict:Math.min(maxTokens,Math.floor(cfg.context/2))}};if(json)body.format='json'}const r=await fetch(url,{method:'POST',headers,body:JSON.stringify(body),signal:AbortSignal.timeout(120000)});if(!r.ok)throw Error(`AI request failed (${r.status}). Check model, API key, quota or local server.`);const data=await r.json();const result=cfg.provider==='gemini'?data.candidates?.[0]?.content?.parts?.filter(p=>!p.thought).map(p=>p.text||'').join(''):data.response;if(!result)throw Error('No AI response.');return result}
export function parseQuiz(text){let raw=text.trim().replace(/^```(?:json)?\s*/i,'').replace(/\s*```$/,'');let q=JSON.parse(raw);if(!Array.isArray(q)||q.length<1||q.length>30||q.some(x=>typeof x.question!=='string'||!Array.isArray(x.options)||x.options.length!==4||x.options.some(y=>typeof y!=='string')||!Number.isInteger(x.answer)||x.answer<0||x.answer>3))throw Error('AI returned invalid quiz data. Try again.');return q}

export function restoreConfig(settings){
 cfg.provider=['local','ollama','gemini'].includes(settings.aiProvider)?settings.aiProvider:'local';
 cfg.model=typeof settings.aiModel==='string'?settings.aiModel:'mob-ai';
 cfg.keepAlive=[0,60,300,900].includes(Number(settings.aiKeepAlive))?Number(settings.aiKeepAlive):300;
 cfg.context=[2048,4096,8192].includes(Number(settings.aiContext))?Number(settings.aiContext):2048;
 cfg.key='';
}
export async function unload(){
 if(cfg.provider!=='ollama')throw Error('Select Ollama first.');
 const r=await fetch('http://127.0.0.1:11434/api/generate',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({model:cfg.model,keep_alive:0}),signal:AbortSignal.timeout(30000)});
 if(!r.ok)throw Error('Ollama unload failed: '+r.status);
}
