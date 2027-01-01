// Deploy server/os-worker/worker.mjs to Cloudflare Worker "os" via the v4 API.
// Environment required:
//   CF_API_TOKEN   Cloudflare API token (never commit it)
//   CF_ACCOUNT_ID  Cloudflare account id
// Optional:
//   CF_WORKER_NAME (default: os)
//   CODES_KV_ID, PAN_KV_ID, DOWNLOADS_BUCKET (defaults to the production ids/names)
// The script preserves existing ADMIN_USER/ADMIN_KEY plain-text bindings by reading
// them from the Worker settings in memory; they are never written to disk or printed.
import fs from 'node:fs';
import process from 'node:process';

const token = process.env.CF_API_TOKEN;
const account = process.env.CF_ACCOUNT_ID;
if (!token || !account) throw new Error('CF_API_TOKEN and CF_ACCOUNT_ID are required');
const name = process.env.CF_WORKER_NAME || 'os';
const codesKv = process.env.CODES_KV_ID || '4153094e08e248d7b4fd2d9a82fbf42d';
const panKv = process.env.PAN_KV_ID || '121757ad9585426ba36dd39d883db8aa';
const bucket = process.env.DOWNLOADS_BUCKET || 'xiazai-downloads';
const scriptPath = new URL('../server/os-worker/worker.mjs', import.meta.url);
const api = `https://api.cloudflare.com/client/v4/accounts/${account}/workers/scripts/${name}`;
const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' };

async function getJson(url) {
  const res = await fetch(url, { headers, signal: AbortSignal.timeout(30000) });
  const j = await res.json();
  if (!res.ok || !j.success) throw new Error(`GET ${url} -> ${res.status} ${JSON.stringify(j.errors || j).slice(0, 300)}`);
  return j;
}

// Keep existing plain-text admin credentials and existing KV binding ids.
const settingsUrl = `${api}/settings`;
const settings = await getJson(settingsUrl);
const binding = (n) => settings.result.bindings.find((b) => b.name === n);
const adminUser = binding('ADMIN_USER');
const adminKey = binding('ADMIN_KEY');
if (!adminUser || !adminKey) throw new Error('existing ADMIN_USER / ADMIN_KEY bindings are required');
const bindings = [
  { type: 'plain_text', name: 'ADMIN_USER', text: adminUser.text },
  { type: 'plain_text', name: 'ADMIN_KEY', text: adminKey.text },
  { type: 'kv_namespace', name: 'CODES', namespace_id: codesKv },
  { type: 'kv_namespace', name: 'KV', namespace_id: panKv },
  { type: 'r2_bucket', name: 'DOWNLOADS', bucket_name: bucket },
];
const metadata = { main_module: 'worker.mjs', compatibility_date: '2027-01-01', bindings };
const form = new FormData();
form.append('metadata', new Blob([JSON.stringify(metadata)], { type: 'application/json' }), 'metadata');
form.append('worker.mjs', new Blob([fs.readFileSync(scriptPath)], { type: 'application/javascript+module' }), 'worker.mjs');
const res = await fetch(api, { method: 'PUT', headers: { Authorization: `Bearer ${token}` }, body: form, signal: AbortSignal.timeout(120000) });
const text = await res.text();
let j; try { j = JSON.parse(text); } catch { j = null; }
if (!res.ok || !j || !j.success) {
  console.error('UPLOAD_FAILED', res.status, text.slice(0, 500));
  process.exit(1);
}
console.log('UPLOADED', name, 'script:', j.result.id, 'etag:', j.result.etag);
console.log('BINDINGS', bindings.map((b) => b.type + ':' + b.name).join(', '));
