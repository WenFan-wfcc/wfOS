# WFA 规范已升级

本文件是旧版 WFA 1.0（无签名资源包）历史说明。正式规范请阅读 **[docs/wfa-spec.md](docs/wfa-spec.md)**（WFA PKG1 v1.1：必填/选填字段、kind、权限、依赖、RSA 签名段与拒绝原因）。

---

# WFA 1.0 原生应用安装包格式规范（历史）

署名：WenFan_wfcc ｜ 适用：wfOS x64 1.x 起 ｜ 文件扩展名 `.wfa`

## 1. 定位
`.wfa` 是 wfOS 的原生应用安装包，相当于 Windows 的 `.msi`/`.exe` 安装包。
wfOS 1.x 的应用主体以内核内置模块形式存在（`KIND_NAMES` 索引），`.wfa` 包负责携带**资源、许可、帮助、更新数据**，并把这些资源注册进系统（REG 登记表）以解锁对应功能。

## 2. 容器结构（二进制）
| 段 | 长度 | 内容 |
|---|---|---|
| 魔数 | 8B | `WFA1\0\0\0\0` |
| 头 | 32B | 版本(2) 类型(2) 段数(2) 保留(2) 清单长度(4) 载荷长度(4) 保留(16) |
| 清单 | 变长 | UTF-8 文本清单（见 §3） |
| 载荷 | 变长 | 资源条目串联，每条：名字(2+N) 长度(4) 数据 |
| 尾 | 32B | SHA-256(清单+载荷) 前 32 字节摘要 |

类型（type）取值：0=resource 1=module 2=wfx 3=driver 4=theme。

## 3. 清单字段（`wfa.txt`，`键=值`）
```
name=文凡聊天
id=wenfan.chat
version=1.0.0
kind=module
arch=x86_64
kernel_min=1.0
author=WenFan_wfcc
license=MITNC-1.0
entry=chat
unlock_theme=晨曦
unlock_phrases=6
desc=仿早期米聊/微信的极简聊天
```
`kind=module` 时 `entry` 必须命中内核 `KIND_NAMES` 中的模块名；`unlock_*` 声明安装后写入 REG 的资源项。

## 4. 安装流程（wfOS 内）
1. 文件管理器双击 `.wfa` → 调用 `wfa::open_pkg(名字)`。
2. 解析头 → 校验魔数/版本/段长 → 计算 SHA-256 与尾部摘要比对，不一致直接拒绝（返回错误码 3）。
3. 弹出安装向导：显示名称/版本/作者/许可/解锁项，用户确认。
4. 写入 REG 登记表（`wfa::install`），资源落盘至 `/系统/应用/<id>/`。
5. 桌面与开始菜单同步出现该应用图标（KIND 10）。

## 5. 工具链
- `tools/mkwwfa.py build <源目录> <输出.wfa>`：打包（读 `wfa.txt` + `Meta/ Res/ Doc/ LICENSE CHANGELOG`）。
- `mkwwfa.py info <包>`：打印清单与段表。
- `mkwwfa.py verify <包>`：校验摘要。
- `mkwwfa.py unpack <包> <目录>`：解包。

## 6. 兼容与限制
- v1 载荷是资源/许可数据，**不含可执行代码段**；wfOS 1.x 不允许第三方原生代码，故不存在代码签名段。
- 预留 type=2(wfx)、3(driver) 供 2.0 版本的可选模块安装器使用。
