### Case RESOURCE-BROKEN-PIPE-001: 首次重建索引后断管仍告知提交状态

Tests:
- `test:35bf92ebca4d312c69af95fd5de5a10436be4ea107cd176a813413010f8bfaae`

Tags:
- `resource-records`

Contract:
- 首次索引写入已提交时，stdout 失败不能伪装成未写入或以 panic 收尾。

Proves:
- 在 stdout 管道已关闭的条件下运行真实 CLI 首次重建；检查进程失败与 stderr 的已写状态及恢复提示，并用 `maintenance check-index` 核验生成结果。
