# WFS 内存盘可写（创建/写入/回读/删除）自检实测（2027-01-02 晚）

## 改动
- `kernel/src/wfs.rs`：新增内存盘写操作（仅 RAM 镜像，不落配置盘）：
  - `create(name, data)`：查找/分配 inode（free typ=0）、块位图分配（≤30 块 type=1 任意块；>30 块 type=2 连续块）、写数据并清零尾块、写 inode（typ/size/块指针）、写根目录项（名字 ≤24 字节、目录最多 32 项）、更新块位图/超级块 free count/校验和。
  - `remove(name)`：清目录项、清 inode、释放数据块、同步元数据。
  - `write_selftest()`：创建 `wtest.txt`（内容 `wfOS WFS writable test 2027-01-02\n`）→ `find`/`read` 回读比对 → `remove` 后 `find` 为空；启动时在 `main.rs` 调用并打印 `[wfs] write 3 PASS / 0 FAIL`。
- `build.sh`：默认 WFS 内存盘从 44 块（45,056 B）扩大为 **128 块（131,072 B）** 以提供空闲块；UEFI 动态 FAT12/装载仍通过（<8MB cap）。
- `kernel/src/main.rs`：WFS 挂载后调用 `write_selftest()` 并输出 `[wfs] write N PASS / M FAIL`（随后 `inst::boot_hook` 与文件列表照常）。

## 实测（PASS）
- SeaBIOS（QEMU 7.2.22 q35 -m160 -nic none `serial-seabios.log`）：`wfs: volume ... size 131072`；`[wfs] write 3 PASS / 0 FAIL`；`[wfa] 3 PASS / 0 FAIL`；`[kernel] desktop`。
- OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=0b6b231b...`、`[wfs] write 3 PASS / 0 FAIL`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、`[kernel] desktop`。
- 构建产物：kernel 608,976 B sha256 `0b6b231ba93526e2296c8e9a41cf3bbfa428c7df63453cbb7791b8c1ccbf1096`；ramdisk 131,072 B（sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`）；ISO 2,918,400 B sha256 `f89da9972d1d44481bcb3b60ad8b994160b79c9a9d0eed981de293547efb6f52`。

## 边界
- **仅内存盘运行期可写**，重启后回到 ISO 中的初始 ramdisk（不持久化）；持久化用户文件目前只有记事本 LBA1/2 配置盘双副本，不是通用用户文件系统。
- 目录不支持新建子目录/重命名/权限/时间戳；根目录最大 32 项、文件名 UTF-8 ≤24 B；type=2 大文件需连续空闲块（不保证碎片整理）；create 失败可能已释放旧块（无事务/回滚）；无并发保护/崩溃一致性/加密/签名。
- 启动自检会短暂创建并删除 `wtest.txt`（不持久）；应用读取文件仍走 `Wfs::read/find`。
- 新 ISO 只在 build/out，未重发站点/Release。
