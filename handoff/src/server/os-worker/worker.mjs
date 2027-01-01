// wfOS 2.1.x —— os.mcwfcc.win Worker
// 保留原有激活码后台，新增开发者账号、审批、测试版下载与试用/测试版权限校验。
// 需要绑定：CODES (KV, 激活码与会话)、KV (KV, 开发者/线索/会话)、DOWNLOADS (R2, 测试版镜像)
// 管理员账号口令来自环境变量 ADMIN_USER / ADMIN_KEY，不写进源码。

const STYLE = `*{box-sizing:border-box;margin:0;padding:0}
body{font-family:-apple-system,"Segoe UI","PingFang SC","Microsoft YaHei",sans-serif;background:#eef2f7;color:#1b2430;line-height:1.6}
.wrap{max-width:980px;margin:0 auto;padding:44px 20px 80px}
.card{background:#fff;border:1px solid #e2e8f2;border-radius:16px;padding:26px 28px;box-shadow:0 18px 40px -30px rgba(28,50,90,.45);margin-bottom:18px}
h1{font-size:23px;margin-bottom:6px}h2{font-size:18px;margin:0 0 10px}.sub{color:#5d6b7e;font-size:14px;margin-bottom:20px}
.row{display:flex;gap:10px;flex-wrap:wrap;align-items:center;margin-bottom:14px}
label{font-size:13px;color:#42536b}
input{padding:9px 11px;border:1px solid #d7deea;border-radius:8px;font-size:14px;width:140px}
button{padding:9px 18px;border:0;border-radius:8px;background:#2f6fed;color:#fff;font-size:14px;font-weight:600;cursor:pointer}
button.ghost{background:#eef3ff;color:#2f6fed;border:1px solid #d7e2fb}
button.danger{background:#e2493f}
.item{display:flex;justify-content:space-between;gap:12px;padding:11px 13px;border:1px solid #e6ecf6;border-radius:10px;background:#f8fafe;margin-bottom:8px;font-size:14px;flex-wrap:wrap}
.code{font-family:ui-monospace,Menlo,Consolas,monospace;font-size:15px;letter-spacing:1px;color:#12306b}
.meta{font-size:12px;color:#7a8798}.bad{color:#c0392b;font-size:13px}.good{color:#168040;font-size:13px}
textarea{width:100%;height:110px;padding:11px;border:1px solid #d7deea;border-radius:10px;font-family:ui-monospace,monospace;font-size:13px;margin-top:8px}
.tag{display:inline-block;padding:1px 8px;border-radius:999px;font-size:12px;background:#eef3ff;color:#2f6fed;margin-left:6px}
.tag.pending{background:#fff4dd;color:#a3670a}.tag.disabled{background:#fdecea;color:#c0392b}.tag.active{background:#e8f8ee;color:#168040}
a{color:#2f6fed;text-decoration:none}a:hover{text-decoration:underline}
.nav{font-size:13px;color:#5d6b7e;margin-bottom:18px}.nav a{margin-right:14px}`;

