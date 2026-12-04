### Case NATIVE-RECORD-QUERY-TEXT-001: 文本匹配与原文 UTF-16 预览

Tests:
- `test:04b5197d280d9e1ca5602a75e4da90251accd6571894f48828d91ac18dd2360c`
- `test:2dd5cfb9f260460fe6bc7ebadaf03e2571c6d94c5b5b58b7f724213f0979e42e`
- `test:5036447766aa136e06dbc1506144875da8dc01a08c35688a215d4cd83cabdf60`
- `test:9815a50e99136096dbc2182a7348b6f9a194ba58f70ce292c5639ca58ca6d845`

Tags:
- `record-rust`

Contract:
- 短语应在单段匹配，all 可跨段；归一化不能改变返回给调用者的原文 UTF-16 坐标，重叠范围先合并再限量。

Proves:
- 固定输入区分 all/phrase 分段语义和宽窄字归一化；NFKC 展开后仍使用原文 UTF-16 范围。
- 多词重叠范围在 1 项和 2 项预算下分别得到明确的截断与完整结果；字符预算切到 emoji 内时保留高代理项的 JSON 转义。
