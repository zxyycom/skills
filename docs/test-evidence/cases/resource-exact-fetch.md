### Case RESOURCE-EXACT-FETCH-001: 冻结成员的取件校验原件与缓存

Tests:
- `test:0beda19d20ecca9e896ea246d9a0fe881b35c7ecc4698a3f84f86ac983f0c6af`

Tags:
- `resource-records`

Contract:
- 按确切图包成员取件时，必须校验声明的原件；坏来源不得发布新缓存，坏缓存不得冒充成功或静默覆盖。

Proves:
- Markdown CLI 通过冻结别名取到预期合成字节；另一版源字节被更改后以摘要不符拒绝且不新建缓存；已损坏的别名缓存以摘要不符拒绝且坏字节不被覆盖。
