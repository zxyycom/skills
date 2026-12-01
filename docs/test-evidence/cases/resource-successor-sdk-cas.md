### Case RESOURCE-SUCCESSOR-SDK-CAS-001: 展示预检后的手工改名不被覆盖

Tests:
- `test:3bf3ba5d0505af888af31088df81efbe5a3b5c9a9da04a1ba0a2918e26da6b82`

Tags:
- `resource-records`

Contract:
- 从预检到 SDK 保存之间出现未授权卡名变化，必须保留人工值。

Proves:
- fixture 在 SDK 的最后一次异步绑定核对期间改名；随后的最终读卡识别冲突，手工标题保留，展示保存与固定索引替换均未执行。
