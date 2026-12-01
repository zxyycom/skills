"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { createHash } = require("node:crypto");

const protocol = "resource-records-eagle-trial-v2";
const indexFormat = "resource-records-fixed-index-v1";
const hashPattern = /^[a-f0-9]{64}$/;
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

// Rust canonicalize may return an extended-length local-drive path on Windows.
const extendedPrefix = String.fromCharCode(92, 92, 63, 92);
function normal(value) {
  if (value.startsWith(extendedPrefix)) {
    value = value.slice(4);
    if (value.slice(0, 4).toLowerCase() === "unc" + String.fromCharCode(92)) {
      value = String.fromCharCode(92, 92) + value.slice(4);
    }
  }
  return path.resolve(value).toLowerCase();
}
function inside(file, root) {
  const relative = path.relative(normal(root), normal(file));
  return (
    relative !== "" &&
    relative !== ".." &&
    !relative.startsWith(".." + path.sep) &&
    !path.isAbsolute(relative)
  );
}
function ensure(ok, reason) {
  if (!ok) throw new Error(reason);
}
async function approvedLibrary(approved) {
  ensure(
    path.isAbsolute(approved) &&
      path.basename(approved).toLowerCase() === "test.library",
    "必须输入获准 test.library 的绝对路径"
  );
  const active = eagle.library.path;
  ensure(
    typeof active === "string" &&
      path.isAbsolute(active) &&
      normal(active) === normal(approved),
    "当前活动库不是获准测试库"
  );
  const real = await fs.realpath(approved);
  ensure(normal(real) === normal(approved), "测试库路径未使用真实路径");
  return real;
}
async function readFile(file, maxBytes) {
  const stat = await fs.lstat(file);
  ensure(stat.isFile() && stat.size <= maxBytes, "文件类型或大小不符");
  return { bytes: await fs.readFile(file), modified: stat.mtimeMs };
}
const indexLimit = 128 * 1024 * 1024;
const validId = (id) =>
  typeof id === "string" && /^[a-z0-9_-]{1,128}$/i.test(id);
const validHash = (value) =>
  typeof value === "string" && hashPattern.test(value);
function checkRequest(req, binding, library) {
  ensure(
    req?.format === protocol,
    "试验协议不匹配，请使用配套版本的 CLI 和试验插件"
  );
  ensure(
    req.itemId === binding.id && req.seedTag === binding.seed,
    "请求 ID 或 seed 与初始化回执不符"
  );
  ensure(
    typeof req.library === "string" && normal(req.library) === normal(library),
    "请求库与获准库不符"
  );
  ensure(validHash(req.prior) && validHash(req.next), "请求摘要无效");
  ensure(typeof req.missingSource === "boolean", "试验模式无效");
}

async function readRequest(input, binding, library) {
  ensure(
    path.isAbsolute(input) && path.basename(input) === "replace-request.json",
    "需要 CLI 输出的请求文件"
  );
  const request = await fs.realpath(input);
  const dir = path.dirname(request);
  ensure(
    normal(request) === normal(input) &&
      !inside(request, library) &&
      path.basename(dir).startsWith("resource-records-eagle-"),
    "请求不在专用库外暂存目录"
  );
  const { bytes, modified } = await readFile(request, 8192);
  const now = Date.now();
  const deadline = Math.min(now, modified) + 120_000;
  ensure(now < deadline, "请求已经超时");
  const req = JSON.parse(bytes.toString("utf8"));
  checkRequest(req, binding, library);
  return { dir, req, deadline };
}

async function verifiedPayload(file, digest, seed) {
  const { bytes } = await readFile(file, indexLimit);
  ensure(hash(bytes) === digest, "索引字节与预期摘要不符");
  const index = JSON.parse(bytes.toString("utf8"));
  const payload = index.payload;
  ensure(
    index.format === indexFormat &&
      payload?.seedTag === seed &&
      payload.manifest?.libraryId === "fixed-index-trial",
    "索引不是本轮试件"
  );
  return payload;
}

