"use strict";
eagle.onPluginCreate((plugin) => {
  const form = document.querySelector("#settings");
  const { port, mode } = form.elements;
  const save = document.querySelector("#save");
  const start = document.querySelector("#start");
  const stop = document.querySelector("#stop");
  const status = document.querySelector("#status");
  const library = document.querySelector("#library");
  let savedPort;
  let stopped = false;
  function updateStart() {
    start.disabled = !stopped || port.valueAsNumber !== savedPort;
    start.title = stopped && start.disabled ? "请先保存端口。" : "";
  }
  const states = {
    loading: "正在核对设置…",
    stopped: "服务未启动。",
    saving: "正在保存端口…",
    authorizing: "等待本次读写授权…",
    starting: "正在启动服务…",
    running: "服务运行中，仅监听本机。",
    stopping: "服务已撤销，正在清理会话快照…"
  };
  try {
    const { createController } = require(require("node:path").join(plugin.path, "controller.cjs"));
    const controller = createController(eagle, {
      onChange(state, message) {
        const modeLabel = state.mode === "read-write" ? "读写" : "只读";
        status.textContent = message || (state.phase === "running" ? `${modeLabel}${states.running}` : states[state.phase]);
        library.textContent = state.libraryPath ?? "—";
        savedPort = state.port;
        stopped = state.phase === "stopped";
        port.value = String(savedPort);
        port.disabled = mode.disabled = save.disabled = !stopped;
        updateStart();
        stop.disabled = !["authorizing", "starting", "running"].includes(state.phase);
      }
    });
    port.addEventListener("input", updateStart);
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      if (!save.disabled) void controller.savePort(port.valueAsNumber);
    });
    start.addEventListener("click", () => {
      if (!start.disabled) void controller.start(mode.value);
    });
    stop.addEventListener("click", () => { void controller.stop(); });
  } catch {
    status.textContent = "无法加载服务设置或 Eagle 生命周期接口；服务未启动。";
  }
});
