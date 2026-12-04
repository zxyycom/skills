### Case NATIVE-RECORD-GIT-BATCH-PROTOCOL-001: Git 批量 blob 协议验真与拒绝截断

Tests:
- `test:6ce8a805b32859920ff673c8ba3a33cfb4717df9f62c7f5102f47d0ea9d468cc`
- `test:d7a3396822ebc10790fc524898495a5b2912e2db819eae9b03fc4f73a33ee464`

Tags:
- `record-rust`

Contract:
- 所请求的每个 Git blob 应有完整响应，且内容必须匹配对象身份。

Proves:
- 两种已知 SHA 的有效 blob 响应可读取；同长伪造正文和截断帧均拒绝。
- 独立 SHA-1 碰撞向量触发拒绝。
