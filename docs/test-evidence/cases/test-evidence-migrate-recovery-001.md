### Case TEST-EVIDENCE-MIGRATE-RECOVERY-001: 迁移在并发清理阻断后恢复已验证字节

Tests:
- `test:886246e7bab9ea0222218be03bebaae8e02ca69421058e61ec7149d45b7da6ab`

Tags:
- `repository-tooling`

Contract:
- 写入失败时只恢复仍可确认为本事务所有的文件内容与平台可读的 mode 位；保留并发写入的外来文件。

Proves:
- 在移除旧目录 `access-control` 前插入外来文件。迁移中止后，旧 Case 和索引的字节、mode 与迁移前相同，新建的 `cases` 目录已撤回，外来文件仍在。POSIX 夹具使用 `0640`；Windows 比对文件系统实际返回的 mode，不验证 ACL。
