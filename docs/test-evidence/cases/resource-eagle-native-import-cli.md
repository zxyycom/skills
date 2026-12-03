### Case RESOURCE-EAGLE-NATIVE-IMPORT-CLI-001: 原生导入中同键互斥、异键编辑与幂等重放

Tests:
- `test:0b70dd25bd84cfe1062d65e7445b2df1c46b166c243803187abd74ebbbd063b6`

Tags:
- `resource-records`

Contract:
- 有 `source` 的公共 CLI 批次调用 Eagle 原生导入，在初次短锁内认领登记键，但媒体 I/O 不阻塞独立编辑；已确认请求不重导，变更后的同键请求拒绝。

Proves:
- Windows 独立测试子进程执行公共 CLI 参数解析与分派，向临时 loopback 上的合成 V4 服务发送 `item_add`，随库外原名、原件字节和登记标记产生条目；无响应期间，同键 CLI 报在办且不改索引，另一 CLI 可编辑纯元数据。
- 同一条目经只读原件服务验真才确认；主索引保全另一 CLI 的编辑，重复提交保持索引原字节，改参同键拒绝，原生导入仅一次且没有发布 Eagle 固定索引。
