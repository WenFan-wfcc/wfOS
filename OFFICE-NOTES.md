# 文凡 Office 与图片查看器

## 文凡 Office 能吃哪些格式

| 格式 | 怎么读 |
| --- | --- |
| DOCX | ZIP + `word/document.xml`，按 `<w:p>` 分段 |
| XLSX | ZIP + `xl/worksheets/sheet1.xml`，逐 `<c>` 抽 `<t>` / `<v>`，格内 Tab、行间换行 |
| PPTX | ZIP + `ppt/slides/slide1.xml`，抽 `<a:t>` 每段一行 |
| DOC / XLS / PPT（97-2003） | OLE 复合文档：解 FAT 与目录项，取 `WordDocument` / `Workbook` / `PowerPoint Document` 流，再做可读文本扫描（UTF-16LE 与单字节两种判定） |
| TXT | 直接文本扫描 |

ZIP 解压与 DEFLATE 复用 `inflate.rs`；OLE 解析器在 `office.rs`，流大于 4096 字节走 FAT 链，小于 4096 的 mini stream 不做。

老格式没有样式与表格结构，只取文字；这点写清楚，不假装兼容得和 Office 一样。

## 图片查看器

PNG：8 位灰 / RGB / RGBA / 调色板，四级滤波器全部实现。

**上限 512×512（262144 像素）**：超过这个尺寸的解码会触发内核态写页表保留位的异常（已定位到 `png::decode` 写 `IW` 处 #PF，err=0xB），暂时挡在入口，超出时窗口显示「图片过大或无法解码 · 上限 512x512」。这一步是权宜，修好自适应缩放后再放开。

## 坑

- 大图崩在**写 .bss 页**（CR2 落在 `png::IW`），不是解码算错，说明页表在某处被写坏；把 IW/IH/PAL 挪到 `.bigbss` 也不能绕开，只能先限制尺寸。
- 演示用的 `示例图片.png` 保持 640×360，确保开箱能看到图。
