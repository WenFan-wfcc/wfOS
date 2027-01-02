// wfOS x64 · 命令行模块（CMD / PowerShell / bash / zsh 语法兼容层）· WenFan_wfcc
pub const N: usize = 4;
const MAXL: usize = 12;
const WID: usize = 60;

static mut INS: [bool; N] = [false; N];
static mut CUR: u8 = 0;
static mut LB: [[u8; WID]; MAXL] = [[0; WID]; MAXL];
static mut LL: [usize; MAXL] = [0; MAXL];
static mut LC: usize = 0;
static mut IB: [u8; 46] = [0; 46];
static mut IL: usize = 0;
static mut LOW: [u8; 16] = [0; 16];
static mut SCR: [u8; 64] = [0; 64];
static mut SL: usize = 0;

pub fn short(i: u8) -> &'static str {
    match i {
        0 => "CMD",
        1 => "PowerShell",
        2 => "bash",
        _ => "zsh",
    }
}

pub fn name(i: u8) -> &'static str {
    match i {
        0 => "Windows 命令行（CMD）",
        1 => "Windows PowerShell",
        2 => "Linux 命令提示符（bash）",
        _ => "macOS 终端（zsh）",
    }
}

pub fn installed(i: u8) -> bool {
    unsafe { INS[(i as usize).min(N - 1)] }
}

pub fn any() -> bool {
    unsafe { INS.iter().any(|v| *v) }
}

pub fn cur() -> u8 {
    unsafe { CUR }
}

pub fn prompt() -> &'static str {
    match unsafe { CUR } {
        0 => "C:\\wfOS> ",
        1 => "PS C:\\wfOS> ",
        2 => "wf@wfos:~$ ",
        _ => "wf@wfos ~ % ",
    }
}

pub fn input() -> &'static str {
    unsafe { core::str::from_utf8(&IB[..IL]).unwrap_or("") }
}

pub fn line(i: usize) -> &'static str {
    let i = i.min(MAXL - 1);
    unsafe { core::str::from_utf8(&LB[i][..LL[i]]).unwrap_or("") }
}

pub fn nlines() -> usize {
    unsafe { LC.min(MAXL) }
}

fn clear() {
    unsafe {
        LC = 0;
        for i in 0..MAXL {
            LL[i] = 0;
        }
    }
}

fn o(s: &str) {
    let b = s.as_bytes();
    let mut p = 0;
    while p < b.len() {
        let mut n = (b.len() - p).min(WID - 1);
        while n > 0 && p + n < b.len() && b[p + n] & 0xC0 == 0x80 {
            n -= 1;
        }
        unsafe {
            if LC == MAXL {
                let mut i = 1;
                while i < MAXL {
                    LB[i - 1] = LB[i];
                    LL[i - 1] = LL[i];
                    i += 1;
                }
                LC = MAXL - 1;
            }
            let mut k = 0;
            while k < n {
                LB[LC][k] = b[p + k];
                k += 1;
            }
            LL[LC] = n;
            LC += 1;
        }
        p += n;
    }
}

/// 恢复已安装的可选模块位图（配置盘持久化，最多 4 个 shell 变体）。
pub fn restore_mask(mask: u32) {
    unsafe {
        let mut i = 0usize;
        while i < N {
            INS[i] = (mask & (1 << i)) != 0;
            i += 1;
        }
        if mask != 0 {
            let mut j = 0u8;
            while (j as usize) < N {
                if INS[j as usize] {
                    start(j);
                    break;
                }
                j += 1;
            }
        }
    }
}

/// 当前已安装可选模块位图（bit0..3 对应 CMD/PowerShell/bash/zsh）。
pub fn mask() -> u32 {
    unsafe {
        let mut m = 0u32;
        let mut i = 0usize;
        while i < N {
            if INS[i] {
                m |= 1 << i;
            }
            i += 1;
        }
        m
    }
}

