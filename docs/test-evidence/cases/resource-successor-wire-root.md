### Case RESOURCE-SUCCESSOR-WIRE-ROOT-001: 后继重试身份只采信请求声明的相对根

Tests:
- `test:77ad44e6de5af9c054cdede37c907fb06a3e9866d8415299b7a016667002bb80`

Tags:
- `resource-records`

Contract:
- 后继操作的路径根来自请求级声明，不接受绝对根或操作级根伪造。

Proves:
- 同一后继操作在省略根与声明 `media/inputs` 时，序列化只相差请求声明的路径根；绝对根和操作内部伪造字段均拒绝。
