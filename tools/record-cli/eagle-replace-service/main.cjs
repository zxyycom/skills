"use strict";

const states = {
  loading: "正在核对设置…",
  stopped: "服务已停止",
  saving: "正在保存端口偏好…",
  authorizing: "等待本次读写授权…",
  starting: "正在启动服务…",
  running: "服务运行中",
  stopping: "会话已撤销，正在清理快照…",
  blocked: "服务不可用"
};
const modes = { read: "只读", "read-write": "读写" };
const darkThemes = ["GRAY", "DARK", "BLUE", "PURPLE"];
const lightThemes = ["LIGHT", "LIGHTGRAY"];
const LONG_WAIT_MS = 15000;

const systemDark = matchMedia("(prefers-color-scheme: dark)");
let eagleTheme;
function applyTheme() {
  const dark = darkThemes.includes(eagleTheme) || (!lightThemes.includes(eagleTheme) && systemDark.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}
systemDark.addEventListener("change", applyTheme);
applyTheme();

if (typeof eagle !== "undefined") {
  eagle.onPluginCreate((plugin) => {
    const status = document.querySelector("#status");
    const notice = document.querySelector("#notice");
    try {
      const { createController } = require(require("node:path").join(plugin.path, "controller.cjs"));
      connectPanel(createController, status, notice);
    } catch {
      status.textContent = states.blocked;
      status.dataset.phase = "blocked";
      notice.textContent = "无法加载插件或 Eagle 生命周期接口。请检查安装后重新加载插件。";
      notice.classList.add("error");
      notice.hidden = false;
    }
  });
}

function connectPanel(createController, status, notice) {
  const form = document.querySelector("#settings");
  const { preference, port, mode } = form.elements;
  const fixedField = document.querySelector("#fixed-field");
  const saveHint = document.querySelector("#save-hint");
  const save = document.querySelector("#save");
  const useAuto = document.querySelector("#use-auto");
  const start = document.querySelector("#start");
  const controls = document.querySelector("#controls");
  const stop = document.querySelector("#stop");
  const backgroundHint = document.querySelector("#background-hint");
  const libraryLabel = document.querySelector("#library-label");
  const library = document.querySelector("#library");
  const permission = document.querySelector("#permission");
  const actualPort = document.querySelector("#actual-port");
  const waiting = document.querySelector("#waiting");
  const itemId = document.querySelector("#item-id");
  const waitingLibrary = document.querySelector("#waiting-library");
  const elapsed = document.querySelector("#elapsed");
  const recovery = document.querySelector("#recovery");
  const replacementFailure = document.querySelector("#replacement-failure");
  const failedReplacement = document.querySelector("#failed-replacement");
  const replacementError = document.querySelector("#replacement-error");
  let savedPreference;
  let currentLibrary;
  let timer;

  const enteredPreference = () => preference.value === "auto" ? "auto" : port.valueAsNumber;
  function updateForm() {
    const fixed = preference.value === "fixed";
    fixedField.hidden = !fixed;
    port.disabled = !fixed;
    const changed = enteredPreference() !== savedPreference;
    saveHint.hidden = !changed;
    start.disabled = form.hidden || changed || !currentLibrary;
    save.disabled = form.hidden || !changed || (fixed && !port.validity.valid);
  }

  function updateWaiting(inFlight) {
    waiting.hidden = !inFlight;
    if (!inFlight) return;
    const ms = Math.max(0, Date.now() - inFlight.startedAt);
    itemId.textContent = inFlight.itemId;
    waitingLibrary.textContent = inFlight.libraryPath;
    elapsed.textContent = `已等待 ${Math.floor(ms / 1000)} 秒`;
    recovery.hidden = ms < LONG_WAIT_MS;
  }

  function updateReplacementState({ inFlight, lastReplacementFailure }) {
    updateWaiting(inFlight);
    replacementFailure.hidden = !lastReplacementFailure;
    if (!lastReplacementFailure) return;
    const { itemId, libraryPath, completedAt, diagnostic } = lastReplacementFailure;
    const label = `${new Date(completedAt).toLocaleString()} · 条目 ${itemId} · ${libraryPath}`;
    const detail = diagnostic.code ? `[${diagnostic.code}] ${diagnostic.message}` : diagnostic.message;
    if (failedReplacement.textContent !== label) failedReplacement.textContent = label;
    if (replacementError.textContent !== detail) replacementError.textContent = detail;
  }

  function renderSession(state) {
    status.dataset.phase = state.phase;
    status.textContent = states[state.phase];
    const running = state.phase === "running";
    libraryLabel.textContent = state.mode ? "会话绑定库" : "当前 Eagle 库";
    library.textContent = state.libraryPath ?? "未打开本地库";
    permission.textContent = running ? modes[state.mode] : "未授权";
    actualPort.textContent = running ? String(state.port) : "未监听";
    notice.classList.toggle("error", state.failure);
    notice.hidden = !state.message;
    notice.textContent = state.message;
  }

  function renderSettings(state) {
    const stopped = state.phase === "stopped";
    const becameVisible = stopped && form.hidden;
    if (savedPreference !== state.portPreference || becameVisible) {
      savedPreference = state.portPreference;
      preference.value = savedPreference === "auto" ? "auto" : "fixed";
      port.value = savedPreference === "auto" ? "" : String(savedPreference);
    }
    form.hidden = !stopped;
    currentLibrary = state.libraryPath;
    useAuto.hidden = !state.portConflict;
    updateForm();
  }

  function render(state) {
    const focused = document.activeElement;
    renderSession(state);
    renderSettings(state);
    const running = state.phase === "running";
    const pending = ["authorizing", "starting"].includes(state.phase);
    controls.hidden = !running && !pending;
    stop.textContent = pending ? "取消启动" : "停止服务";
    backgroundHint.hidden = !running;
    updateReplacementState(state);
    const lostFocus = focused && focused.matches(":disabled, [hidden], [hidden] *");
    if (lostFocus) status.focus();
  }

  const controller = createController(eagle, { onChange: render });
  render(controller.state());
  form.addEventListener("input", updateForm);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!save.disabled) void controller.savePort(enteredPreference());
  });
  useAuto.addEventListener("click", () => { void controller.savePort("auto"); });
  start.addEventListener("click", () => { if (!start.disabled) void controller.start(mode.value); });
  stop.addEventListener("click", () => { void controller.stop(); });

  function showPanel() {
    render(controller.state());
    timer ??= setInterval(() => updateReplacementState(controller.state()), 1000);
  }
  function hidePanel() {
    clearInterval(timer);
    timer = undefined;
  }

  eagle.onPluginShow(showPanel);
  eagle.onPluginHide(hidePanel);
  // Do not register a second onPluginBeforeExit handler. The controller owns revocation.
  window.addEventListener("unload", hidePanel, { once: true });
  eagle.onThemeChanged?.((theme) => {
    eagleTheme = theme;
    applyTheme();
  });
  void Promise.resolve().then(() => eagle.app?.theme).then((theme) => {
    eagleTheme ??= theme;
    applyTheme();
  }).catch(() => {});
  showPanel();
}
