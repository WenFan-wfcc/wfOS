#!/usr/bin/env python3
# -*- coding: utf-8 -*-
# wfOS x64 无头测试台：QEMU + 串口日志 + 截屏 —— 版权所有 (c) 2026 WenFan_wfcc
import os, socket, subprocess, sys, time

MON = '/tmp/wf64mon.sock'
PPM = '/tmp/wf64shot.ppm'
LOG = '/tmp/wf64serial.log'


def run(iso, png, seconds=8.0, mem=256, extra=None):
    for p in (MON, PPM, LOG):
        if os.path.exists(p):
            os.remove(p)
    cmd = ['qemu-system-x86_64', '-m', str(mem), '-vga', 'std', '-boot', 'd',
           '-cdrom', iso, '-display', 'none', '-no-reboot',
           '-nic', 'user,model=e1000',
           '-serial', 'file:' + LOG, '-monitor', 'unix:%s,server=on,wait=off' % MON]
    if extra:
        cmd += extra
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
    time.sleep(seconds)
    alive = p.poll() is None
    shot = False
    try:
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.connect(MON)
        s.settimeout(3)
        time.sleep(0.3)
        s.recv(65536)
        s.sendall(('screendump %s\n' % PPM).encode())
        time.sleep(1.0)
        s.recv(65536)
        s.close()
        shot = os.path.exists(PPM)
    except OSError as e:
        print('监视器连接失败:', e)
    if alive:
        p.terminate()
    try:
        p.wait(5)
    except subprocess.TimeoutExpired:
        p.kill()
    if shot:
        from PIL import Image
        Image.open(PPM).save(png)
        print('截图 %s' % png)
    try:
        with open(LOG, 'rb') as f:
            txt = f.read().decode('utf-8', 'replace')
    except FileNotFoundError:
        txt = ''
    print('--- 串口日志 ---')
    print(txt)
    print('--- 结束（进程存活=%s）---' % alive)
    return txt


if __name__ == '__main__':
    iso = sys.argv[1] if len(sys.argv) > 1 else 'build/out/wfos-x64.iso'
    png = sys.argv[2] if len(sys.argv) > 2 else '/tmp/wf64.png'
    sec = float(sys.argv[3]) if len(sys.argv) > 3 else 8.0
    run(iso, png, sec)
