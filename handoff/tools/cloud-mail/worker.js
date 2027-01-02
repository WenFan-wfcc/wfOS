const FORWARD_TO = "p123183120@outlook.com";

function b64encode(bytes) {
  let s = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    s += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(s);
}

function b64decodeToBytes(str) {
  const bin = atob(str.replace(/\s+/g, ""));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function decodeBytes(bytes, charset) {
  try {
    return new TextDecoder(charset || "utf-8", { fatal: false }).decode(bytes);
  } catch (e) {
    return new TextDecoder("utf-8", { fatal: false }).decode(bytes);
  }
}

function decodeQP(s) {
  s = s.replace(/=\r?\n/g, "");
  const bytes = [];
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === "=" && i + 2 < s.length && /^[0-9A-Fa-f]{2}$/.test(s.slice(i + 1, i + 3))) {
      bytes.push(parseInt(s.slice(i + 1, i + 3), 16));
      i += 2;
    } else {
      bytes.push(s.charCodeAt(i) & 0xff);
    }
  }
  return decodeBytes(new Uint8Array(bytes), "utf-8");
}

function decodeTransfer(body, encoding, charset) {
  const enc = (encoding || "").toLowerCase().trim();
  if (enc === "base64") {
    try {
      const cleaned = body.replace(/[^A-Za-z0-9+/=]/g, "");
      return decodeBytes(b64decodeToBytes(cleaned), charset);
    } catch (e) {
      return body;
    }
  }
  if (enc === "quoted-printable") {
    return decodeQP(body);
  }
  return body;
}

function decodeEncodedWords(value) {
  if (!value) return "";
  return value.replace(/=\?([^?]+)\?([BbQq])\?([^?]*)\?=/g, (m, charset, enc, text) => {
    try {
      if (enc.toUpperCase() === "B") {
        return decodeBytes(b64decodeToBytes(text), charset);
      }
      const q = text.replace(/_/g, " ").replace(/=([0-9A-Fa-f]{2})/g, (x, h) => String.fromCharCode(parseInt(h, 16)));
      return decodeBytes(Uint8Array.from(q, (c) => c.charCodeAt(0)), charset);
    } catch (e) {
      return m;
    }
  });
}

function splitHeadBody(text) {
  const idx = text.search(/\r?\n\r?\n/);
  if (idx < 0) return [text, ""];
  const sep = text.slice(idx).match(/^\r?\n\r?\n/)[0];
  return [text.slice(0, idx), text.slice(idx + sep.length)];
}

function parseHeaders(head) {
  const lines = head.split(/\r?\n/);
  const out = {};
  let cur = null;
  for (const line of lines) {
    if (/^[ \t]/.test(line) && cur) {
      out[cur] += " " + line.trim();
    } else {
      const i = line.indexOf(":");
      if (i > 0) {
        cur = line.slice(0, i).trim().toLowerCase();
        out[cur] = line.slice(i + 1).trim();
      }
    }
  }
  const res = {};
  for (const k of Object.keys(out)) res[k] = decodeEncodedWords(out[k]);
  return res;
}

function parsePart(rawText, depth) {
  const [head, body] = splitHeadBody(rawText);
  const headers = parseHeaders(head);
  const ct = headers["content-type"] || "text/plain; charset=utf-8";
  const m = ct.match(/boundary="?([^";]+)"?/i);
  if (/^multipart\//i.test(ct) && m && depth < 5) {
    const boundary = m[1].trim();
    const marker = "--" + boundary;
    const chunks = ("\n" + body).split(marker);
    let text = "", html = "";
    for (const chunk of chunks) {
      let part = chunk;
      if (part.startsWith("--")) break;
      part = part.replace(/^\r?\n/, "");
      const r = parsePart(part, depth + 1);
      if (/^text\/plain/i.test(r.contentType) && !text) text = r.text;
      if (/^text\/html/i.test(r.contentType) && !html) html = r.text;
      if (!text && r.text && !/^text\/html/i.test(r.contentType)) text = r.text;
    }
    return { headers, contentType: ct, text, html };
  }
  const cs = (ct.match(/charset="?([^";\s]+)"?/i) || [])[1] || "utf-8";
  const decoded = decodeTransfer(body, headers["content-transfer-encoding"], cs);
  const isHtml = /^text\/html/i.test(ct);
  return { headers, contentType: ct, text: isHtml ? "" : decoded, html: isHtml ? decoded : "" };
}

