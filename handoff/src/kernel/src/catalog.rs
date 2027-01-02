// wfOS x64 · 商店三层签名目录（内置应用 / 已支持 WFA / 官网软件源）
include!("store_catalog.rs");

static mut DONE: bool = false;
static mut SIG_OK: bool = false;
static mut BUILTIN: usize = 0;
static mut WFA: usize = 0;
static mut OFFICIAL: usize = 0;

pub fn init() -> (usize, usize, usize, bool) {
    unsafe {
        if !DONE {
            SIG_OK = crate::rsa::verify(&crate::wfa::RELEASE_N, &crate::wfa::RELEASE_E, &CATALOG_SIG, CATALOG.as_bytes());
            let mut b = 0usize;
            let mut w = 0usize;
            let mut o = 0usize;
            for line in CATALOG.lines() {
                match line.split('|').next().unwrap_or("").trim() {
                    "builtin" => b += 1,
                    "wfa" => w += 1,
                    "official" => o += 1,
                    _ => {}
                }
            }
            BUILTIN = b;
            WFA = w;
            OFFICIAL = o;
            DONE = true;
        }
        (BUILTIN, WFA, OFFICIAL, SIG_OK)
    }
}

pub fn list() -> &'static str {
    CATALOG
}
