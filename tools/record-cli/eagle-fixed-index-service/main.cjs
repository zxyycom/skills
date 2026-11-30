"use strict";

const path = require("node:path");

let stop;
let closing = false;
eagle.onPluginBeforeExit(() => {
  closing = true;
  stop?.();
});
eagle.onPluginCreate(async (plugin) => {
  const status = document.querySelector("#status");
  if (stop || closing || !path.isAbsolute(process.env.LOCALAPPDATA ?? ""))
    return;
  const config = path.join(
    process.env.LOCALAPPDATA,
    "resource-records",
    "eagle-fixed-index-service.json"
  );
  try {
    const { start } = require(path.join(plugin.path, "service.cjs"));
    stop = await start(eagle, config);
    if (closing) stop();
    status.textContent =
      "后台服务已读取独立绑定；只有同一活动库和固定索引可写。";
  } catch {
    status.textContent = "未启用：缺少有效的本机绑定配置，或路径不可访问。";
  }
});
