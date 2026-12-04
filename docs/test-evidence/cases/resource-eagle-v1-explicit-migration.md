### Case RESOURCE-EAGLE-V1-EXPLICIT-MIGRATION-001: 旧固定索引的迁移预演不猜前序

Tests:
- `test:d407412b8cb33ea9f7763e975b1a85003ee97a53b0f263926e8dae0d1e2b169c`
- `test:d413377c8bafa603113e352d5d91b4db2ddee8fac38f940daf418ee43fd1a902`

Tags:
- `resource-records`

Contract:
- 日用读取不直接接受 v1 固定索引；维护预演绑定旧整文件摘要，不能替有歧义的历史边猜测唯一父版。

Proves:
- 合成 v1 固定项的日用投影报 `MIGRATION_REQUIRED`，维护检查返回绑定 ID 和原文件摘要；预演按关系 ID 和确切端点列出六条未解析旧边，标明保留在关系中。源文件原字节不变，替换计数为零。
- 迁移基线转换保留一条确切跨 ID 父边作为该版父版；同一资源另一版有两条歧义同 ID 父边时，其父版留空，三条显式历史边都保留。不执行发布或备份回灌。
