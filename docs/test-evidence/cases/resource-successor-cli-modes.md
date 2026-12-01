### Case RESOURCE-SUCCESSOR-CLI-MODES-001: 静态、绑定预览与应用在命令边界分开

Tests:
- `test:8fb7650aaed44d812dbdaddbdb630da1cff9bb4c09b3cdae3b8acbb5685962f9`

Tags:
- `resource-records`

Contract:
- 静态检查不依赖库；绑定预览必须有目标，后继应用必须有格式正确的计划摘要。

Proves:
- 真实子进程返回不同的参数或领域错误码；错误调用不创建目标，Markdown 不冒充支持 Eagle 计划，缺固定索引身份时 Eagle 绑定停止。