pub fn start(i: u8) {
    let i = i.min(3);
    unsafe {
        INS[i as usize] = true;
        CUR = i;
        IL = 0;
    }
    clear();
    let t = match i {
        0 => "wfOS 命令行 · CMD 语法兼容层",
        1 => "wfOS 命令行 · PowerShell 语法兼容层",
        2 => "wfOS 命令行 · bash 语法兼容层",
        _ => "wfOS 命令行 · zsh 语法兼容层",
    };
    o(t);
    o("help 查看命令，wls/wnew/wcat/wrm 管理持久用户文件");
}

pub fn put(c: u8) {
    unsafe {
        if IL < IB.len() - 1 {
            IB[IL] = c;
            IL += 1;
        }
    }
}

pub fn back() {
    unsafe {
        if IL > 0 {
            IL -= 1;
        }
    }
}

fn lower(s: &str) -> &'static str {
    let b = s.as_bytes();
    let n = b.len().min(15);
    let mut i = 0;
    while i < n {
        unsafe { LOW[i] = b[i].to_ascii_lowercase() };
        i += 1;
    }
    unsafe { core::str::from_utf8(&LOW[..n]).unwrap_or("") }
}

fn cols(s: &str) -> usize {
    let b = s.as_bytes();
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] < 0x80 {
            n += 1;
            i += 1;
        } else {
            n += 2;
            i += 3;
        }
    }
    n
}

fn scr() -> &'static str {
    unsafe { core::str::from_utf8(&SCR[..SL]).unwrap_or("") }
}

fn put_at(s: &str, at: usize) {
    let mut i = 0;
    while i < s.len() && at + i < 63 {
        unsafe { SCR[at + i] = s.as_bytes()[i] };
        i += 1;
    }
    if at + i > unsafe { SL } {
        unsafe { SL = at + i };
    }
}

fn two(a: &str, b: &str, c: &str) -> &'static str {
    unsafe {
        SL = 0;
        for k in 0..64 {
            SCR[k] = b' ';
        }
    }
    put_at(a, 0);
    put_at(b, a.len());
    put_at(c, a.len() + b.len());
    scr()
}

fn id_line(id: u32, n: &str) -> &'static str {
    unsafe {
        SL = 0;
        for k in 0..64 {
            SCR[k] = b' ';
        }
    }
    let mut v = id;
    let mut d = [b' '; 4];
    let mut k = 4;
    while k > 0 {
        k -= 1;
        d[k] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    let mut i = 0;
    while i < 4 {
        unsafe { SCR[i] = d[i] };
        i += 1;
    }
    put_at(n, 6);
    unsafe { SL = (6 + n.len()).min(63) };
    scr()
}

fn col(n: &str, v: &str) -> &'static str {
    unsafe {
        SL = 0;
        for k in 0..64 {
            SCR[k] = b' ';
        }
    }
    put_at(n, 0);
    let c = cols(n);
    let at = if c < 26 { n.len() + (26 - c) } else { n.len() + 2 };
    put_at(v, at);
    unsafe { SL = (at + v.len()).min(63) };
    scr()
}

fn files() -> [&'static str; 5] {
    ["示例文档.docx", "示例图片.png", "font.ttf", "cloud.cfg", "README.md"]
}

pub fn enter() {
    let mut b = [0u8; 64];
    let n = unsafe { IL.min(63) };
    let mut k = 0;
    while k < n {
        b[k] = unsafe { IB[k] };
        k += 1;
    }
    unsafe { IL = 0 };
    let t = core::str::from_utf8(&b[..n]).unwrap_or("");
    let p = prompt();
    {
        let mut l = [0u8; 48];
        let pl = p.len().min(20);
        l[..pl].copy_from_slice(&p.as_bytes()[..pl]);
        let m = n.min(47 - pl);
        l[pl..pl + m].copy_from_slice(&b[..m]);
        o(core::str::from_utf8(&l[..pl + m]).unwrap_or(""));
    }
    let t = t.trim();
    if t.is_empty() {
        return;
    }
    let mut sp = t.splitn(2, ' ');
    let c = sp.next().unwrap_or("");
    let a = sp.next().unwrap_or("").trim();
    if uf_cmd(c, a) {
        return;
    }
    match unsafe { CUR } {
        0 => cmd_sh(c, a),
        1 => ps_sh(c, a),
        2 => bash_sh(c, a, false),
        _ => bash_sh(c, a, true),
    }
}


