### Case RESOURCE-SUCCESSOR-WIRE-ROOT-001: 请求根只有一个来源且在重试身份中保留

Tests:
- `test:77ad44e6de5af9c054cdede37c907fb06a3e9866d8415299b7a016667002bb80`

Tags:
- `resource-records`

Contract:
- 带请求键的操作身份使用请求声明的相对原件根；调用者不能在操作内部伪造该字段。

Proves:
- 逐项核对省略和不同显式根对应的操作序列化值，拒绝绝对根和伪造的操作级字段；不把主机路径放入身份。
