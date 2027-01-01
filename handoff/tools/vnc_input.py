#!/usr/bin/env python3
"""wfOS 图形输入自动化：VNC RFB 绝对坐标指针/键盘注入 + 截屏。
QEMU 用 -vnc 127.0.0.1:1；VMware 用 RemoteDisplay.vnc.enabled/port/password。
"""
import socket, struct, sys, time
from PIL import Image
try:
    from cryptography.hazmat.decrepit.ciphers.algorithms import TripleDES
    from cryptography.hazmat.primitives.ciphers import Cipher, modes
except Exception:
    TripleDES = None

def recvall(s, n):
    b = b''
    while len(b) < n:
        c = s.recv(n - len(b))
        if not c:
            raise EOFError('vnc closed')
        b += c
    return b

def revbits(b):
    return int('{:08b}'.format(b)[::-1], 2)

class VNC:
    def __init__(self, host='127.0.0.1', port=5901, password=None, timeout=15):
        self.s = socket.create_connection((host, port), timeout=timeout)
        self.s.settimeout(timeout)
        recvall(self.s, 12)
        self.s.sendall(b'RFB 003.008\n')
        n = recvall(self.s, 1)[0]
        types = recvall(self.s, n)
        if 2 in types and password is not None:
            self.s.sendall(bytes([2]))
            chal = recvall(self.s, 16)
            key = password.encode()[:8].ljust(8, b'\0')
            key = bytes(revbits(x) for x in key)
            enc = Cipher(TripleDES(key), modes.ECB()).encryptor()
            self.s.sendall(enc.update(chal) + enc.finalize())
            res = struct.unpack('>I', recvall(self.s, 4))[0]
            if res != 0:
                raise RuntimeError('VNC auth failed')
        elif 1 in types:
            self.s.sendall(bytes([1]))
            recvall(self.s, 4)
        else:
            raise RuntimeError('no supported VNC security type: %r' % (types,))
        self.s.sendall(bytes([1]))
        self.w, self.h = struct.unpack('>HH', recvall(self.s, 4))
        pf = recvall(self.s, 16)
        (self.bpp, self.depth, self.bigend, self.truecol, self.rmax, self.gmax, self.bmax,
         self.rsh, self.gsh, self.bsh) = struct.unpack('>BBBBHHHBBB', pf[:13])
        nl = struct.unpack('>I', recvall(self.s, 4))[0]
        self.name = recvall(self.s, nl)
        self.mask = 0
    def pointer(self, x, y, mask=None):
        if mask is None: mask = self.mask
        self.mask = mask
        self.s.sendall(struct.pack('>BBHH', 5, mask, max(0, min(65535, int(x))), max(0, min(65535, int(y)))))
    def move(self, x, y, delay=0.15):
        self.pointer(x, y, 0); time.sleep(delay)
    def click(self, x, y, button=1, delay=0.15):
        self.pointer(x, y, 0); time.sleep(0.06)
        self.pointer(x, y, button); time.sleep(0.10)
        self.pointer(x, y, 0); time.sleep(delay)
    def click_here(self, button=1, delay=0.15):
        # 用当前掩码位置再点一次（调用方需先 move）
        self.pointer(0, 0, 0)
    def drag(self, x0, y0, x1, y1, steps=12, button=1, delay=0.03):
        self.pointer(x0, y0, 0); time.sleep(0.10)
        self.pointer(x0, y0, button); time.sleep(0.12)
        for i in range(1, steps + 1):
            x = x0 + (x1 - x0) * i // steps
            y = y0 + (y1 - y0) * i // steps
            self.pointer(x, y, button); time.sleep(delay)
        time.sleep(0.20)
        self.pointer(x1, y1, 0); time.sleep(0.25)
    def wheel(self, x, y, down=True, clicks=3, delay=0.12):
        b = 5 if down else 4
        self.pointer(x, y, 0); time.sleep(0.08)
        for _ in range(clicks):
            self.pointer(x, y, b); time.sleep(0.06)
            self.pointer(x, y, 0); time.sleep(delay)
    def key(self, keysym, down=True):
        self.s.sendall(struct.pack('>BBHI', 4, 1 if down else 0, 0, keysym & 0xffffffff))
    def keypress(self, keysym, delay=0.08):
        self.key(keysym, True); time.sleep(0.06); self.key(keysym, False); time.sleep(delay)
    def combo(self, keys, delay=0.15):
        for k in keys: self.key(k, True); time.sleep(0.03)
        for k in reversed(keys): self.key(k, False); time.sleep(0.03)
        time.sleep(delay)
    def type_text(self, text, delay=0.05):
        for ch in text:
            o = ord(ch)
            if ch == ' ': ks = 0x20
            elif ch == '\n': ks = 0xff0d
            else: ks = o
            # 大写/符号需要 Shift
            need_shift = ch.isupper()
            if need_shift:
                self.key(0xffe1, True); time.sleep(0.02)
            self.keypress(ks, delay)
            if need_shift:
                self.key(0xffe1, False)
    def shot(self, path):
        # 请求整帧并合成成一个 Image
        self.s.sendall(struct.pack('>BBHHHH', 3, 0, 0, 0, self.w, self.h))
        img = Image.new('RGB', (self.w, self.h))
        px = img.load()
        sb = self.bpp // 8
        while True:
            mtype = recvall(self.s, 1)[0]
            if mtype == 0:
                recvall(self.s, 1)
                nrect = struct.unpack('>H', recvall(self.s, 2))[0]
                for _ in range(nrect):
                    rx, ry, rw, rh, enc = struct.unpack('>HHHHi', recvall(self.s, 12))
                    if enc != 0:
                        if enc == -223:
                            continue
                        raise RuntimeError('unsupported encoding %d' % enc)
                    data = recvall(self.s, rw * rh * sb)
                    for yy in range(rh):
                        off = yy * rw * sb
                        for xx in range(rw):
                            if sb == 4:
                                v = struct.unpack_from('<I' if not self.bigend else '>I', data, off + xx * sb)[0]
                            elif sb == 2:
                                v = struct.unpack_from('<H' if not self.bigend else '>H', data, off + xx * sb)[0]
                            else:
                                v = data[off + xx * sb]
                            r = (v >> self.rsh) & self.rmax; g = (v >> self.gsh) & self.gmax; b = (v >> self.bsh) & self.bmax
                            px[rx + xx, ry + yy] = (r * 255 // max(self.rmax, 1), g * 255 // max(self.gmax, 1), b * 255 // max(self.bmax, 1))
                break
            elif mtype == 1:
                recvall(self.s, 1); ncol = struct.unpack('>H', recvall(self.s, 2))[0]; recvall(self.s, ncol * 6)
            elif mtype == 2:
                break
            elif mtype == 3:
                recvall(self.s, 3); nint = struct.unpack('>I', recvall(self.s, 4))[0]; recvall(self.s, nint * 4)
            else:
                raise RuntimeError('unexpected server message %d' % mtype)
        img.save(path)
        return img
    def close(self):
        try: self.s.close()
        except Exception: pass

KEYS = {'enter': 0xff0d, 'esc': 0xff1b, 'tab': 0xff09, 'backspace': 0xff08,
        'left': 0xff51, 'up': 0xff52, 'right': 0xff53, 'down': 0xff54,
        'home': 0xff50, 'end': 0xff57, 'ctrl': 0xffe3, 'alt': 0xffe9, 'shift': 0xffe1, 'win': 0xffeb}

if __name__ == '__main__':
    # 简单 CLI: host port [password] shot file | move x y | click x y | key name | combo ctrl,alt,w
    if len(sys.argv) < 4:
        print('usage: vnc_input.py HOST PORT PASSWORD|- CMD ...'); sys.exit(2)
    host, port, pw = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    v = VNC(host, port, None if pw == '-' else pw)
    print('CONNECTED', v.w, v.h, v.name)
    args = sys.argv[4:]
    if not args: sys.exit(0)
    c = args[0]
    if c == 'shot': v.shot(args[1])
    elif c == 'move': v.move(int(args[1]), int(args[2]))
    elif c == 'click': v.click(int(args[1]), int(args[2]))
    elif c == 'key': v.keypress(KEYS.get(args[1], ord(args[1]) if len(args[1]) == 1 else 0))
    elif c == 'combo': v.combo([KEYS.get(x, ord(x) if len(x) == 1 else 0) for x in args[1].split(',')])
    elif c == 'type': v.type_text(args[1])
    elif c == 'drag': v.drag(int(args[1]), int(args[2]), int(args[3]), int(args[4]))
    v.close()