fn reg_cmd(a: &str) {
    let t = a.trim();
    if t.is_empty() {
        o("用法: reg query <键路径> [ /v 值名 ]");
        if let Some(v) = crate::reg::get(r"HKLM\SOFTWARE\wfOS", "Kernel") {
            o("示例: HKLM\\SOFTWARE\\wfOS\\Kernel");
            o(col("Kernel", v.data));
        }
        o("键总数 26 · 由内核 reg 模块提供");
        return;
    }
    let mut sp = t.splitn(2, ' ');
    let sub = sp.next().unwrap_or("");
    let rest = sp.next().unwrap_or("").trim();
    let (cmd, key) = match sub {
        "query" => ("query", rest),
        _ => ("query", t),
    };
    if cmd != "query" {
        o("只支持 reg query");
        return;
    }
    let mut kp = key.splitn(2, " /v ");
    let k = kp.next().unwrap_or("").trim();
    let vn = kp.next().map(|s| s.trim());
    if k.is_empty() {
        o("缺少键路径");
        return;
    }
    if !crate::reg::exists(k) {
        o("错误: 系统找不到指定的注册表项");
        return;
    }
    match vn {
        Some(n) => match crate::reg::get(k, n) {
            Some(v) => o(col(v.name, v.data)),
            None => o("错误: 找不到指定的值"),
        },
        None => {
            let c = crate::reg::count(k);
            let mut i = 0;
            while i < c {
                if let Some(v) = crate::reg::nth(k, i) {
                    o(col(v.name, v.data));
                }
                i += 1;
            }
            o(&two("值数量:", "", "")[..0]);
            o("（本键全部值如上）");
        }
    }
}

fn uf_cmd(c: &str, a: &str) -> bool {
    let lc = lower(c);
    match lc {
        "wls" => {
            let n = crate::persist::uf_count();
            if n == 0 {
                o("持久用户文件: (空)");
            } else {
                o("持久用户文件 (配置盘，重启保留):");
                let mut i = 0usize;
                while i < crate::persist::UF_SLOTS {
                    if !crate::persist::uf_name(i).is_empty() {
                        o(crate::persist::uf_name(i));
                    }
                    i += 1;
                }
            }
            true
        }
        "wcat" => {
            let name = a.trim().split_whitespace().next().unwrap_or("");
            if name.is_empty() {
                o("用法: wcat <文件名>");
                return true;
            }
            let w = crate::wfs::Wfs::new(crate::main_ramdisk());
            let ino = match w.find(name) {
                Some(v) => v,
                None => {
                    o("找不到文件: ");
                    o(name);
                    return true;
                }
            };
            let mut buf = [0u8; 480];
            let n = w.read(ino, buf.as_mut_ptr(), buf.len()).min(480);
            if n == 0 {
                o("(空文件)");
                return true;
            }
            let mut start = 0usize;
            let mut i = 0usize;
            while i <= n {
                if i == n || buf[i] == b'\n' {
                    if i > start {
                        let line = core::str::from_utf8(&buf[start..i]).unwrap_or("[非 UTF-8]");
                        o(line);
                    }
                    start = i + 1;
                }
                i += 1;
            }
            if n == 480 {
                o("… (仅显示前 480 字节)");
            }
            true
        }
        "wnew" => {
            let mut sp = a.splitn(2, ' ');
            let name = sp.next().unwrap_or("").trim();
            let val = sp.next().unwrap_or("").trim();
            if name.is_empty() {
                o("用法: wnew <文件名> [文本]");
                return true;
            }
            if crate::persist::uf_save(name, val.as_bytes()) {
                o("已保存并持久化: ");
                o(name);
                o("（重启后 wcat 可读）");
            } else {
                o("保存失败：名称非法/系统文件/超限/磁盘不可写");
            }
            true
        }
        "wrm" => {
            let name = a.trim().split_whitespace().next().unwrap_or("");
            if name.is_empty() {
                o("用法: wrm <文件名>");
                return true;
            }
            if crate::persist::uf_delete(name) {
                o("已删除持久用户文件: ");
                o(name);
            } else {
                o("删除失败：仅能删除 wls 列出的用户文件");
            }
            true
        }
        _ => false,
    }
}

