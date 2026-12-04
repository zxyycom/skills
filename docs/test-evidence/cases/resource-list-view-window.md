### Case RESOURCE-LIST-VIEW-WINDOW-001: 资源树视图区分分页命中与上下文，JSON 保持机器结果

Tests:
- `test:962bb573102c3ab000883f4e54968643da3488dc671a084ae3b1c3fbe165bff8`

Tags:
- `resource-records`

Contract:
- 树视图中的祖先只是上下文，不增加命中计数；显式 JSON 不被人读视图覆盖。

Proves:
- 限定集合及后代、资源类型和单项窗口，文本树报告总数 2，并按深度显示两层祖先和一项实际命中。
- 同一筛选和窗口下，`--tree --json` 返回机器结果：总数 2、唯一分页记录 `base`、确切引用 `base@v1`，并标明已截断。
