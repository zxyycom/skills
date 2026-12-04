### Case NATIVE-RECORD-DOMAIN-INDEX-001: 两域索引图校验前序状态与调查资源 owner

Tests:
- `test:4e572abfeea52b35c3c4bffc062551f60a2a20ffd64dd908e460bd7d795d107a`
- `test:7b51c6051faa3cf1fc1d60e8b03cdc2957686f8099d43631b1ae0db5eacc288f`
- `test:d0e8607153957bc765119ffa5bbdf0deed94952e55c77dc41bd158408293c76f`

Tags:
- `record-rust`

Contract:
- 决策修订、重划及调查共享资源都须通过领域图约束。

Proves:
- 决策图以归档前序与活动前序对照修订可用性，并以独立的小型重划图检验两侧角色约束。
- 调查图拒绝缺失 owner 或 owner 未声明的资源引用，补实际声明后接受。