function stripHtml(s) {
  return (s || "").replace(/<style[\s\S]*?<\/style>/gi, " ").replace(/<script[\s\S]*?<\/script>/gi, " ")
    .replace(/<br\s*\/?>/gi, "\n").replace(/<\/p>/gi, "\n").replace(/<[^>]+>/g, " ")
    .replace(/&nbsp;/g, " ").replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">")
    .replace(/[ \t]+/g, " ").replace(/\n\s*\n+/g, "\n").trim();
}

function parseMail(rawText) {
  const top = parsePart(rawText, 0);
  let text = top.text || "";
  let html = top.html || "";
  if (!text && html) text = stripHtml(html);
  // headers from top-level when non-multipart parsePart returns them
  return { headers: top.headers || {}, text, html };
}

function extractCodes(mail) {
  const hay = [mail.subject || "", mail.text || "", (mail.html || "").replace(/<[^>]+>/g, " ")].join("\n");
  const found = [];
  const seen = new Set();
  const re = /(?<![A-Za-z0-9])([0-9]{4,8})(?![A-Za-z0-9])/g;
  let m;
  while ((m = re.exec(hay)) !== null) {
    const v = m[1];
    if (/^(19|20)\d{2}$/.test(v)) continue;
    if (seen.has(v)) continue;
    seen.add(v);
    const start = Math.max(0, m.index - 40);
    const ctx = hay.slice(start, Math.min(hay.length, m.index + v.length + 40)).replace(/\s+/g, " ").trim();
    found.push({ code: v, context: ctx });
    if (found.length >= 20) break;
  }
  return found;
}

