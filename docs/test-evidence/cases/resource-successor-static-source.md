### Case RESOURCE-SUCCESSOR-STATIC-SOURCE-001: 静态后继预检固定所交字节而不分配结果引用

Tests:
- `test:8b28c271270e68426a5e6f9fa966e43a642a437b699bcad24aeff323bc7b317d`

Tags:
- `resource-records`

Contract:
- 静态预检可在库不可用时核对本次所交文件，但不能分配后继引用或提供绑定计划摘要。

Proves:
- 真实 `resource-record` 对不存在的 Eagle 库做一次多成员版本换件静态预检，返回与已知文件字节一致的摘要，不返回结果 ref 或 planDigest。
