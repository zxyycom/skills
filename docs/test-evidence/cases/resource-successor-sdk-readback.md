### Case RESOURCE-SUCCESSOR-SDK-READBACK-001: 展示 SDK 回执丢失后按卡实况恢复

Tests:
- `test:411cac9222f9ae239750f569dd4383abf2098f7139b68ae04ac177fde12a43a4`

Tags:
- `resource-records`

Contract:
- 展示修复只改受管卡标题和备注；SDK 保存后报告错误时根据持久卡片判断，不再重复保存。

Proves:
- 离线伴随进程保存后报错，Rust 回读并重试；比较整卡、原件和索引，确认目标快照可见，展示保存一次且无固定索引替换。
