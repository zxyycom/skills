### Case INVESTIGATION-RENAME-FORMAL-001: 正式调查报告改名迁移共享资源并改写引用

Tests:
- `test:1be2551068f1dbd2f5f6f17176cd1d5aa098007c969e0a9a208a3ec7b937b00d`

Tags:
- `investigation-report`

Contract:
- 正式改名应迁移受管 owner 资源并更新引用该资源的正式报告。

Proves:
- 私有事务提交改名后，新 owner 处资源字节不变、旧 owner 目录消失；消费者正文链接及索引 `resourceIds` 都指向新 owner。
