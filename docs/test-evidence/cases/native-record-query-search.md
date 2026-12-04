### Case NATIVE-RECORD-QUERY-SEARCH-001: 调查内容搜索的计数、预览与索引错误

Tests:
- `test:2ade2e55bf96f4b34a0a6d177f353a0cfa338dae9d36e4e8e4fe6610e1b14f2a`
- `test:7b59c6c796eaeea22265216147d09cb80753038008d9a74c377e6718eaf0767b`
- `test:c76591b189150aec4cae9de94bb1a6b681a11f38a1265bab90b317ac6a4c08dd`

Tags:
- `record-rust`

Contract:
- 内容搜索区分精确计数与结果预算下界；输入错误须可诊断。

Proves:
- 搜索两份含命中文本的已索引报告，窗口只返回一项，仍报告精确计数 2、扫描完成及预览范围；加上第三个未扫描的索引条目后，计数 2 标为下界且扫描未完成。
- 调查内容搜索接受开头 BOM，按原始内容检查预览和命中范围。另有真实 CLI 对索引中的未配对 surrogate 返回具体错误码、路径和恢复建议。
