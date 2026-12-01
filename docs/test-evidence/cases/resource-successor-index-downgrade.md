### Case RESOURCE-SUCCESSOR-INDEX-DOWNGRADE-001: 固定索引可升级但不可被旧结构覆盖

Tests:
- `test:38d5c5423bc11ffe71a9a114525f026f0a49657496073b2ba9372a8ab4393a3e`

Tags:
- `resource-records`

Contract:
- 同一固定项可从第一版结构升级并继续发布第二版；降级必须在 SDK 替换前拒绝。

Proves:
- 经真实邮箱和离线 SDK 先后提交 v2、v2、v1，核对各回执和原件字节，仅前两项触发替换。
