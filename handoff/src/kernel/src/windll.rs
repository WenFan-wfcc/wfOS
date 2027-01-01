// wfOS · Windows 兼容层系统库（自实现桩，非微软原文件）· WenFan_wfcc
// 只收录 Win10 / Win11 同代 API，老旧的 NT4/9x 接口不再提供。

pub struct Func {
    pub dll: &'static str,
    pub name: &'static str,
    pub id: u32,
}

pub const FUNCS: [Func; 143] = [
    Func { dll: "kernel32.dll", name: "GetTickCount", id: 1 },
    Func { dll: "kernel32.dll", name: "GetTickCount64", id: 2 },
    Func { dll: "kernel32.dll", name: "Sleep", id: 3 },
    Func { dll: "kernel32.dll", name: "GetLastError", id: 4 },
    Func { dll: "kernel32.dll", name: "SetLastError", id: 5 },
    Func { dll: "kernel32.dll", name: "ExitProcess", id: 6 },
    Func { dll: "kernel32.dll", name: "GetModuleHandleW", id: 7 },
    Func { dll: "kernel32.dll", name: "VirtualAlloc", id: 8 },
    Func { dll: "kernel32.dll", name: "VirtualFree", id: 9 },
    Func { dll: "kernel32.dll", name: "CreateFileW", id: 10 },
    Func { dll: "kernel32.dll", name: "ReadFile", id: 11 },
    Func { dll: "kernel32.dll", name: "WriteFile", id: 12 },
    Func { dll: "kernel32.dll", name: "CloseHandle", id: 13 },
    Func { dll: "kernel32.dll", name: "OutputDebugStringW", id: 14 },
    Func { dll: "kernel32.dll", name: "CreateProcessW", id: 15 },
    Func { dll: "kernel32.dll", name: "WaitForSingleObject", id: 16 },
    Func { dll: "kernel32.dll", name: "GetSystemInfo", id: 17 },
    Func { dll: "kernelbase.dll", name: "CreateFileW", id: 18 },
    Func { dll: "kernelbase.dll", name: "ReadFile", id: 19 },
    Func { dll: "kernelbase.dll", name: "WriteFile", id: 20 },
    Func { dll: "kernelbase.dll", name: "HeapAlloc", id: 21 },
    Func { dll: "kernelbase.dll", name: "HeapFree", id: 22 },
    Func { dll: "kernelbase.dll", name: "InitializeCriticalSection", id: 23 },
    Func { dll: "user32.dll", name: "MessageBoxW", id: 24 },
    Func { dll: "user32.dll", name: "MessageBoxA", id: 25 },
    Func { dll: "user32.dll", name: "CreateWindowExW", id: 26 },
    Func { dll: "user32.dll", name: "ShowWindow", id: 27 },
    Func { dll: "user32.dll", name: "GetSystemMetrics", id: 28 },
    Func { dll: "user32.dll", name: "SetWindowTextW", id: 29 },
    Func { dll: "user32.dll", name: "PostMessageW", id: 30 },
    Func { dll: "user32.dll", name: "GetMessageW", id: 31 },
    Func { dll: "user32.dll", name: "DispatchMessageW", id: 32 },
    Func { dll: "user32.dll", name: "RegisterClassExW", id: 33 },
    Func { dll: "gdi32.dll", name: "TextOutW", id: 34 },
    Func { dll: "gdi32.dll", name: "BitBlt", id: 35 },
    Func { dll: "gdi32.dll", name: "CreateSolidBrush", id: 36 },
    Func { dll: "gdi32.dll", name: "CreatePen", id: 37 },
    Func { dll: "gdi32.dll", name: "SelectObject", id: 38 },
    Func { dll: "gdi32.dll", name: "DeleteObject", id: 39 },
    Func { dll: "gdi32full.dll", name: "GetTextExtentPoint32W", id: 40 },
    Func { dll: "gdi32full.dll", name: "CreateCompatibleDC", id: 41 },
    Func { dll: "gdi32full.dll", name: "CreateDIBSection", id: 42 },
    Func { dll: "shell32.dll", name: "ShellExecuteW", id: 43 },
    Func { dll: "shell32.dll", name: "SHGetKnownFolderPath", id: 44 },
    Func { dll: "shell32.dll", name: "SHCreateItemFromParsingName", id: 45 },
    Func { dll: "shcore.dll", name: "SetProcessDpiAwareness", id: 46 },
    Func { dll: "shcore.dll", name: "GetDpiForMonitor", id: 47 },
    Func { dll: "advapi32.dll", name: "RegOpenKeyExW", id: 48 },
    Func { dll: "advapi32.dll", name: "RegQueryValueExW", id: 49 },
    Func { dll: "advapi32.dll", name: "RegCloseKey", id: 50 },
    Func { dll: "ole32.dll", name: "CoInitializeEx", id: 51 },
    Func { dll: "ole32.dll", name: "CoCreateInstance", id: 52 },
    Func { dll: "ole32.dll", name: "CoUninitialize", id: 53 },
    Func { dll: "oleaut32.dll", name: "SysAllocString", id: 54 },
    Func { dll: "oleaut32.dll", name: "SysFreeString", id: 55 },
    Func { dll: "oleaut32.dll", name: "VariantInit", id: 56 },
    Func { dll: "combase.dll", name: "RoInitialize", id: 57 },
    Func { dll: "combase.dll", name: "RoUninitialize", id: 58 },
    Func { dll: "combase.dll", name: "RoGetActivationFactory", id: 59 },
    Func { dll: "comctl32.dll", name: "InitCommonControlsEx", id: 60 },
    Func { dll: "comctl32.dll", name: "TaskDialogIndirect", id: 61 },
    Func { dll: "msvcrt.dll", name: "malloc", id: 62 },
    Func { dll: "msvcrt.dll", name: "free", id: 63 },
    Func { dll: "msvcrt.dll", name: "memcpy", id: 64 },
    Func { dll: "msvcrt.dll", name: "memset", id: 65 },
    Func { dll: "msvcrt.dll", name: "printf", id: 66 },
    Func { dll: "ucrtbase.dll", name: "malloc", id: 67 },
    Func { dll: "ucrtbase.dll", name: "free", id: 68 },
    Func { dll: "ucrtbase.dll", name: "_initterm", id: 69 },
    Func { dll: "ucrtbase.dll", name: "__stdio_common_vfprintf", id: 70 },
    Func { dll: "ntdll.dll", name: "NtQuerySystemTime", id: 71 },
    Func { dll: "ntdll.dll", name: "RtlInitUnicodeString", id: 72 },
    Func { dll: "ntdll.dll", name: "NtQueryInformationProcess", id: 73 },
    Func { dll: "bcrypt.dll", name: "BCryptOpenAlgorithmProvider", id: 74 },
    Func { dll: "bcrypt.dll", name: "BCryptGenRandom", id: 75 },
    Func { dll: "bcrypt.dll", name: "BCryptHashData", id: 76 },
    Func { dll: "bcrypt.dll", name: "BCryptCloseAlgorithmProvider", id: 77 },
    Func { dll: "ncrypt.dll", name: "NCryptOpenStorageProvider", id: 78 },
    Func { dll: "ncrypt.dll", name: "NCryptOpenKey", id: 79 },
    Func { dll: "crypt32.dll", name: "CertOpenStore", id: 80 },
    Func { dll: "crypt32.dll", name: "CertFindCertificateInStore", id: 81 },
    Func { dll: "crypt32.dll", name: "CryptDecodeObjectEx", id: 82 },
    Func { dll: "wintrust.dll", name: "WinVerifyTrust", id: 83 },
    Func { dll: "webauthn.dll", name: "WebAuthNGetApiVersionNumber", id: 84 },
    Func { dll: "webauthn.dll", name: "WebAuthNAuthenticatorMakeCredential", id: 85 },
    Func { dll: "d3d11.dll", name: "D3D11CreateDevice", id: 86 },
    Func { dll: "d3d11.dll", name: "D3D11CreateDeviceAndSwapChain", id: 87 },
    Func { dll: "d3d12.dll", name: "D3D12CreateDevice", id: 88 },
    Func { dll: "d3d12.dll", name: "D3D12GetDebugInterface", id: 89 },
    Func { dll: "dxgi.dll", name: "CreateDXGIFactory1", id: 90 },
    Func { dll: "dxgi.dll", name: "CreateDXGIFactory2", id: 91 },
    Func { dll: "d2d1.dll", name: "D2D1CreateFactory", id: 92 },
    Func { dll: "dwrite.dll", name: "DWriteCreateFactory", id: 93 },
    Func { dll: "dcomp.dll", name: "DCompositionCreateDevice", id: 94 },
    Func { dll: "dwmapi.dll", name: "DwmExtendFrameIntoClientArea", id: 95 },
    Func { dll: "dwmapi.dll", name: "DwmSetWindowAttribute", id: 96 },
    Func { dll: "dwmapi.dll", name: "DwmIsCompositionEnabled", id: 97 },
    Func { dll: "windows.storage.dll", name: "CreateFile2", id: 98 },
    Func { dll: "windows.storage.dll", name: "GetFileVersionInfoW", id: 99 },
    Func { dll: "mfplat.dll", name: "MFStartup", id: 100 },
    Func { dll: "mfplat.dll", name: "MFShutdown", id: 101 },
    Func { dll: "mfplat.dll", name: "MFCreateMediaType", id: 102 },
    Func { dll: "mfreadwrite.dll", name: "MFCreateSourceReaderFromMediaSource", id: 103 },
    Func { dll: "propsys.dll", name: "PropVariantClear", id: 104 },
    Func { dll: "propsys.dll", name: "PSGetPropertyKeyFromName", id: 105 },
    Func { dll: "uxtheme.dll", name: "SetWindowTheme", id: 106 },
    Func { dll: "uxtheme.dll", name: "OpenThemeData", id: 107 },
    Func { dll: "uxtheme.dll", name: "CloseThemeData", id: 108 },
    Func { dll: "userenv.dll", name: "GetUserProfileDirectoryW", id: 109 },
    Func { dll: "cfgmgr32.dll", name: "CM_Get_Device_IDW", id: 110 },
    Func { dll: "cfgmgr32.dll", name: "CM_Locate_DevNodeW", id: 111 },
    Func { dll: "iphlpapi.dll", name: "GetAdaptersAddresses", id: 112 },
    Func { dll: "iphlpapi.dll", name: "GetIfTable2", id: 113 },
    Func { dll: "secur32.dll", name: "QuerySecurityPackageInfoW", id: 114 },
    Func { dll: "sspicli.dll", name: "AcquireCredentialsHandleW", id: 115 },
    Func { dll: "sspicli.dll", name: "InitializeSecurityContextW", id: 116 },
    Func { dll: "version.dll", name: "GetFileVersionInfoSizeW", id: 117 },
    Func { dll: "version.dll", name: "VerQueryValueW", id: 118 },
    Func { dll: "psapi.dll", name: "EnumProcesses", id: 119 },
    Func { dll: "psapi.dll", name: "GetProcessMemoryInfo", id: 120 },
    Func { dll: "winhttp.dll", name: "WinHttpOpen", id: 121 },
    Func { dll: "winhttp.dll", name: "WinHttpConnect", id: 122 },
    Func { dll: "winhttp.dll", name: "WinHttpOpenRequest", id: 123 },
    Func { dll: "winhttp.dll", name: "WinHttpSendRequest", id: 124 },
    Func { dll: "wininet.dll", name: "InternetOpenW", id: 125 },
    Func { dll: "wininet.dll", name: "InternetOpenUrlW", id: 126 },
    Func { dll: "wininet.dll", name: "InternetReadFile", id: 127 },
    Func { dll: "dbghelp.dll", name: "MiniDumpWriteDump", id: 128 },
    Func { dll: "dbghelp.dll", name: "SymInitialize", id: 129 },
    Func { dll: "pdh.dll", name: "PdhOpenQueryW", id: 130 },
    Func { dll: "winmm.dll", name: "timeBeginPeriod", id: 131 },
    Func { dll: "winmm.dll", name: "timeEndPeriod", id: 132 },
    Func { dll: "winmm.dll", name: "PlaySoundW", id: 133 },
    Func { dll: "xaudio2_9.dll", name: "XAudio2Create", id: 134 },
    Func { dll: "d3dcompiler_47.dll", name: "D3DCompile", id: 135 },
    Func { dll: "opengl32.dll", name: "wglCreateContext", id: 136 },
    Func { dll: "opengl32.dll", name: "glGetString", id: 137 },
    Func { dll: "uiautomationcore.dll", name: "UiaReturnRawElementProvider", id: 138 },
    Func { dll: "api-ms-win-core-synch-l1-2-0.dll", name: "WaitOnAddress", id: 139 },
    Func { dll: "api-ms-win-core-synch-l1-2-0.dll", name: "WakeByAddressSingle", id: 140 },
    Func { dll: "api-ms-win-core-file-l1-2-2.dll", name: "GetTempPath2W", id: 141 },
    Func { dll: "api-ms-win-core-winrt-l1-1-0.dll", name: "RoActivateInstance", id: 142 },
    Func { dll: "api-ms-win-shcore-scaling-l1-1-1.dll", name: "GetDpiForMonitor", id: 143 },
];

