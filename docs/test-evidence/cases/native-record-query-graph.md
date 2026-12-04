### Case NATIVE-RECORD-QUERY-GRAPH-001: 追踪提升上下文并按预算保全完整事件

Tests:
- `test:5f19f3e5e0c354682d047be1ab0c97da576c458d76451c9297067f207dc880f6`
- `test:fa14b21b854b174209d38e20ebaee91f25795f9c18004ddde6ebb58cb0437018`

Tags:
- `record-rust`

Contract:
- 追踪中上下文可在发现真正证据后提升；预算不足时不得返回半个事件。

Proves:
- 固定图核对上下文提升、深度边界和停止诊断；另一组完整事件只有预算足够才进入结果。