fn cmd_sh(c: &str, a: &str) {
    match lower(c) {
        "dir" => {
            o(" 驱动器 C 中的卷是 wfOS");
            o(" C:\\wfOS 的目录");
            o(col("示例文档.docx", "12,480"));
            o(col("示例图片.png", "18,432"));
            o(col("font.ttf", "38,208"));
            o(col("cloud.cfg", "58"));
            o(col("README.md", "5,816"));
            o("               5 个文件          75,000 字节");
        }
        "cls" => clear(),
        "ver" => o("wfOS 1.1.0 · CMD 语法兼容层"),
        "echo" => o(a),
        "cd" => o("C:\\wfOS"),
        "type" => {
            if a.is_empty() {
                o("文件名缺失");
            } else {
                o("请使用 wcat 文件名 查看；文档也可用文凡 Office 打开");
            }
        }
        "ipconfig" => {
            o("Windows IP 配置");
            o(crate::net::status());
        }
        "ping" => {
            o("正在 Ping 目标 …");
            o(crate::net::status());
        }
        "set" => o("WFOS=C:\\wfOS"),
        "reg" => reg_cmd(a),
        "help" => o("dir cls ver echo cd type ipconfig ping set reg wls wnew wcat wrm help"),
        "exit" => o("请用窗口三色灯关闭"),
        _ => o(two(c, " 不是内部或外部命令", "")),
    }
}

fn ps_sh(c: &str, a: &str) {
    match lower(c) {
        "get-childitem" | "ls" | "dir" => {
            o(col("示例文档.docx", "12480"));
            o(col("示例图片.png", "18432"));
            o(col("font.ttf", "38208"));
            o(col("cloud.cfg", "58"));
        }
        "get-process" | "ps" => {
            o("  Id  ProcessName");
            o(id_line(4, "wfOS"));
            o(id_line(24, "desktop"));
            o(id_line(88, "pehost"));
        }
        "get-date" | "date" => o("请以任务管理器读数为准"),
        "write-output" | "echo" => o(a),
        "clear-host" | "clear" | "cls" => clear(),
        "$psversiontable" => {
            o("PSVersion         兼容层 1.1.0");
            o("OS                wfOS x64");
        }
        "get-computerinfo" => {
            o("OSName: wfOS x64");
            o(crate::net::status());
        }
        "get-help" | "help" => o("Get-ChildItem Get-Process Get-Date Write-Output wls wnew wcat wrm"),
        "exit" => o("请用窗口三色灯关闭"),
        _ => o(two(c, " : 无法将", "该项识别为 cmdlet 的名称")),
    }
}

fn bash_sh(c: &str, a: &str, zsh: bool) {
    match c {
        "ls" => {
            for f in files() {
                o(f);
            }
        }
        "cat" => {
            if a.is_empty() {
                o("cat: 缺少操作数");
            } else {
                o("请使用 wcat 文件名 查看；文档也可用文凡 Office 打开");
            }
        }
        "pwd" => o(if zsh { "/Users/wf" } else { "/home/wf" }),
        "uname" => o("wfOS wfos 1.1.0 x86_64"),
        "whoami" => o("wf"),
        "ps" => {
            o("  PID TTY      STAT   TIME COMMAND");
            o(id_line(1, "wfOS"));
            o(id_line(2, "desktop"));
            o(id_line(24, "pehost"));
        }
        "echo" => o(a),
        "clear" => clear(),
        "help" => o("ls cat pwd uname whoami ps echo clear df date wls wnew wcat wrm"),
        "date" => o("请以任务管理器读数为准"),
        "df" => o("/dev/wfs1   966K   966K   0  100% /"),
        "sw_vers" => {
            if zsh {
                o("ProductName:    wfOS");
                o("ProductVersion: 1.1.0");
            } else {
                o("command not found: sw_vers");
            }
        }
        "exit" => o("请用窗口三色灯关闭"),
        _ => {
            if zsh {
                o(two("zsh: not found: ", c, ""));
            } else {
                o(two("bash: ", c, ": not found"));
            }
        }
    }
}
