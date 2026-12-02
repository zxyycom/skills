### Case DR-INDEX-PAYLOAD-CONSUMPTION-001: 读取所选 pending 不依赖未选 blob

Tests:
- `test:c980cb35ebfa7db4c63e4b7d0c4421a8b3388c8aa3208411e1ab185aea49171a`

Tags:
- `decision-records`

Contract:
- 读取所选 pending blob 不以未选 blob 可读为前提。

Proves:
- 真实 Git 中移除未选对象 blob 后，所选内容仍可读取；直接读取缺失的未选 blob 失败。
