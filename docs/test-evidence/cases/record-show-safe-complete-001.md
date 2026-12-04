### Case RECORD-SHOW-SAFE-COMPLETE-001: Decision Show 拒绝选中源的外部符号链接

Tests:
- `test:ddc6bc32caf655dc4e099bea61603c6cf6a1b4b8cdf8a06cf0ee7a8180daabab`

Tags:
- `decision-records`

Contract:
- Decision show 不得通过选中源的符号链接读取外部文件。

Proves:
- 真实 Unix CLI 对普通文件 show 成功；选中源换成外部链接后返回安全类错误，索引、外部正文和符号链接保持。
