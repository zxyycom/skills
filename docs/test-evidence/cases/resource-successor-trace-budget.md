### Case RESOURCE-SUCCESSOR-TRACE-BUDGET-001: 继承的终端证据遵守唯一节点预算

Tests:
- `test:316fca1ba66466cc6f01cfea960b6f421b133be6cbe6d6ade5e944c32f6cdf65`

Tags:
- `resource-records`

Contract:
- 沿原件出处查询输入会消费原端点节点，但证据终端本身不是登记节点。

Proves:
- 继承引用以预算 1 截断、预算 2 返回旧端点的终端证据；直接查旧端点仅消费 1 个节点、不截断。
