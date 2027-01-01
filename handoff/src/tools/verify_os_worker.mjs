// End-to-end verification for os.mcwfcc.win. Requires WFOS_ADMIN_PW (admin password).
// Usage: WFOS_ADMIN_PW=... node tools/verify_os_worker.mjs
const BASE = process.env.WFOS_OS_BASE || 'https://os.mcwfcc.win';
const adminPw = process.env.WFOS_ADMIN_PW;
if (!adminPw) throw new Error('WFOS_ADMIN_PW required');
class Client {
  constructor() { this.c = new Map(); }
  header() { return [...this.c.entries()].map(([k, v]) => `${k}=${v}`).join('; '); }
  absorb(res) { for (const s of res.headers.getSetCookie()) { const kv = s.split(';')[0]; const i = kv.indexOf('='); if (i > 0) this.c.set(kv.slice(0, i), kv.slice(i + 1)); } }
  async req(path, opts = {}) {
    const headers = { 'user-agent': 'wfos-verify' };
    if (this.c.size) headers.cookie = this.header();
    if (opts.body !== undefined) headers['content-type'] = 'application/json';
    const res = await fetch(BASE + path, { method: opts.method || 'GET', headers, body: opts.body === undefined ? undefined : JSON.stringify(opts.body), redirect: 'manual', signal: AbortSignal.timeout(60000) });
    this.absorb(res);
    const buf = Buffer.from(await res.arrayBuffer());
    return { status: res.status, headers: res.headers, buf, text: () => buf.toString('utf8'), json: () => JSON.parse(buf.toString('utf8')) };
  }
}
function check(name, cond, detail) { console.log((cond ? 'PASS ' : 'FAIL ') + name + (detail ? '  ' + detail : '')); if (!cond) process.exitCode = 1; }
// Cloudflare KV list is eventually consistent; poll briefly for list-based checks.
async function pollList(client, path, pred, tries = 15) {
  let last;
  for (let i = 0; i < tries; i++) {
    const r = await client.req(path);
    last = r;
    if (r.status === 200 && pred(r.json())) return r;
    await new Promise((res) => setTimeout(res, 2000));
  }
  return last;
}
const anon = new Client();
let r = await anon.req('/');
check('GET / = 200 首页', r.status === 200 && r.text().includes('文凡 OS 云端后台'), 'status ' + r.status);
r = await anon.req('/admin');
check('GET /admin 未登录跳登录', r.status === 302 && (r.headers.get('location') || '').startsWith('/login'), `status ${r.status} -> ${r.headers.get('location')}`);
r = await anon.req('/beta/download');
check('非开发者下载测试版 403', r.status === 403, 'status ' + r.status);

const stamp = Date.now().toString(36);
const email = `verify-${stamp}@example.com`;
const password = 'VerifyPass-123';
r = await anon.req('/api/dev/register', { method: 'POST', body: { email, nick: '验证账号', password } });
const reg = r.json();
check('注册能建账号', r.status === 201 && reg.ok && /^WFD-[A-Z2-9]{8}$/.test(reg.id), JSON.stringify(reg));
const devId = reg.id;

const admin = new Client();
r = await admin.req('/api/login', { method: 'POST', body: { user: 'admin', pw: adminPw } });
check('管理员登录', r.status === 200 && r.json().ok, 'status ' + r.status);
r = await pollList(admin, '/api/admin/devs', (j) => j.items.some((x) => x.id === devId && x.status === 'pending'));
check('后台能看到待审批开发者', r.status === 200 && r.json().items.some((x) => x.id === devId && x.status === 'pending'));

const dev = new Client();
r = await dev.req('/api/dev/login', { method: 'POST', body: { email, password } });
check('待审批开发者可登录但不可下载', r.status === 200 && r.json().status === 'pending', 'status ' + r.status);
r = await dev.req('/beta');
check('待审批访问测试版页 403', r.status === 403, 'status ' + r.status);
r = await dev.req('/beta/download');
check('待审批下载测试版 403', r.status === 403, 'status ' + r.status);
r = await anon.req('/api/trial?dev=' + devId);
check('待审批试用校验 403', r.status === 403, 'status ' + r.status);

r = await admin.req('/api/admin/dev/action', { method: 'POST', body: { id: devId, action: 'approve' } });
check('后台审批通过', r.status === 200 && r.json().developer.status === 'active', JSON.stringify(r.json()));
r = await dev.req('/beta');
check('登录且已审批开发者可看测试版页', r.status === 200 && r.text().includes('测试版下载'), 'status ' + r.status);
r = await dev.req('/beta/download');
check('登录后能下测试版', r.status === 200 && r.buf.length > 100000, `status ${r.status} bytes ${r.buf.length}`);
r = await anon.req('/api/trial?dev=' + devId);
check('active 开发者试用校验通过', r.status === 200 && r.json().ok && r.json().days === 7, r.text().slice(0, 160));
r = await anon.req('/api/beta/check?dev=' + devId);
check('active 开发者测试版校验通过', r.status === 200 && r.json().ok, r.text().slice(0, 160));
r = await anon.req('/api/trial?dev=WFD-NOTEXIST');
check('未注册开发者 ID 试用 403', r.status === 403, 'status ' + r.status);

r = await admin.req('/api/admin/dev/action', { method: 'POST', body: { id: devId, action: 'disable' } });
check('后台停用', r.status === 200 && r.json().developer.status === 'disabled');
r = await dev.req('/beta');
check('停用后测试版页 403', r.status === 403, 'status ' + r.status);
r = await dev.req('/beta/download');
check('停用后下载 403', r.status === 403, 'status ' + r.status);
r = await admin.req('/api/admin/dev/action', { method: 'POST', body: { id: devId, action: 'delete' } });
check('后台删除', r.status === 200 && r.json().ok);
r = await pollList(admin, '/api/admin/devs', (j) => !j.items.some((x) => x.id === devId));
check('删除后列表不再存在', r.status === 200 && !r.json().items.some((x) => x.id === devId));
r = await anon.req('/api/trial?dev=' + devId);
check('删除后校验 403', r.status === 403, 'status ' + r.status);

const leadEmail = `lead-${stamp}@example.com`;
r = await anon.req('/api/dev/lead', { method: 'POST', body: { email: leadEmail } });
const lead = r.json();
check('wfOS 邮件线索上报', r.status === 201 && lead.ok, JSON.stringify(lead));
r = await pollList(admin, '/api/admin/leads', (j) => j.items.some((x) => x.email === leadEmail));
check('后台能看邮件线索', r.status === 200 && r.json().items.some((x) => x.email === leadEmail));
console.log(process.exitCode ? 'RESULT FAIL' : 'RESULT PASS');
