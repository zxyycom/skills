### Case RESOURCE-SUCCESSOR-CURRENT-STATUS-001: 明确不启用的后继不等于旧版当前状态未知

Tests:
- `test:c5f3cdf967cfba37ca4b17e783369bc422e80049216c756ed805a9d9b03c6e66`

Tags:
- `resource-records`

Contract:
- 无历史当前版信息时不推断旧版；明确登记为非当前的后继应标记为 false。

Proves:
- 对无当前标识的旧多版资源登记未启用的 V3，核对预览、回执、show 与原卡中可见的未知和 false；启用 V4 后 show 的旧、新当前标记分别为 false、true。
