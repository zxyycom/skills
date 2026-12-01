### Case RESOURCE-EAGLE-FIRST-TITLE-001: 首次创建的标题前提在逐项应用结算

Tests:
- `test:36b78d2feaf00680506a1b0f5ae59cf027c5002598537d2bdeefdddccd1eed5e`

Tags:
- `resource-records`

Contract:
- 静态预检不判断资源是否存在；首次登记原件或创建冻结图包必须显式给标题。失败项不影响已确认前项。

Proves:
- 用同一已绑定夹具分别提交缺标题的首次成员登记、首次图包创建。静态状态为通过且标题前提未查；应用的第一项已生效、第二项在导入或换版前拒绝、第三项未执行。新读端只有第一项记录。
