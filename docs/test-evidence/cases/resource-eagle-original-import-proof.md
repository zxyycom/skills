### Case RESOURCE-EAGLE-ORIGINAL-IMPORT-PROOF-001: 原件流验证导入回读和未结复用

Tests:
- `test:4e46d8a58d2c363bfce08cd70c317975d956b1396753c3d9c7be7d4be4ed56d2`
- `test:a9ebf8f1f8dc16e6ca489a8121109bfb9eb3b8ea943eb13406b19bb76efd6467`

Tags:
- `resource-records`

Contract:
- 导入回读和唯一未结候选都核对同库、条目、登记标记、可信原名和完整摘要，不能退回官方元数据的 `file://` 路径；未验真不重导。

Proves:
- 合成 Add 回执之后按 ID 从 transport 替身读取合成原件字节，登记名优先于替身返回的 basename；摘要不符不会确认导入，库内源在 Add 和原件读取之前拒绝。该层不证明 HTTP 帧或真实 SDK。
- 未结候选由登记标记发现再按 ID 读取；只有旧备注缺失登记名时回退到安全 basename；原名或摘要不符不调用 Add，也不允许重导。
