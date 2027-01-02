#!/usr/bin/env python3
"""wfOS 外部自动化通道（QEMU QMP）。

启动 QEMU 时加：-qmp tcp:127.0.0.1:4444,server=on,wait=off
然后可执行：
  python tools/wfos_auto.py --port 4444 shot out.png
  python tools/wfos_auto.py --port 4444 move 120 -30
  python tools/wfos_auto.py --port 4444 click 120 -30
  python tools/wfos_auto.py --port 4444 key enter
  python tools/wfos_auto.py --port 4444 type "HELLO-123"
  python tools/wfos_auto.py --port 4444 wheel up
截图走 QEMU 的 screendump，鼠标/键盘走 QEMU 输入事件注入（PS/2），不依赖客户机内安装任何代理。
滚轮使用 QMP input-send-event 的 btn wheel-up / wheel-down（QEMU 7.2 支持；HMP mouse_button 4/5 在该配置下不一定产生滚轮事件）。
"""
import argparse, json, socket, sys, time

class QMP:
    def __init__(self, host, port):
        self.s = socket.create_connection((host, port), timeout=10)
        self.f = self.s.makefile("rwb")
        self._read()  # greeting
        self.cmd("qmp_capabilities")
    def _read(self):
        while True:
            line = self.f.readline()
            if not line:
                raise RuntimeError("QMP connection closed")
            o = json.loads(line)
            if "event" in o:
                continue
            return o
    def send(self, o):
        self.f.write((json.dumps(o) + "\n").encode())
        self.f.flush()
    def cmd(self, execute, arguments=None):
        o = {"execute": execute}
        if arguments is not None:
            o["arguments"] = arguments
        self.send(o)
        r = self._read()
        if "error" in r:
            raise RuntimeError(str(r["error"]))
        return r.get("return")

KEYS = {"enter": "ret", "return": "ret", "esc": "esc", "space": "spc", "tab": "tab", "backspace": "backspace",
        "up": "up", "down": "down", "left": "left", "right": "right", "home": "home", "end": "end"}
KEYMAP = {"-": "minus", ".": "dot", "/": "slash", "@": "shift-2", "_": "shift-minus", ":": "shift-semicolon"}

def keynames(text):
    out = []
    for ch in text:
        if ch.isalpha():
            out.append(("shift-" if ch.isupper() else "") + ch.lower())
        elif ch.isdigit():
            out.append(ch)
        elif ch == " ":
            out.append("spc")
        elif ch in KEYMAP:
            out.append(KEYMAP[ch])
        else:
            raise SystemExit("不支持的字符: " + repr(ch))
    return out

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=4444)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("shot"); p.add_argument("path")
    p = sub.add_parser("move"); p.add_argument("dx", type=int); p.add_argument("dy", type=int)
    p = sub.add_parser("click"); p.add_argument("dx", type=int); p.add_argument("dy", type=int); p.add_argument("--button", default="left")
    p = sub.add_parser("key"); p.add_argument("name")
    p = sub.add_parser("type"); p.add_argument("text")
    p = sub.add_parser("wheel"); p.add_argument("dir", choices=["up", "down"]); p.add_argument("--count", type=int, default=1)
    p = sub.add_parser("raw"); p.add_argument("json")
    a = ap.parse_args()
    q = QMP(a.host, a.port)
    if a.cmd == "shot":
        q.cmd("screendump", {"filename": a.path})
    elif a.cmd in ("move", "click"):
        ev = [{"type": "rel", "data": {"axis": "x", "value": a.dx}},
              {"type": "rel", "data": {"axis": "y", "value": a.dy}}]
        q.cmd("input-send-event", {"events": ev})
        if a.cmd == "click":
            time.sleep(0.15)
            q.cmd("input-send-event", {"events": [{"type": "btn", "data": {"down": True, "button": a.button}}]})
            time.sleep(0.08)
            q.cmd("input-send-event", {"events": [{"type": "btn", "data": {"down": False, "button": a.button}}]})
    elif a.cmd == "key":
        name = KEYS.get(a.name.lower(), a.name.lower())
        q.cmd("send-key", {"keys": [{"type": "qcode", "data": name}]})
    elif a.cmd == "type":
        for k in keynames(a.text):
            q.cmd("send-key", {"keys": [{"type": "qcode", "data": k}]})
            time.sleep(0.03)
    elif a.cmd == "wheel":
        name = "wheel-up" if a.dir == "up" else "wheel-down"
        for _ in range(max(1, a.count)):
            q.cmd("input-send-event", {"events": [
                {"type": "btn", "data": {"down": True, "button": name}},
                {"type": "btn", "data": {"down": False, "button": name}},
            ]})
            time.sleep(0.06)
    elif a.cmd == "raw":
        print(json.dumps(q.cmd("human-monitor-command", {"command-line": a.json}), ensure_ascii=False))

if __name__ == "__main__":
    main()
