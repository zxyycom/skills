### Case RECORD-SELECTED-SOURCE-SAFETY-001: Decision 局部同步拒绝外部链接及非法 UTF-8

Tests:
- `test:24de36044bea2f8c8d2801881ff10e4e2522585a9be52f6f9c1272685d331086`
- `test:ddc6bc32caf655dc4e099bea61603c6cf6a1b4b8cdf8a06cf0ee7a8180daabab`

Tags:
- `decision-records`

Contract:
- Decision selected sync 不能同步外部符号链接或非法 UTF-8 来源。

Proves:
- 真实 Unix CLI 对普通源 selected sync 成功，将源替换为外部链接后返回安全类错误，索引和外部正文保持。
- 独立的 selected sync 对非法 UTF-8 返回编码类错误，保持索引和源字节。