const HOME_PAGE = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>文凡 OS 后台</title><style>${STYLE}
h1{font-size:30px}.lead{font-size:15px;color:#42536b;margin:8px 0 22px}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:14px}
.tile{display:block;padding:18px;border:1px solid #e2e8f2;border-radius:14px;background:#fff}.tile b{display:block;font-size:16px;color:#1b2430;margin-bottom:6px}.tile span{font-size:13px;color:#64748b}
</style></head><body><div class="wrap"><div class="card"><h1>文凡 OS 云端后台</h1>
<div class="lead">开发者计划、测试版权限与激活码管理统一在这里。普通用户请从 Releases 下载正式版。</div>
<div class="grid">
<a class="tile" href="/register"><b>开发者申请注册</b><span>邮箱 + 昵称 + 口令；提交后等待管理员审批。</span></a>
<a class="tile" href="/developer/login"><b>开发者登录 / 测试版下载</b><span>仅已登录且状态为「已通过」的开发者可见。</span></a>
<a class="tile" href="/login"><b>管理后台</b><span>审批/停用/删除开发者，管理激活码与邮件线索。</span></a>
</div></div>
<div class="card"><h2>测试版规则</h2><div class="sub">测试版与 7 天试用只对已在后台注册并通过审批的开发者开放。未注册账号一律拒绝；后台不可用时系统会明确提示并拒绝，不会静默放行。</div></div>
</div></body></html>`;

const LOGIN_PAGE = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>登录 · 文凡 OS 后台</title>
<style>
*{box-sizing:border-box;margin:0;padding:0}
body{font-family:-apple-system,"Segoe UI","PingFang SC","Microsoft YaHei",sans-serif;background:#eef2f7;display:flex;min-height:100vh;align-items:center;justify-content:center;color:#1b2430}
.box{background:#fff;border:1px solid #e2e8f2;border-radius:16px;padding:34px 32px;width:350px;box-shadow:0 20px 44px -30px rgba(28,50,90,.5)}
h1{font-size:20px;margin-bottom:4px}
p{color:#5d6b7e;font-size:13px;margin-bottom:20px}
label{font-size:12px;color:#5d6b7e;display:block;margin-bottom:5px}
input{width:100%;padding:11px 13px;border:1px solid #d7deea;border-radius:9px;font-size:15px;margin-bottom:14px}
button{width:100%;padding:11px;border:0;border-radius:9px;background:#2f6fed;color:#fff;font-size:15px;font-weight:600;cursor:pointer}
.err{color:#c0392b;font-size:13px;margin-bottom:10px;min-height:18px}
a{color:#2f6fed;font-size:13px}
</style></head><body><div class="box">
<h1>文凡 OS 管理后台</h1><p>请输入管理员账号和密码</p>
<div class="err" id="e"></div>
<label>账号</label><input id="user" value="admin" autocomplete="username">
<label>密码</label><input id="pw" type="password" autocomplete="current-password" autofocus>
<button onclick="go()">登录</button>
<p style="margin-top:14px"><a href="/">返回首页</a></p>
<script>
async function go(){
  const r=await fetch('/api/login',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({user:document.getElementById('user').value,pw:document.getElementById('pw').value})});
  const j=await r.json();
  if(j.ok){const n=new URLSearchParams(location.search).get('next');location=(n&&n.startsWith('/')&&!n.startsWith('//'))?n:'/admin';}
  else document.getElementById('e').textContent=j.error||'账号或密码不正确';
}
document.getElementById('pw').addEventListener('keydown',e=>{if(e.key==='Enter')go();});
</script></div></body></html>`;

const ADMIN_PAGE = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>管理后台 · 文凡 OS</title><style>${STYLE}</style></head><body><div class="wrap">
<div class="nav"><a href="/">首页</a><a href="/register">开发者注册</a><a href="/beta">测试版页</a><a href="#" onclick="logout();return false">退出</a></div>
<div class="card">
<h1>激活码后台</h1>
<div class="sub">生成随机激活码，可限定有效期、时间期间或可激活次数（三选一互斥）；企业版激活包调用 /api/activate 做一次性核销。</div>
<div class="row"><label>数量</label><input id="n" type="number" value="5" min="1" max="50"></div>
<div class="row" id="modes">
<label>模式（互斥，三选一）</label>
<label><input type="radio" name="mode" value="perm" checked style="width:auto"> 永久（不过期，只能激活 1 次）</label>
<label><input type="radio" name="mode" value="days" style="width:auto"> 限时</label>
<input id="d" type="number" value="30" min="1" style="width:76px"> <span class="meta">天</span>
<label><input type="radio" name="mode" value="uses" style="width:auto"> 限次</label>
<input id="u" type="number" value="5" min="1" max="99" style="width:76px"> <span class="meta">次</span>
</div>
<div class="row"><button onclick="gen()">生成</button><button class="ghost" onclick="load()">刷新</button><span id="msg" class="bad"></span></div>
<div id="list"></div><textarea id="out" readonly placeholder="生成结果"></textarea>
</div>
<div class="card">
<h1>开发者审批</h1>
<div class="sub">只有状态为「已通过（active）」的开发者才能登录后下载测试版、在 wfOS 内通过试用/测试版校验。</div>
<div class="row"><button class="ghost" onclick="loadDevs()">刷新开发者</button><span id="dmsg" class="bad"></span></div>
<div id="devs"></div>
</div>
<div class="card">
<h1>开发者计划邮件上报</h1>
<div class="sub">wfOS 桌面「开发者计划」提交的邮箱线索。</div>
<div id="leads"></div>
</div>
<script>
function esc(s){return String(s==null?'':s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));}
async function gen(){
  const m=document.querySelector('input[name=mode]:checked').value;
  const q='/api/gen?n='+document.getElementById('n').value+'&mode='+m+
    (m==='days' ? '&days='+document.getElementById('d').value : '')+
    (m==='uses' ? '&uses='+document.getElementById('u').value : '');
  const r=await fetch(q,{method:'POST',cache:'no-store'});
  if(r.status===401){location.replace('/login?next=/admin');return;}
  const j=await r.json();
  if(!j.ok){document.getElementById('msg').textContent=j.error||'失败';return;}
  document.getElementById('msg').textContent='';
  document.getElementById('out').value=j.codes.join('\\n');load();
}
async function load(){
  const r=await fetch('/api/list',{cache:'no-store'});
  if(r.status===401){location.replace('/login?next=/admin');return;}
  const j=await r.json();
  if(!j.ok){document.getElementById('msg').textContent=j.error||'失败';return;}
  document.getElementById('list').innerHTML=j.items.map(x=>
   '<div class="item"><div><div class="code">'+esc(x.code)+'</div><div class="meta">生成 '+esc(x.created)+
   ' · '+(x.mode==='perm'?'永久':x.mode==='days'?('限时，到期 '+esc(x.exp)):'限次')+' · 已用 '+esc(x.uses)+'/'+esc(x.max)+'</div></div></div>').join('');
}
async function loadDevs(){
  const r=await fetch('/api/admin/devs',{cache:'no-store'});
  if(r.status===401){location.replace('/login?next=/admin');return;}
  const j=await r.json();
  if(!j.ok){document.getElementById('dmsg').textContent=j.error||'失败';return;}
  document.getElementById('dmsg').textContent='';
  document.getElementById('devs').innerHTML=j.items.length?j.items.map(x=>{
    const badge=x.status==='active'?'已通过':x.status==='disabled'?'已停用':'待审批';
    return '<div class="item"><div><b>'+esc(x.nick)+'</b> <span class="code">'+esc(x.id)+'</span><span class="tag '+esc(x.status)+'">'+badge+'</span>'+
      '<div class="meta">'+esc(x.email)+' · 注册 '+esc(x.created)+'</div></div><div class="row" style="margin:0">'+
      (x.status!=='active'?'<button onclick="devAct(\\''+esc(x.id)+'\\',\\'approve\\')">通过</button>':'')+
      (x.status!=='disabled'?'<button class="ghost" onclick="devAct(\\''+esc(x.id)+'\\',\\'disable\\')">停用</button>':'')+
      '<button class="danger" onclick="devAct(\\''+esc(x.id)+'\\',\\'delete\\')">删除</button></div></div>';
  }).join(''):'<div class="meta">暂无开发者账号</div>';
}
async function devAct(id,action){
  if(action==='delete'&&!confirm('确定删除开发者 '+id+'？此操作不可恢复。'))return;
  const r=await fetch('/api/admin/dev/action',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({id:id,action:action})});
  const j=await r.json();if(!j.ok){document.getElementById('dmsg').textContent=j.error||'操作失败';return;}
  loadDevs();
}
async function loadLeads(){
  const r=await fetch('/api/admin/leads',{cache:'no-store'});
  if(!r.ok)return;
  const j=await r.json();
  if(!j.ok)return;
  document.getElementById('leads').innerHTML=j.items.length?j.items.map(x=>'<div class="item"><div><b>'+esc(x.email)+'</b><div class="meta">'+esc(x.id)+' · '+esc(x.created)+'</div></div></div>').join(''):'<div class="meta">暂无邮件线索</div>';
}
async function logout(){await fetch('/api/logout',{method:'POST'});location='/';}
load();loadDevs();loadLeads();
</script></div></body></html>`;

const REGISTER_PAGE = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>开发者申请注册 · 文凡 OS</title><style>${STYLE}
.form{max-width:460px;margin:0 auto}.form input{width:100%;margin-bottom:12px;padding:11px 13px;font-size:15px}.form button{width:100%}</style></head><body><div class="wrap"><div class="card form">
<div class="nav"><a href="/">首页</a><a href="/developer/login">开发者登录</a></div>
<h1>开发者申请注册</h1><div class="sub">注册后可下载测试版并使用 7 天试用；需管理员审批通过后生效。</div>
<div id="msg" class="bad"></div>
<label>邮箱</label><input id="email" type="email" autocomplete="email" placeholder="name@example.com">
<label>昵称</label><input id="nick" maxlength="32" placeholder="显示名称">
<label>口令（至少 6 位）</label><input id="pw" type="password" autocomplete="new-password">
<button onclick="reg()">提交注册</button>
<p id="done" class="good" style="margin-top:14px"></p>
<script>
async function reg(){
  const email=document.getElementById('email').value.trim(),nick=document.getElementById('nick').value.trim(),password=document.getElementById('pw').value;
  const r=await fetch('/api/dev/register',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({email,nick,password})});
  const j=await r.json();
  if(!j.ok){document.getElementById('msg').textContent=j.error||'注册失败';return;}
  document.getElementById('msg').textContent='';
  document.getElementById('done').textContent='注册成功，开发者 ID：'+j.id+'。等待管理员审批后即可登录下载测试版。';
}
</script></div></div></body></html>`;

