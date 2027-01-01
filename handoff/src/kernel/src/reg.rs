// wfOS 注册表 · 自实现键值库（供 Windows 兼容层与 reg 命令使用）· WenFan_wfcc
// 只收录 Win10 / Win11 同代键位。

pub const REG_SZ: u32 = 1;
pub const REG_DWORD: u32 = 4;

pub struct Val {
    pub key: &'static str,
    pub name: &'static str,
    pub data: &'static str,
    pub ty: u32,
}

pub const VALS: [Val; 26] = [
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "ProductName", data: "wfOS 兼容层", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "CurrentVersion", data: "10.0", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "CurrentBuild", data: "19045", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "CurrentBuildNumber", data: "19045", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "ProductId", data: "00330", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "RegisteredOwner", data: "WenFan_wfcc", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "InstallDate", data: "1767139200", ty: REG_DWORD },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", name: "PathName", data: r"C:\Windows", ty: REG_SZ },
    Val { key: r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", name: "Path", data: r"C:\Windows\system32;C:\Windows;C:\Windows\System32\Wbem", ty: REG_SZ },
    Val { key: r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", name: "windir", data: r"C:\Windows", ty: REG_SZ },
    Val { key: r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", name: "SystemRoot", data: r"C:\Windows", ty: REG_SZ },
    Val { key: r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", name: "TEMP", data: r"C:\Windows\Temp", ty: REG_SZ },
    Val { key: r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", name: "PROCESSOR_ARCHITECTURE", data: "AMD64", ty: REG_SZ },
    Val { key: r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", name: "NUMBER_OF_PROCESSORS", data: "1", ty: REG_SZ },
    Val { key: r"HKLM\SYSTEM\CurrentControlSet\Control\ComputerName\ComputerName", name: "ComputerName", data: "WFOS-PC", ty: REG_SZ },
    Val { key: r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0", name: "ProcessorNameString", data: "wfOS virtual x86-64 processor", ty: REG_SZ },
    Val { key: r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0", name: "VendorIdentifier", data: "GenuineIntel", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion", name: "ProgramFilesDir", data: r"C:\Program Files", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion", name: "CommonFilesDir", data: r"C:\Program Files\Common Files", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion", name: "ProgramFilesPath", data: r"C:\Program Files", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", name: "Common Desktop", data: r"C:\Users\Public\Desktop", ty: REG_SZ },
    Val { key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", name: "Desktop", data: r"C:\Users\wfos\Desktop", ty: REG_SZ },
    Val { key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", name: "AppData", data: r"C:\Users\wfos\AppData\Roaming", ty: REG_SZ },
    Val { key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", name: "Local AppData", data: r"C:\Users\wfos\AppData\Local", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion", name: "ProgramFilesDir", data: r"C:\Program Files (x86)", ty: REG_SZ },
    Val { key: r"HKLM\SOFTWARE\wfOS", name: "Kernel", data: "wfOS microkernel", ty: REG_SZ },
];

pub fn eq_ci(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut i = 0;
    while i < x.len() {
        let p = if x[i] >= b'A' && x[i] <= b'Z' { x[i] + 32 } else { x[i] };
        let q = if y[i] >= b'A' && y[i] <= b'Z' { y[i] + 32 } else { y[i] };
        if p != q {
            return false;
        }
        i += 1;
    }
    true
}

pub fn exists(key: &str) -> bool {
    let mut i = 0;
    while i < VALS.len() {
        if eq_ci(VALS[i].key, key) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn get(key: &str, name: &str) -> Option<&'static Val> {
    let mut i = 0;
    while i < VALS.len() {
        if eq_ci(VALS[i].key, key) && eq_ci(VALS[i].name, name) {
            return Some(&VALS[i]);
        }
        i += 1;
    }
    None
}

pub fn nth(key: &str, n: usize) -> Option<&'static Val> {
    let mut i = 0;
    let mut c = 0;
    while i < VALS.len() {
        if eq_ci(VALS[i].key, key) {
            if c == n {
                return Some(&VALS[i]);
            }
            c += 1;
        }
        i += 1;
    }
    None
}

pub fn count(key: &str) -> usize {
    let mut i = 0;
    let mut c = 0;
    while i < VALS.len() {
        if eq_ci(VALS[i].key, key) {
            c += 1;
        }
        i += 1;
    }
    c
}

pub fn selftest() -> (usize, usize) {
    let mut p = 0;
    let mut f = 0;
    if exists(r"HKLM\SOFTWARE\wfOS") {
        p += 1;
    } else {
        f += 1;
    }
    match get(r"HKLM\SOFTWARE\wfOS", "Kernel") {
        Some(v) if v.data == "wfOS microkernel" => p += 1,
        _ => f += 1,
    }
    if exists(r"hklm\software\wfos") {
        p += 1;
    } else {
        f += 1;
    }
    if !exists(r"HKLM\NO\SUCH\KEY") {
        p += 1;
    } else {
        f += 1;
    }
    if count(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion") == 8 {
        p += 1;
    } else {
        f += 1;
    }
    match get(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", "Desktop") {
        Some(v) if v.ty == REG_SZ => p += 1,
        _ => f += 1,
    }
    (p, f)
}
