// wfOS x64 · 应用商店 · 云端软件清单（本机不内置条目，全部以云端为准）
// 版权所有 (c) 2026 WenFan_wfcc
use crate::net;

const HOST_FALLBACK: &str = "xiazai.mcwfcc.win";
const STORE_PATH: &str = "/wfos/store.txt";

// 离线兜底：仅用于没有网络时告诉用户"清单需要云端"，条目领取以云端返回为准
// 随包清单：云端拉取成功后整段替换，本机条目只作为离线缓存
pub const OFF: &str = "微信|社交|190MB|实验|需要窗口、Direct2D 与登录握手，当前可到启动页|https://xiazai.mcwfcc.win/wfos/wechat.exe
QQ|社交|210MB|实验|基于 Qt 运行时，需补齐 DLL 动态加载与控件绘制|https://xiazai.mcwfcc.win/wfos/qq.exe
钉钉|办公|260MB|实验|内含浏览器内核与音视频组件，依赖项最多|https://xiazai.mcwfcc.win/wfos/dingtalk.exe
美图秀秀|图像|150MB|实验|依赖 GDI+ 与图像滤镜管线，先做静态图查看|https://xiazai.mcwfcc.win/wfos/meitu.exe
Mind+|编程|220MB|实验|自带图形化编程运行时与串口驱动|https://xiazai.mcwfcc.win/wfos/mindplus.exe
Arduino IDE|编程|180MB|实验|Java 运行时打包，需要先支持 JVM 才能启动|https://xiazai.mcwfcc.win/wfos/arduino.exe";

#[link_section = ".bigbss"]
static mut SB: [u8; 4096] = [0; 4096];
static mut SN: usize = 0;
static mut ST: u8 = 0;

pub fn state() -> u8 {
    unsafe { ST }
}

pub fn list() -> &'static str {
    unsafe {
        if SN == 0 {
            return OFF;
        }
        core::str::from_utf8(&SB[..SN]).unwrap_or(OFF)
    }
}

pub fn refresh() -> u8 {
    if !net::ready() {
        unsafe { ST = 3 };
        return 3;
    }
    unsafe { ST = 1 };
    let mut out = [0u8; 4096];
    let n = crate::cloud::fetch(STORE_PATH, &mut out);
    if n < 8 {
        unsafe { ST = 3 };
        return 3;
    }
    let m = out.len().min(4000);
    unsafe {
        SB[..m].copy_from_slice(&out[..m]);
        SN = m;
        ST = 2;
    }
    2
}

pub fn host() -> &'static str {
    let h = crate::cloud::host();
    if h.is_empty() {
        HOST_FALLBACK
    } else {
        h
    }
}

pub fn path() -> &'static str {
    STORE_PATH
}
