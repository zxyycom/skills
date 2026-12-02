### Case INVESTIGATION-SNAPSHOT-DUPLICATE-STATE-001: 调查索引 metadata 与 sourcePath

Tests:
- `test:45f8d1ac72065e376f8df03fba4a2547bcb71b8dcbbb9e0ff76f4c6614844ad7`
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- 调查索引 metadata 为严格空对象，entry 的 sourcePath 独立于 ID 用于定位报告。

Proves:
- 原生解析验证有效空 metadata 通过、非空 metadata 拒绝。
- 真实 domain 选择索引声明的语义文件名 add.md，并暂存对应 owner 的新资源。