pub const DLLS: [&str; 52] = [
    "kernel32.dll",
    "kernelbase.dll",
    "user32.dll",
    "gdi32.dll",
    "gdi32full.dll",
    "shell32.dll",
    "shcore.dll",
    "advapi32.dll",
    "ole32.dll",
    "oleaut32.dll",
    "combase.dll",
    "comctl32.dll",
    "msvcrt.dll",
    "ucrtbase.dll",
    "ntdll.dll",
    "bcrypt.dll",
    "ncrypt.dll",
    "crypt32.dll",
    "wintrust.dll",
    "webauthn.dll",
    "d3d11.dll",
    "d3d12.dll",
    "dxgi.dll",
    "d2d1.dll",
    "dwrite.dll",
    "dcomp.dll",
    "dwmapi.dll",
    "windows.storage.dll",
    "mfplat.dll",
    "mfreadwrite.dll",
    "propsys.dll",
    "uxtheme.dll",
    "userenv.dll",
    "cfgmgr32.dll",
    "iphlpapi.dll",
    "secur32.dll",
    "sspicli.dll",
    "version.dll",
    "psapi.dll",
    "winhttp.dll",
    "wininet.dll",
    "dbghelp.dll",
    "pdh.dll",
    "winmm.dll",
    "xaudio2_9.dll",
    "d3dcompiler_47.dll",
    "opengl32.dll",
    "uiautomationcore.dll",
    "api-ms-win-core-synch-l1-2-0.dll",
    "api-ms-win-core-file-l1-2-2.dll",
    "api-ms-win-core-winrt-l1-1-0.dll",
    "api-ms-win-shcore-scaling-l1-1-1.dll",
];

pub fn resolve(dll: &str, name: &str) -> Option<u32> {
    let mut i = 0;
    while i < FUNCS.len() {
        let f = &FUNCS[i];
        if eq_ci(f.dll, dll) && eq_ci(f.name, name) {
            return Some(f.id);
        }
        i += 1;
    }
    None
}

fn eq_ci(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut i = 0;
    while i < x.len() {
        if lower(x[i]) != lower(y[i]) {
            return false;
        }
        i += 1;
    }
    true
}

fn lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' {
        c + 32
    } else {
        c
    }
}

pub fn dll_count() -> usize {
    DLLS.len()
}

pub fn func_count() -> usize {
    FUNCS.len()
}
