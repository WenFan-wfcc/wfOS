#!/usr/bin/env python3
"""Read wfcc@mcwfcc.win mail stored by the Cloudflare Email Worker (wfcc-mail).

Config (600): /root/mail/config.json  (worker_url, worker_token, ...)
Never prints the token. Uses only the Python standard library.
"""
import argparse
import base64
import email
import html
import json
import os
import re
import sys
import urllib.error
import urllib.request
from email import policy

CFG_PATH = os.environ.get("WFCC_MAIL_CONFIG", "/root/mail/config.json")
INBOX_DIR = "/root/mail/inbox"


def load_cfg():
    with open(CFG_PATH, "r") as f:
        cfg = json.load(f)
    if not cfg.get("worker_url") or not cfg.get("worker_token"):
        raise SystemExit("missing worker_url/worker_token in " + CFG_PATH)
    return cfg


def api_get(cfg, path, timeout=30):
    url = cfg["worker_url"].rstrip("/") + path
    req = urllib.request.Request(url, headers={
        "Authorization": "Bearer " + cfg["worker_token"],
        "User-Agent": "Mozilla/5.0 (X11; Linux x86_64) wfOS-mail-reader/1.0",
        "Accept": "application/json",
    })
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return json.loads(r.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        raise SystemExit(f"worker API HTTP {e.code}: {e.read(200).decode('utf-8', 'replace')}")
    except Exception as e:
        raise SystemExit(f"worker API error: {e}")


def html_to_text(s):
    if not s:
        return ""
    s = re.sub(r"(?is)<(script|style)[^>]*>.*?</\1>", " ", s)
    s = re.sub(r"(?i)<br\s*/?>", "\n", s)
    s = re.sub(r"(?i)</(p|div|tr|li|h[1-6])>", "\n", s)
    s = re.sub(r"<[^>]+>", " ", s)
    s = html.unescape(s)
    s = re.sub(r"[ \t]+", " ", s)
    s = re.sub(r"\n\s*\n+", "\n", s)
    return s.strip()


def decode_record(rec):
    raw = base64.b64decode(rec.get("raw_b64", "") or "")
    msg = email.message_from_bytes(raw, policy=policy.default)
    text = ""
    html_body = ""
    if msg.is_multipart():
        for part in msg.walk():
            ct = part.get_content_type()
            if part.get_content_disposition() == "attachment":
                continue
            try:
                content = part.get_content()
            except Exception:
                payload = part.get_payload(decode=True) or b""
                content = payload.decode(part.get_content_charset() or "utf-8", "replace")
            if ct == "text/plain" and not text:
                text = content
            elif ct == "text/html" and not html_body:
                html_body = content
    else:
        try:
            text = msg.get_content()
        except Exception:
            payload = msg.get_payload(decode=True) or b""
            text = payload.decode(msg.get_content_charset() or "utf-8", "replace")
    if not text and html_body:
        text = html_to_text(html_body)
    return {
        "id": rec.get("id"),
        "from": rec.get("from") or str(msg.get("from") or ""),
        "to": rec.get("to") or str(msg.get("to") or ""),
        "subject": rec.get("subject") or str(msg.get("subject") or ""),
        "date": rec.get("date") or str(msg.get("date") or ""),
        "ts": rec.get("ts"),
        "text": text,
        "html": html_body,
        "headers": dict(msg.items()),
        "eml": raw,
    }


def extract_codes(text):
    found = []
    seen = set()
    hay = text or ""
    for m in re.finditer(r"(?<![A-Za-z0-9])([0-9]{4,8})(?![A-Za-z0-9])", hay):
        v = m.group(1)
        if re.fullmatch(r"(19|20)\d{2}", v):
            continue
        if v in seen:
            continue
        seen.add(v)
        ctx = re.sub(r"\s+", " ", hay[max(0, m.start() - 40): m.end() + 40]).strip()
        found.append({"code": v, "context": ctx})
        if len(found) >= 20:
            break
    return found


def newest_mails(cfg, limit=10, to_filter=None):
    data = api_get(cfg, f"/api/mails?limit={max(limit, 50)}")
    items = data.get("mails", [])
    if to_filter:
        tf = to_filter.lower()
        items = [it for it in items if tf in (it.get("to") or "").lower()]
    return items[:limit]


def print_mail(m, max_text=4000):
    print(f"ID: {m['id']}")
    print(f"From: {m['from']}")
    print(f"To: {m['to']}")
    print(f"Subject: {m['subject']}")
    print(f"Date: {m['date']}")
    codes = extract_codes((m.get("subject") or "") + "\n" + (m.get("text") or ""))
    if codes:
        print("Codes: " + ", ".join(c["code"] for c in codes))
    print("----")
    print((m.get("text") or "").strip()[:max_text])


def save_eml(m, directory=INBOX_DIR):
    os.makedirs(directory, mode=0o700, exist_ok=True)
    safe_id = re.sub(r"[^A-Za-z0-9._-]", "_", m["id"] or "mail")
    path = os.path.join(directory, safe_id + ".eml")
    with open(path, "wb") as f:
        f.write(m["eml"])
    os.chmod(path, 0o600)
    return path


def main():
    ap = argparse.ArgumentParser(description="Read mail for wfcc@mcwfcc.win (Cloudflare Email Worker + KV)")
    g = ap.add_mutually_exclusive_group()
    g.add_argument("--list", action="store_true", help="list recent mail summaries")
    g.add_argument("--latest", action="store_true", help="show latest mail")
    g.add_argument("--id", help="show a specific mail id/key")
    g.add_argument("--code", action="store_true", help="extract verification codes from recent mail")
    g.add_argument("--json", action="store_true", help="print raw JSON (with --list/--latest/--code/--id)")
    ap.add_argument("--to", default="", help="filter by recipient substring (e.g. wfcc)")
    ap.add_argument("--limit", type=int, default=5, help="number of mails/codes to inspect (default 5)")
    ap.add_argument("--save", action="store_true", help="save the displayed mail .eml to /root/mail/inbox/ (600)")
    args = ap.parse_args()
    cfg = load_cfg()

    if args.list:
        data = api_get(cfg, f"/api/mails?limit={max(args.limit, 1)}")
        items = data.get("mails", [])
        if args.to:
            items = [it for it in items if args.to.lower() in (it.get("to") or "").lower()]
        if args.json:
            print(json.dumps(items, ensure_ascii=False, indent=2))
            return
        if not items:
            print("(no mail)")
            return
        for it in items[:args.limit]:
            print(f"{it.get('id')}  {it.get('date','')}  from={it.get('from','')}  to={it.get('to','')}  subject={it.get('subject','')}")
        return

    if args.code:
        items = newest_mails(cfg, limit=args.limit, to_filter=args.to or None)
        results = []
        for it in items:
            raw = api_get(cfg, "/api/mail?id=" + urllib.parse.quote(it["id"]))
            m = decode_record(raw)
            codes = extract_codes((m.get("subject") or "") + "\n" + (m.get("text") or ""))
            if codes:
                results.append({"id": m["id"], "from": m["from"], "to": m["to"], "subject": m["subject"],
                                "date": m["date"], "codes": codes})
        if args.json:
            print(json.dumps(results, ensure_ascii=False, indent=2))
            return
        if not results:
            print("(no verification codes found in the latest mail)")
            return
        for r in results:
            print(f"{r['date']} | {r['from']} | {r['subject']}")
            for c in r["codes"]:
                print(f"  code={c['code']}  ctx={c['context'][:100]}")
        return

    if args.id:
        raw = api_get(cfg, "/api/mail?id=" + urllib.parse.quote(args.id))
        m = decode_record(raw)
        if args.json:
            out = {k: v for k, v in m.items() if k != "eml"}
            out["codes"] = extract_codes((m.get("subject") or "") + "\n" + (m.get("text") or ""))
            print(json.dumps(out, ensure_ascii=False, indent=2))
        else:
            print_mail(m)
        if args.save:
            print("saved:", save_eml(m))
        return

    # default / --latest
    if args.to or args.limit:
        items = newest_mails(cfg, limit=max(args.limit, 1), to_filter=args.to or None)
        if not items:
            print("(no mail)")
            return
        target = items[0]
        raw = api_get(cfg, "/api/mail?id=" + urllib.parse.quote(target["id"]))
    else:
        raw = api_get(cfg, "/api/latest" + (("?to=" + urllib.parse.quote(args.to)) if args.to else ""))
    m = decode_record(raw)
    if args.json:
        out = {k: v for k, v in m.items() if k != "eml"}
        out["codes"] = extract_codes((m.get("subject") or "") + "\n" + (m.get("text") or ""))
        print(json.dumps(out, ensure_ascii=False, indent=2))
    else:
        print_mail(m)
    if args.save:
        print("saved:", save_eml(m))


if __name__ == "__main__":
    import urllib.parse  # noqa: E402  (used above)
    main()
