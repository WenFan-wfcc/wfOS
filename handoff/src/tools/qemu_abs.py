#!/usr/bin/env python3
"""QEMU gdbstub 绝对坐标注入：写入客户机 0x30000 邮箱（逻辑坐标 + 按钮位）。
需要 QEMU 启动参数 -gdb tcp::1235。用法：
  python tools/qemu_abs.py --port 1235 move 56 56
  python tools/qemu_abs.py --port 1235 down 56 56
  python tools/qemu_abs.py --port 1235 up 56 56
  python tools/qemu_abs.py --port 1235 right 56 56
"""
import argparse, socket, struct, time

def checksum(p):
    return sum(p) & 0xff

class GDB:
    def __init__(self, host, port, timeout=8):
        self.s = socket.create_connection((host, port), timeout=timeout)
        self.s.settimeout(0.15)
        try: self.s.recv(4096)
        except Exception: pass
        self.s.settimeout(timeout)
    def send(self, pkt):
        b = b'$' + pkt.encode() + b'#' + ('%02x' % checksum(pkt.encode())).encode()
        self.s.sendall(b)
        try:
            r = self.s.recv(4096)
        except Exception:
            r = b''
        return r
    def write_u32(self, addr, val):
        data = struct.pack('<I', val & 0xffffffff).hex()
        self.send('M%x,4:%s' % (addr, data))
    def inject(self, x, y, btn):
        self.write_u32(0x30004, int(x)); self.write_u32(0x30008, int(y)); self.write_u32(0x3000c, int(btn)); self.write_u32(0x30000, 1)
        try:
            self.s.sendall(b'$c#63')
            time.sleep(0.02)
        except Exception: pass
    def close(self):
        try: self.s.close()
        except Exception: pass

if __name__ == '__main__':
    ap = argparse.ArgumentParser(); ap.add_argument('--port', type=int, default=1235); ap.add_argument('action'); ap.add_argument('x', type=int); ap.add_argument('y', type=int)
    a = ap.parse_args(); btn = {'move': 0, 'down': 1, 'up': 0, 'right': 2, 'rightup': 0}.get(a.action, 0)
    g = GDB('127.0.0.1', a.port); g.inject(a.x, a.y, btn); time.sleep(0.04); g.close()
