### Case INVESTIGATION-DISCARD-REFERENCES-001: 调查删除拒绝移除仍被共享的资源

Tests:
- `test:1be2551068f1dbd2f5f6f17176cd1d5aa098007c969e0a9a208a3ec7b937b00d`

Tags:
- `investigation-report`

Contract:
- 其他正式报告仍引用所选报告的 owner 资源时，不能删除该资源。

Proves:
- 私有事务对具有一个共享资源消费者的 owner 提交 discard 请求，事务拒绝提交，原资源路径保持。
