### Case RESOURCE-EAGLE-LIBRARY-IDENTITY-001: Eagle 错库在写入前拒绝

Tests:
- `test:37398ae3ae0e7679413b4cc3ac97fd30960a12682ed4251be9ddb106506f70e3`

Tags:
- `resource-records`

Contract:
- 活动库路径和清单库 ID 都须匹配显式绑定。

Proves:
- 分别切换活动路径和声明错误库 ID，检查 WRONG_LIBRARY 以及 transport 未收到额外新增或更新。