async function prepareSdkCall(binding, req, library) {
  const target = await eagle.item.getById(binding.id);
  ensure(
    target?.id === binding.id &&
      !target.isDeleted &&
      target.ext === "json" &&
      target.tags?.includes(binding.seed),
    "固定条目缺失或身份不符"
  );
  const replace = target.replaceFile;
  ensure(
    typeof replace === "function",
    "Eagle SDK 缺少可调用的 replaceFile；未发起替换"
  );
  const original = await fs.realpath(target.filePath);
  ensure(
    inside(original, library) &&
      path.extname(original).toLowerCase() === ".json",
    "原件不在获准库内"
  );
  await verifiedPayload(original, req.prior, binding.seed);
  return replace.bind(target);
}

async function replacementSource(dir, req, binding) {
  const source = path.join(dir, "fixed-index.json");
  const payload = await verifiedPayload(source, req.next, binding.seed);
  ensure(
    payload.itemId === binding.id && payload.parent === req.prior,
    "待替换索引 ID 或旧摘要不符"
  );
  if (!req.missingSource) return source;
  const missing = path.join(dir, "intentionally-missing.json");
  await fs.lstat(missing).then(
    () => {
      throw new Error("失败试验的来源必须不存在");
    },
    (error) => {
      if (error.code !== "ENOENT") throw error;
    }
  );
  return missing;
}

async function invokeSdk(replace, source) {
  try {
    const returned = await replace(source);
    const returnedType = returned === null ? "null" : typeof returned;
    const outcome =
      returned === false
        ? "rejected"
        : returned === true
          ? "returned-true"
          : "non-boolean";
    return { outcome, returnedType };
  } catch (error) {
    let errorCode = "NO_CODE";
    try {
      const code = error?.code;
      if (typeof code === "string" && /^[A-Z][A-Z0-9_]{0,40}$/.test(code))
        errorCode = code;
    } catch {
      // SDK errors may expose an unreadable code property.
    }
    return { outcome: "rejected", errorCode };
  }
}

async function sendReceipt(dir, req, result) {
  const receipt = {
    format: protocol,
    itemId: req.itemId,
    seedTag: req.seedTag,
    next: req.next,
    ...result
  };
  const temp = path.join(dir, "replace-receipt.tmp");
  await fs.writeFile(temp, JSON.stringify(receipt), { flag: "wx" });
  await fs.rename(temp, path.join(dir, "replace-receipt.json"));
  return receipt;
}

async function replaceOnce(binding, input, status) {
  ensure(validId(binding.id), "需要独立输入初始化回执中的固定 ID");
  ensure(
    /^rr-fixed-trial-seed-resource-records-eagle-[a-z0-9_-]+$/i.test(
      binding.seed
    ),
    "Invalid independent seed tag"
  );
  const library = await approvedLibrary(binding.library);
  const { dir, req, deadline } = await readRequest(input, binding, library);
  const argument = await replacementSource(dir, req, binding);
  const replace = await prepareSdkCall(binding, req, library);
  await fs.writeFile(path.join(dir, "replace-claimed"), "", { flag: "wx" });
  await approvedLibrary(binding.library);
  ensure(Date.now() < deadline, "请求已经超时");
  status.textContent = "正在等待 Eagle SDK 结算…";
  try {
    const result = await invokeSdk(replace, argument);
    const receipt = await sendReceipt(dir, req, result);
    status.textContent =
      JSON.stringify(receipt, null, 2) +
      "\n请以 CLI 按同一 ID 回读的字节判定结果。";
  } catch {
    status.textContent =
      "SDK 调用后未能完成结算或发布回执。请按原固定 ID 独立回读原件真实字节，不要重试。";
  }
}

let submitting = false;
eagle.onPluginCreate(() => {
  const form = document.querySelector("#trial");
  const button = document.querySelector("#run");
  const status = document.querySelector("#status");
  button.disabled = submitting;
  form.onsubmit = async (event) => {
    event.preventDefault();
    if (submitting) return;
    submitting = true;
    button.disabled = true;
    try {
      const input = (id) => document.getElementById(id).value.trim();
      const binding = {
        library: input("library"),
        id: input("item-id"),
        seed: input("seed")
      };
      await replaceOnce(binding, input("request"), status);
    } catch (error) {
      status.textContent = "未调用 SDK：" + String(error);
    } finally {
      submitting = false;
      button.disabled = false;
    }
  };
});
