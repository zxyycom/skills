### Case RECORD-SEARCH-PREVIEWS-001: 共享搜索预览预算不缩减命中身份

Tests:
- `test:39fa9355618c8ab15e816cd6c254475b0acded804d35d807e7632d23d5c7584f`
- `test:5036447766aa136e06dbc1506144875da8dc01a08c35688a215d4cd83cabdf60`
- `test:dd5ac7835ff3fc8cc072fbc5e54a90c392e58964a452fe5d03dfa8480faebe36`

Tags:
- `record-search`

Contract:
- 预览受限时仍应保留完整命中身份；匹配范围以原始 UTF-16 单位表示。

Proves:
- 共享文件搜索分别验证字符预算耗尽和匹配范围预算耗尽时，仍返回后续命中并完成扫描；字符预算案例还核对精确记录计数。
- 直接调用 Rust 文本匹配器，核对 NFKC 归一化后的命中范围回映到原始 UTF-16 坐标。
