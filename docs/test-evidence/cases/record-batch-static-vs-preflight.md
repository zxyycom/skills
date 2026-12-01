### Case RECORD-BATCH-STATIC-VS-PREFLIGHT-001: 静态通过不证明目标存在

Tests:
- `test:c82dcea8ca29bd5754278eb23aea1adca4852af72cac505b8f78d41caad839f9`

Tags:
- `record-rust`

Contract:
- 缺省模式验证请求结构而非现存对象，只有单个适用动作可预演。

Proves:
- 两域真实 CLI 静态通过指向不存在身份的 rename，同一输入预演失败并保持领域目录未创建；多动作及不支持预演的 discard 返回退出 2。
