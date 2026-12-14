export const APPS=['notepad','calculator','paint','explorer'];
export function validateStep(step){
 if(!step||typeof step!=='object'||Array.isArray(step))throw Error('Invalid desktop step.');
 const {kind,value}=step;
 if(kind==='open'&&APPS.includes(value))return {kind,value};
 if(kind==='type'&&typeof value==='string'&&value.trim()&&value.length<=1000&&!/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/.test(value))return {kind,value};
 throw Error('Only approved app launches and up to 1000 characters of plain Notepad text are allowed.');
}
export function validatePlan(raw){
 const steps=Array.isArray(raw)?raw:raw?.steps;
 if(!Array.isArray(steps)||!steps.length||steps.length>3)throw Error('A workflow must contain one to three steps.');
 return steps.map(validateStep);
}
export function command(text){
 const v=String(text).trim(),open=v.match(/^(?:\/open|open)\s+(notepad|calculator|paint|explorer|file explorer)$/i);
 if(open)return {kind:'open',value:open[1].toLowerCase().replace('file explorer','explorer')};
 if(/^\/type\s/i.test(v))return validateStep({kind:'type',value:v.replace(/^\/type\s+/i,'')});
 if(/^\/screen$/i.test(v))return {kind:'screen',value:''};
 if(/^\/plan\s/i.test(v))return {kind:'plan',value:v.replace(/^\/plan\s+/i,'').slice(0,1000)};
 if(/^\/(?:open|type|screen|plan)\b/i.test(v))throw Error('Use /open notepad, /type some text, /screen, or /plan your workflow.');
 return null;
}
export function parsePlan(text){return validatePlan(JSON.parse(String(text).trim()))}