function esc(s) {
  return String(s == null ? "" : s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

async function listMails(env, limit) {
  const keys = [];
  let cursor;
  do {
    const r = await env.MAIL_KV.list({ prefix: "mail:", cursor, limit: 1000 });
    for (const k of r.keys) keys.push(k);
    cursor = r.list_complete ? null : r.cursor;
  } while (cursor && keys.length < 5000);
  keys.sort((a, b) => (a.name < b.name ? 1 : a.name > b.name ? -1 : 0));
  return keys.slice(0, limit).map((k) => ({ key: k.name, id: k.name.slice(5), ...(k.metadata || {}) }));
}

export default {
  async email(message, env, ctx) {
    const buf = await new Response(message.raw).arrayBuffer();
    const bytes = new Uint8Array(buf);
    const rawText = decodeBytes(bytes, "utf-8");
    const parsed = parseMail(rawText);
    const ts = Date.now();
    const id = `${ts}-${Math.random().toString(36).slice(2, 10)}`;
    const subject = decodeEncodedWords(message.headers.get("subject") || parsed.headers.subject || "");
    const meta = {
      from: message.from || parsed.headers.from || "",
      to: message.to || parsed.headers.to || "",
      subject,
      date: message.headers.get("date") || parsed.headers.date || "",
      ts,
      size: bytes.length,
      preview: (parsed.text || "").slice(0, 300),
    };
    const rec = {
      id, ...meta,
      headers: parsed.headers,
      text: parsed.text || "",
      html: parsed.html || "",
      raw_b64: b64encode(bytes),
    };
    await env.MAIL_KV.put(`mail:${id}`, JSON.stringify(rec), {
      metadata: meta,
      expirationTtl: 60 * 60 * 24 * 60,
    });
    await message.forward(FORWARD_TO);
  },

  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    const auth = request.headers.get("Authorization") || "";
    const token = auth.startsWith("Bearer ") ? auth.slice(7).trim() : (url.searchParams.get("token") || "");
    if (!env.MAIL_TOKEN || token !== env.MAIL_TOKEN) {
      return new Response("unauthorized\n", { status: 401, headers: { "content-type": "text/plain; charset=utf-8" } });
    }
    const path = url.pathname.replace(/\/+$/, "") || "/";

    if (path === "/api/mails") {
      const limit = Math.min(Math.max(parseInt(url.searchParams.get("limit") || "50", 10) || 50, 1), 200);
      const items = await listMails(env, limit);
      return Response.json({ ok: true, count: items.length, mails: items });
    }

    if (path === "/api/mail" || path === "/api/latest") {
      const id = url.searchParams.get("id");
      let key;
      if (path === "/api/mail" && id) {
        key = id.startsWith("mail:") ? id : `mail:${id}`;
      } else {
        const keys = await env.MAIL_KV.list({ prefix: "mail:", limit: 1000 });
        keys.keys.sort((a, b) => (a.name < b.name ? 1 : a.name > b.name ? -1 : 0));
        const to = (url.searchParams.get("to") || "").toLowerCase();
        const pick = keys.keys.find((k) => !to || ((k.metadata && k.metadata.to) || "").toLowerCase().includes(to));
        if (!pick) return Response.json({ ok: false, error: "no mail" }, { status: 404 });
        key = pick.name;
      }
      const raw = await env.MAIL_KV.get(key);
      if (!raw) return Response.json({ ok: false, error: "not found" }, { status: 404 });
      return new Response(raw, { headers: { "content-type": "application/json; charset=utf-8" } });
    }

    if (path === "/api/code") {
      const limit = Math.min(Math.max(parseInt(url.searchParams.get("limit") || "10", 10) || 10, 1), 50);
      const items = await listMails(env, limit);
      const results = [];
      for (const it of items) {
        const raw = await env.MAIL_KV.get(it.key);
        if (!raw) continue;
        let rec;
        try { rec = JSON.parse(raw); } catch (e) { continue; }
        const codes = extractCodes(rec);
        if (codes.length) {
          results.push({ id: rec.id, from: rec.from, to: rec.to, subject: rec.subject, date: rec.date, ts: rec.ts, codes });
        }
      }
      return Response.json({ ok: true, count: results.length, results });
    }

    if (path === "/" || path === "/inbox") {
      const limit = Math.min(Math.max(parseInt(url.searchParams.get("limit") || "30", 10) || 30, 1), 100);
      const items = await listMails(env, limit);
      const blocks = [];
      for (const it of items) {
        const raw = await env.MAIL_KV.get(it.key);
        if (!raw) continue;
        let rec;
        try { rec = JSON.parse(raw); } catch (e) { continue; }
        const codes = extractCodes(rec).map((c) => esc(c.code)).join(", ");
        blocks.push(`<article><h3>${esc(rec.subject || "(无主题)")}</h3>
<div class="meta">From: ${esc(rec.from)} · To: ${esc(rec.to)} · ${esc(rec.date || new Date(rec.ts).toISOString())} · id=${esc(rec.id)}</div>
${codes ? `<div class="codes">验证码候选: <b>${codes}</b></div>` : ""}
<pre>${esc((rec.text || "").slice(0, 4000))}</pre></article>`);
      }
      const qs = url.searchParams.get("token") ? `?token=${encodeURIComponent(url.searchParams.get("token"))}` : "";
      const html = `<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>wfcc@mcwfcc.win 收件箱</title>
<style>body{font-family:system-ui,sans-serif;max-width:900px;margin:20px auto;padding:0 14px;color:#111}article{border:1px solid #ddd;border-radius:8px;padding:12px;margin:12px 0}.meta{color:#666;font-size:12px}.codes{color:#b00;margin:6px 0}pre{white-space:pre-wrap;word-break:break-all;background:#f7f7f7;padding:10px;border-radius:6px}</style>
</head><body><h1>wfcc@mcwfcc.win 收件箱</h1><p>显示最近 ${items.length} 封邮件（保留 60 天）。<a href="/${qs}">刷新</a> · <a href="/api/code${qs}">验证码 JSON</a> · <a href="/api/mails${qs}">邮件列表 JSON</a></p>${blocks.join("\n") || "<p>暂无邮件</p>"}</body></html>`;
      return new Response(html, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" } });
    }

    return new Response("not found\n", { status: 404, headers: { "content-type": "text/plain; charset=utf-8" } });
  },
};
