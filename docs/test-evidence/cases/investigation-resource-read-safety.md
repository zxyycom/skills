### Case IR-RESOURCE-READ-SAFETY-001: 资源安全读取拒绝符号链接祖先和末端

Tests:
- `test:f49360f90a78963e481571b98229e49c2f17e07f78cf5bff66965be9bea4ee2f`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 资源 payload 打开不能通过祖先或末端符号链接访问目标。

Proves:
- Unix 安全打开单元接受普通文件，拒绝指向根内和根外的祖先与末端符号链接；不覆盖竞态、ignored 文件或 Windows。
