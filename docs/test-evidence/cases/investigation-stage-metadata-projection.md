### Case INVESTIGATION-STAGE-METADATA-PROJECTION-001: 调查索引暂存保留未选投影并校验资源归属

Tests:
- `test:377f869a34af709f3f1366295acf1d3e0190cb773fe725973ce69f242045e849`
- `test:4e572abfeea52b35c3c4bffc062551f60a2a20ffd64dd908e460bd7d795d107a`
- `test:f33c933c17e5acde3da6af37c9c3527783cd4d574dad9ba15d7bc4d4d59a9150`

Tags:
- `investigation-report`

Contract:
- 选定暂存以 pending 投影为基线；调查组合投影中的共享资源应能定位到持有方的直接声明。

Proves:
- 共享投影测试验证所选增删及未选 pending 状态；真实调查 Git 暂存从工作区索引更新所选投影，保留未选 pending 投影。
- 直接校验调查索引图：拒绝不存在的 owner 或未直接声明资源的 owner，补声明后接受。
