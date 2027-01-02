// wfOS x64 · 内置驱动注册表 / 主人签名驱动清单
// 清单文本由 tools/sign_driver_manifest.py 用 owner 私钥签，启动时用 RELEASE 公钥验签。
include!("driver_manifest.rs");

static mut DONE: bool = false;
static mut SIG_OK: bool = false;
static mut BUILTIN: usize = 0;
static mut PLANNED: usize = 0;

pub fn init() -> (usize, usize, bool) {
    unsafe {
        if !DONE {
            SIG_OK = crate::rsa::verify(&crate::wfa::RELEASE_N, &crate::wfa::RELEASE_E, &MANIFEST_SIG, MANIFEST.as_bytes());
            let mut b = 0usize;
            let mut p = 0usize;
            for line in MANIFEST.lines() {
                let kind = line.rsplit('|').next().unwrap_or("").trim();
                if kind == "builtin" {
                    b += 1;
                } else if kind == "planned" {
                    p += 1;
                }
            }
            BUILTIN = b;
            PLANNED = p;
            DONE = true;
        }
        (BUILTIN, PLANNED, SIG_OK)
    }
}

pub fn list() -> &'static str {
    MANIFEST
}

pub fn sig_ok() -> bool {
    unsafe {
        if !DONE {
            init();
        }
        SIG_OK
    }
}