const DEV_LOGIN_PAGE = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>开发者登录 · 文凡 OS</title><style>${STYLE}
.form{max-width:460px;margin:0 auto}.form input{width:100%;margin-bottom:12px;padding:11px 13px;font-size:15px}.form button{width:100%}</style></head><body><div class="wrap"><div class="card form">
<div class="nav"><a href="/">首页</a><a href="/register">申请注册</a></div>
<h1>开发者登录</h1><div class="sub">仅已通过审批的开发者可以进入测试版下载页。</div>
<div id="msg" class="bad"></div>
<label>邮箱</label><input id="email" type="email" autocomplete="username">
<label>口令</label><input id="pw" type="password" autocomplete="current-password">
<button onclick="go()">登录</button>
<script>
async function go(){
  const r=await fetch('/api/dev/login',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({email:document.getElementById('email').value.trim(),password:document.getElementById('pw').value})});
  const j=await r.json();
  if(j.ok){location='/beta';return;}
  document.getElementById('msg').textContent=j.error||'登录失败';
}
document.getElementById('pw').addEventListener('keydown',e=>{if(e.key==='Enter')go();});
</script></div></div></body></html>`;

const BETA_DENIED = `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>403 · 仅限已注册开发者</title><style>${STYLE}
.big{font-size:64px;font-weight:800;color:#c0392b;line-height:1}</style></head><body><div class="wrap"><div class="card">
<div class="big">403</div><h1 style="margin-top:12px">仅限已注册并审批通过的开发者</h1>
<div class="sub" id="why">测试版和 7 天试用只对后台已注册的开发者开放。</div>
<div class="row"><a href="/developer/login">开发者登录</a><a href="/register">申请注册</a><a href="/">返回首页</a></div>
</div></div><script>
const why=new URLSearchParams(location.search).get('why');
const map={login:'你还没有登录开发者账号。',pending:'账号仍在等待管理员审批。',disabled:'账号已被停用。',not_dev:'当前账号不是已注册的开发者。'};
if(why&&map[why])document.getElementById('why').textContent=map[why];
</script></body></html>`;

const BETA_KEY = 'wfos/wfos-test.iso';
const ALPHA = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
function pick(n){const b=new Uint8Array(n);crypto.getRandomValues(b);let s='';for(let i=0;i<n;i++)s+=ALPHA[b[i]%ALPHA.length];return s;}
function makeCode(){return [pick(4),pick(4),pick(2),pick(3),pick(4)].join('-');}
function json(o,st){return new Response(JSON.stringify(o),{status:st||200,headers:{'content-type':'application/json; charset=utf-8','cache-control':'no-store','x-content-type-options':'nosniff'}});}
function html(body,st,extra){return new Response(body,{status:st||200,headers:Object.assign({'content-type':'text/html; charset=utf-8','cache-control':'no-store, no-cache, must-revalidate, private','pragma':'no-cache','expires':'0','vary':'Cookie','x-content-type-options':'nosniff','x-frame-options':'DENY','referrer-policy':'no-referrer'},extra||{})});}
function redirect(loc,extra){return new Response(null,{status:302,headers:Object.assign({'location':loc,'cache-control':'no-store'},extra||{})});}
function cookie(req,name){const h=req.headers.get('cookie')||'';for(const p of h.split(';')){const i=p.indexOf('=');if(i<0)continue;if(p.slice(0,i).trim()===name){try{return decodeURIComponent(p.slice(i+1).trim());}catch(e){return '';}}}return '';}
async function readJson(req){try{return await req.json();}catch(e){return {};}}
async function authed(req,env){
  const t=cookie(req,'wfsess');
  if(!t) return false;
  const v=await env.CODES.get('sess:'+t);
  if(!v) return false;
  const o=JSON.parse(v);
  return !o.exp || Date.now() < Date.parse(o.exp);
}
function bufToHex(buf){return [...new Uint8Array(buf)].map(b=>b.toString(16).padStart(2,'0')).join('');}
function hexToBuf(h){const b=new Uint8Array(h.length/2);for(let i=0;i<b.length;i++)b[i]=parseInt(h.slice(i*2,i*2+2),16);return b;}
async function hashPw(pw,saltHex){
  const key=await crypto.subtle.importKey('raw',new TextEncoder().encode(pw),'PBKDF2',false,['deriveBits']);
  // Cloudflare Workers caps PBKDF2 at 100000 iterations.
  const bits=await crypto.subtle.deriveBits({name:'PBKDF2',salt:hexToBuf(saltHex),iterations:100000,hash:'SHA-256'},key,256);
  return bufToHex(bits);
}
function safeEq(a,b){if(typeof a!=='string'||typeof b!=='string'||a.length!==b.length)return false;let r=0;for(let i=0;i<a.length;i++)r|=a.charCodeAt(i)^b.charCodeAt(i);return r===0;}
function normEmail(v){return String(v||'').trim().toLowerCase();}
function cleanNick(v){return String(v||'').trim().slice(0,32);}
function validEmail(e){return e.length>=6&&e.length<=120&&/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(e);}
async function getDev(env,id){if(!id)return null;const v=await env.KV.get('os:dev:id:'+id);if(!v)return null;try{return JSON.parse(v);}catch(e){return null;}}
function publicDev(d){return {id:d.id,email:d.email,nick:d.nick,status:d.status,created:d.created,updated:d.updated};}
async function devSession(req,env){
  const t=cookie(req,'devsess');
  if(!t) return {err:'login'};
  const v=await env.KV.get('os:devsess:'+t);
  if(!v) return {err:'login'};
  let s;try{s=JSON.parse(v);}catch(e){return {err:'login'};}
  if(s.exp&&Date.now()>Date.parse(s.exp))return {err:'login'};
  const d=await getDev(env,s.id);
  if(!d)return {err:'not_dev'};
  if(d.status==='disabled')return {err:'disabled',dev:d};
  if(d.status!=='active')return {err:'pending',dev:d};
  return {dev:d};
}
async function listKv(env,prefix){
  const out=[];let cursor;
  for(let n=0;n<10;n++){
    const l=await env.KV.list({prefix,cursor,limit:200});
    for(const k of l.keys){const v=await env.KV.get(k.name);if(v){try{out.push(JSON.parse(v));}catch(e){}}}
    if(l.list_complete)break;cursor=l.cursor;
  }
  return out;
}

export default {
  async fetch(req,env){
    const u=new URL(req.url),p=u.pathname;
    try{
      if(p==='/health')return json({ok:true,service:'wfos-os',time:new Date().toISOString()});
      if(p==='/')return html(HOME_PAGE);
      if(p==='/login')return html(LOGIN_PAGE);
      if(p==='/register')return html(REGISTER_PAGE);
      if(p==='/developer/login')return html(DEV_LOGIN_PAGE);

      if(p==='/admin'){
        if(!(await authed(req,env)))return redirect('/login?next=/admin');
        return html(ADMIN_PAGE);
      }
      if(p==='/api/login'){
        if(req.method!=='POST')return json({ok:false,error:'请用 POST'},405);
        const b=await readJson(req);
        const ip=req.headers.get('cf-connecting-ip')||'na';const rlKey='rl:'+ip;
        const rlv=await env.CODES.get(rlKey);let rlo=rlv?JSON.parse(rlv):{n:0,until:0};
        if(rlo.until&&Date.now()<rlo.until)return json({ok:false,error:'尝试次数过多，请 10 分钟后再试'},429);
        const okUser=String(b.user||'')===(env.ADMIN_USER||'admin');
        if(!okUser||!safeEq(String(b.pw||''),String(env.ADMIN_KEY||''))){
          rlo.n=(rlo.n||0)+1;if(rlo.n>=5){rlo.until=Date.now()+600000;rlo.n=0;}
          await env.CODES.put(rlKey,JSON.stringify(rlo),{expirationTtl:3600});
          return json({ok:false,error:'账号或密码不正确'},401);
        }
        await env.CODES.delete(rlKey);
        const t=pick(32),exp=new Date(Date.now()+8*3600000).toISOString();
        await env.CODES.put('sess:'+t,JSON.stringify({exp}),{expirationTtl:28800});
        return new Response(JSON.stringify({ok:true}),{status:200,headers:{'content-type':'application/json','set-cookie':'wfsess='+t+'; HttpOnly; Path=/; Max-Age=28800; SameSite=Lax; Secure','cache-control':'no-store'}});
      }
      if(p==='/api/logout'){
        if(req.method!=='POST')return json({ok:false,error:'请用 POST'},405);
        const t=cookie(req,'wfsess');if(t)await env.CODES.delete('sess:'+t);
        return new Response(JSON.stringify({ok:true}),{headers:{'content-type':'application/json','set-cookie':'wfsess=; HttpOnly; Path=/; Max-Age=0; SameSite=Lax; Secure','cache-control':'no-store'}});
      }

      // ---------- 激活码：原逻辑保留 ----------
      if(p==='/api/gen'){
        if(!(await authed(req,env)))return json({ok:false,error:'未登录'},401);
        let n=parseInt(u.searchParams.get('n')||'1',10);if(!(n>=1))n=1;if(n>50)n=50;
        const mode=u.searchParams.get('mode')||'perm';
        if(mode!=='perm'&&mode!=='days'&&mode!=='uses')return json({ok:false,error:'模式只能是 perm/days/uses'},400);
        // 三选一互斥：一次只读取当前模式对应的参数，同时填了别的参数也不会生效。
        let max=1,exp=null;
        if(mode==='days'){
          const days=parseInt(u.searchParams.get('days')||'30',10);
          if(!(days>=1))return json({ok:false,error:'天数非法'},400);
          if(days>3650)return json({ok:false,error:'天数最多 3650'},400);
          exp=new Date(Date.now()+days*86400000).toISOString();max=1;
        }else if(mode==='uses'){
          const uses=parseInt(u.searchParams.get('uses')||'5',10);
          if(!(uses>=1))return json({ok:false,error:'次数非法'},400);
          if(uses>99)return json({ok:false,error:'次数最多 99'},400);
          max=uses;exp=null;
        }
        const created=new Date().toISOString(),codes=[];
        for(let i=0;i<n;i++){const c=makeCode();await env.CODES.put('code:'+c,JSON.stringify({created,exp,max,uses:0,usedAt:null,mode}));codes.push(c);}
        return json({ok:true,codes,exp,mode,max});
      }
      if(p==='/api/list'){
        if(!(await authed(req,env)))return json({ok:false,error:'未登录'},401);
        const l=await env.CODES.list({prefix:'code:',limit:200});const items=[];
        for(const k of l.keys){const v=await env.CODES.get(k.name);let o={};try{o=JSON.parse(v);}catch(e){}
          items.push({code:k.name.slice(5),created:(o.created||'').slice(0,16).replace('T',' '),exp:(o.exp||'').slice(0,10),uses:o.uses||0,max:o.max||1,mode:o.mode||(o.exp?'days':'perm')});}
        items.sort((a,b)=>a.code<b.code?-1:1);return json({ok:true,items});
      }
      if(p==='/api/activate'){
        const c=(u.searchParams.get('code')||'').trim().toUpperCase();
        if(!c)return json({ok:false,error:'缺少激活码'},400);
        const name='code:'+c,v=await env.CODES.get(name);
        if(!v)return json({ok:false,error:'激活码不存在'},404);
        const o=JSON.parse(v);
        if(o.exp&&Date.now()>Date.parse(o.exp))return json({ok:false,error:'激活码已过期'},410);
        if((o.uses||0)>=(o.max||1))return json({ok:false,error:'激活码已用完'},409);
        o.uses=(o.uses||0)+1;o.usedAt=new Date().toISOString();await env.CODES.put(name,JSON.stringify(o));
        return json({ok:true,product:'文凡 OS 企业版',exp:o.exp,remaining:(o.max||1)-o.uses,at:o.usedAt});
      }

      // ---------- 开发者注册 / 登录 ----------
      if(p==='/api/dev/register'){
        if(req.method!=='POST')return json({ok:false,error:'请用 POST'},405);
        const b=await readJson(req);const email=normEmail(b.email),nick=cleanNick(b.nick),password=String(b.password||'');
        if(!validEmail(email))return json({ok:false,error:'邮箱格式不正确'},400);
        if(!nick)return json({ok:false,error:'请填写昵称'},400);
        if(password.length<6||password.length>128)return json({ok:false,error:'口令长度需为 6-128 位'},400);
        if(await env.KV.get('os:dev:email:'+email))return json({ok:false,error:'该邮箱已注册'},409);
        const id='WFD-'+pick(8);const salt=bufToHex(crypto.getRandomValues(new Uint8Array(16)));const hash=await hashPw(password,salt);
        const now=new Date().toISOString();
        const d={id,email,nick,status:'pending',created:now,updated:now,salt,hash};
        await env.KV.put('os:dev:id:'+id,JSON.stringify(d));
        await env.KV.put('os:dev:email:'+email,id);
        return json({ok:true,id,status:'pending'},201);
      }
      if(p==='/api/dev/login'){
        if(req.method!=='POST')return json({ok:false,error:'请用 POST'},405);
        const b=await readJson(req);const email=normEmail(b.email),password=String(b.password||'');
        const ip=req.headers.get('cf-connecting-ip')||'na';const rlKey='os:rl:dev:'+ip;
        const rlv=await env.KV.get(rlKey);let rlo=rlv?JSON.parse(rlv):{n:0,until:0};
        if(rlo.until&&Date.now()<rlo.until)return json({ok:false,error:'尝试次数过多，请 10 分钟后再试'},429);
        const id=await env.KV.get('os:dev:email:'+email);const d=await getDev(env,id);
        let ok=false;
        if(d&&d.hash){const h=await hashPw(password,d.salt);ok=safeEq(h,d.hash);}
        if(!ok){rlo.n=(rlo.n||0)+1;if(rlo.n>=8){rlo.until=Date.now()+600000;rlo.n=0;}await env.KV.put(rlKey,JSON.stringify(rlo),{expirationTtl:3600});return json({ok:false,error:'邮箱或口令不正确'},401);}
        if(d.status==='disabled')return json({ok:false,error:'账号已停用，请联系管理员'},403);
        await env.KV.delete(rlKey);
        const t=pick(32),ttl=7*24*3600,exp=Date.now()+ttl*1000;
        await env.KV.put('os:devsess:'+t,JSON.stringify({id:d.id,exp}),{expirationTtl:ttl});
        return new Response(JSON.stringify({ok:true,id:d.id,status:d.status}),{status:200,headers:{'content-type':'application/json','set-cookie':'devsess='+t+'; HttpOnly; Path=/; Max-Age='+ttl+'; SameSite=Lax; Secure','cache-control':'no-store'}});
      }
      if(p==='/api/dev/logout'){
        if(req.method!=='POST')return json({ok:false,error:'请用 POST'},405);
        const t=cookie(req,'devsess');if(t)await env.KV.delete('os:devsess:'+t);
        return new Response(JSON.stringify({ok:true}),{headers:{'content-type':'application/json','set-cookie':'devsess=; HttpOnly; Path=/; Max-Age=0; SameSite=Lax; Secure','cache-control':'no-store'}});
      }
      if(p==='/api/dev/me'){
        const s=await devSession(req,env);if(s.err||!s.dev)return json({ok:false,error:s.err||'未登录'},s.err==='login'?401:403);
        return json({ok:true,developer:publicDev(s.dev)});
      }
      if(p==='/api/dev/lead'){
        // POST JSON for browsers/curl; GET ?email= for the bare-metal wfOS HTTP client.
        let email='';
        if(req.method==='POST'){const b=await readJson(req);email=normEmail(b.email);}
        else if(req.method==='GET'){email=normEmail(u.searchParams.get('email')||'');}
        else return json({ok:false,error:'请用 POST 或 GET'},405);
        if(!validEmail(email))return json({ok:false,error:'邮箱格式不正确'},400);
        const id='LEAD-'+pick(10),created=new Date().toISOString();
        await env.KV.put('os:lead:'+id,JSON.stringify({id,email,created}));
        return json({ok:true,id},201);
      }

      // ---------- 试用 / 测试版权限（wfOS 端真实调用） ----------
      if(p==='/api/trial'||p==='/api/beta/check'){
        const dev=String(u.searchParams.get('dev')||'').trim().toUpperCase();
        if(!dev)return json({ok:false,error:'missing_developer_id'},400);
        const d=await getDev(env,dev);
        if(!d)return json({ok:false,error:'not_registered'},403);
        if(d.status==='disabled')return json({ok:false,error:'developer_disabled'},403);
        if(d.status!=='active')return json({ok:false,error:'developer_pending'},403);
        if(p==='/api/trial'){
          const days=7,exp=new Date(Date.now()+days*86400000).toISOString();
          return json({ok:true,product:'wfOS 试用版',developer:d.id,nick:d.nick,days,exp});
        }
        return json({ok:true,product:'wfOS 测试版',developer:d.id,nick:d.nick,download:'/beta/download'});
      }

      // ---------- 管理后台：开发者审批 / 停用 / 删除 / 邮件线索 ----------
      if(p==='/api/admin/devs'){
        if(!(await authed(req,env)))return json({ok:false,error:'未登录'},401);
        const items=(await listKv(env,'os:dev:id:')).map(publicDev).sort((a,b)=>b.created<a.created?-1:1);
        return json({ok:true,items});
      }
      if(p==='/api/admin/dev/action'){
        if(!(await authed(req,env)))return json({ok:false,error:'未登录'},401);
        if(req.method!=='POST')return json({ok:false,error:'请用 POST'},405);
        const b=await readJson(req);const id=String(b.id||''),action=String(b.action||'');
        const d=await getDev(env,id);if(!d)return json({ok:false,error:'开发者不存在'},404);
        if(action==='approve'){d.status='active';}
        else if(action==='disable'){d.status='disabled';}
        else if(action==='delete'){
          await env.KV.delete('os:dev:id:'+id);await env.KV.delete('os:dev:email:'+d.email);
          const l=await env.KV.list({prefix:'os:devsess:'});
          for(const k of l.keys){const v=await env.KV.get(k.name);if(v&&v.includes('"'+id+'"'))await env.KV.delete(k.name);}
          return json({ok:true,deleted:id});
        } else return json({ok:false,error:'未知动作'},400);
        d.updated=new Date().toISOString();await env.KV.put('os:dev:id:'+id,JSON.stringify(d));
        return json({ok:true,developer:publicDev(d)});
      }
      if(p==='/api/admin/leads'){
        if(!(await authed(req,env)))return json({ok:false,error:'未登录'},401);
        const items=(await listKv(env,'os:lead:')).sort((a,b)=>b.created<a.created?-1:1);
        return json({ok:true,items});
      }

      // ---------- 测试版页面 / 下载 ----------
      if(p==='/beta'||p==='/beta/download'){
        const s=await devSession(req,env);
        if(s.err||!s.dev){if(p==='/beta/download')return json({ok:false,error:s.err||'forbidden'},403);return html(BETA_DENIED,403,{});}
        if(p==='/beta'){
          const info=await env.DOWNLOADS.head(BETA_KEY);
          const size=info?info.size:0;
          const body=`<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>测试版下载 · 文凡 OS</title><style>${STYLE}</style></head><body><div class="wrap"><div class="card">
<div class="nav"><a href="/">首页</a><a href="#" onclick="fetch('/api/dev/logout',{method:'POST'}).then(()=>location='/');return false">退出开发者账号</a></div>
<h1>测试版下载</h1><div class="sub">欢迎，${s.dev.nick}（${s.dev.id}）。你的开发者账号已通过审批。</div>
<div class="row"><a href="/beta/download"><button>下载测试版 ISO（${size} 字节）</button></a></div>
<div class="meta">测试版可能崩溃、黑屏或丢数据；出问题请把日志发给管理员。正式版请从 GitHub Releases 下载。</div>
</div></div></body></html>`;
          return html(body);
        }
        const obj=await env.DOWNLOADS.get(BETA_KEY);
        if(!obj)return json({ok:false,error:'beta_not_uploaded'},503);
        return new Response(obj.body,{status:200,headers:{'content-type':'application/octet-stream','content-length':String(obj.size),'content-disposition':'attachment; filename="wfos-2.1.x-dev.iso"','cache-control':'no-store','x-content-type-options':'nosniff'}});
      }

      return html(HOME_PAGE,404);
    }catch(e){
      return json({ok:false,error:'internal_error',detail:String(e&&e.message||e)},500);
    }
  }
};
