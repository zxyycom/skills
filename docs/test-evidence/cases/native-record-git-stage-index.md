### Case NATIVE-RECORD-GIT-STAGE-INDEX-001: 两域选定索引 stage 与错误诊断

Tests:
- `test:1acdb9ba39b3c2a63c535e5b5bf3bc510e70168504e5f58f62dbadb070a62341`
- `test:377f869a34af709f3f1366295acf1d3e0190cb773fe725973ce69f242045e849`
- `test:ad80a980fbde7c0523cea1c3a7675872792c22f11d398027249a3c8b0b60bc8a`
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`
- `test:f33c933c17e5acde3da6af37c9c3527783cd4d574dad9ba15d7bc4d4d59a9150`
- `test:f4ff48ad89f95e41a332cbdf37d6245e3d75a6dbf722c0374c8706a6796fb3ee`
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `record-rust`

Contract:
- 选择性 stage 必须以实际 HEAD/pending 为基线保留未选事实。

Proves:
- 真实 Git 验证 IR 选定投影、Decision 无首提交的 index→domain；pending 删除拒绝、selector 定位和来源过期诊断在独立逻辑节点验证。
