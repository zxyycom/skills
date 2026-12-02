### Case IR-INDEX-PAYLOAD-SCOPE-001: 来源 stage 不读取未选 pending 资源 blob

Tests:
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`

Contract:
- all 与 domain scope 不因未选 pending 资源 blob 不可读而阻断所选刷新，也不替换该未选条目。

Proves:
- 真实 domain stage 暂存所选报告及 owner 资源，未选资源的对象文件已缺失却不阻断操作，其 pending OID 不变。
