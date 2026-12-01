"use strict";

const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const fs = require("node:fs/promises");
const { createRequire } = require("node:module");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");

const { scratch, seed, sha, envelope } = require("./eagle-plugin-fixture.cjs");

const tools = path.resolve(__dirname, "../..");

async function load(name, globals, substitute) {
  const filename = path.join(tools, name);
  const actualRequire = createRequire(filename);
  const module = { exports: {} };
  vm.runInNewContext(
    await fs.readFile(filename, "utf8"),
    {
      module,
      require: (id) => substitute?.(id) ?? actualRequire(id),
      ...globals
    },
    { filename }
  );
  return module.exports;
}

test("companion lifecycle", { timeout: 5000 }, async (t) => {
  const { root, library } = await scratch(t);
  const mailbox = path.join(root, "mailbox");
  const configDir = path.join(root, "resource-records");
  await fs.mkdir(mailbox);
  await fs.mkdir(configDir);
  await fs.writeFile(
    path.join(configDir, "eagle-fixed-index-service.json"),
    JSON.stringify({ library, mailbox, libraryId: "fixture", itemId: "FIXED" })
  );

  const watcher = new EventEmitter();
  let watches = 0;
  let closes = 0;
  const service = await load(
    "eagle-fixed-index-service/service.cjs",
    {},
    (id) =>
      id === "node:fs"
        ? {
            watch: (_dir, listener) => {
              watcher.on("change", listener);
              watches++;
              return watcher;
            }
          }
        : undefined
  );
  watcher.close = () => {
    closes++;
  };
  const rejected = Promise.withResolvers();
  const status = {
    set textContent(value) {
      this.text = value;
      if (value.includes("未确认")) rejected.resolve(value);
    },
    get textContent() {
      return this.text;
    }
  };
  const lifecycle = {};
  await load(
    "eagle-fixed-index-service/main.cjs",
    {
      process: { env: { LOCALAPPDATA: root } },
      document: { querySelector: () => status },
      eagle: {
        onPluginCreate: (callback) => {
          lifecycle.create = callback;
        },
        onPluginBeforeExit: (callback) => {
          lifecycle.exit = callback;
        }
      }
    },
    (id) => (path.basename(id) === "service.cjs" ? service : undefined)
  );
  const plugin = { path: path.join(tools, "eagle-fixed-index-service") };
  await Promise.all([lifecycle.create(plugin), lifecycle.create(plugin)]);
  assert.equal(watches, 1);
  assert.match(status.textContent, /已读取独立绑定/u);
  const stem = "rr-set-invalid";
  await fs.mkdir(path.join(mailbox, stem));
  await fs.writeFile(path.join(mailbox, stem + ".request"), "{}");
  watcher.emit("change", "rename", stem + ".request");
  assert.match(await rejected.promise, /binding.*监听仍在运行.*对账/u);
  assert.equal(closes, 0);
  watcher.emit("error", new Error("synthetic watch failure"));
  assert.match(status.textContent, /监听已停止.*对账.*不要重发/u);
  await lifecycle.create(plugin);
  lifecycle.exit();
  assert.equal(watches, 1);
  assert.equal(closes, 1);
});

async function trialOffer(
  root,
  library,
  prior,
  format = "resource-records-eagle-trial-v2"
) {
  const dir = await fs.mkdtemp(path.join(root, "resource-records-eagle-"));
  const request = path.join(dir, "replace-request.json");
  const next = envelope("FIXED", prior);
  await fs.writeFile(path.join(dir, "fixed-index.json"), next);
  await fs.writeFile(
    request,
    JSON.stringify({
      format,
      itemId: "FIXED",
      seedTag: seed,
      library,
      prior,
      next: sha(next),
      missingSource: false
    })
  );
  return { dir, request, next };
}

test("trial lifecycle", { timeout: 5000 }, async (t) => {
  const { root, library } = await scratch(t);
  const original = path.join(library, "original.json");
  const old = envelope(null, null);
  await fs.writeFile(original, old);
  const receiverNow = Date.now() - 250;
  const first = await trialOffer(root, library, sha(old));
  const second = await trialOffer(root, library, sha(old));
  await fs.writeFile(path.join(first.dir, "replace-receipt.tmp"), "occupied");
  const started = Promise.withResolvers();
  const proceed = Promise.withResolvers();
  const calls = [];
  let sdkError;
  const button = {};
  const status = {};
  const listeners = [];
  const form = {
    addEventListener(type, callback) {
      assert.equal(type, "submit");
      listeners.push(callback);
    }
  };
  const fields = { library, "item-id": "FIXED", seed, request: first.request };
  const nodes = { "#trial": form, "#run": button, "#status": status };
  let create;
  await load("eagle-fixed-index-trial/trial.js", {
    Date: { now: () => receiverNow },
    document: {
      querySelector: (id) => nodes[id],
      getElementById: (id) => ({ value: fields[id] })
    },
    eagle: {
      library: { path: library },
      onPluginCreate: (callback) => {
        create = callback;
      },
      item: {
        getById: async () => ({
          id: "FIXED",
          isDeleted: false,
          ext: "json",
          filePath: original,
          tags: [seed],
          replaceFile: async (source) => {
            calls.push(source);
            started.resolve();
            await proceed.promise;
            if (sdkError) throw sdkError;
            await fs.copyFile(source, original);
            return true;
          }
        })
      }
    }
  });
  create();
  const event = { preventDefault() {} };
  const submit = () =>
    Promise.all([
      ...listeners.map((listen) => listen(event)),
      form.onsubmit?.(event)
    ]);
  const expired = await trialOffer(root, library, sha(old));
  const staleTime = new Date(receiverNow - 121_000);
  await fs.utimes(expired.request, staleTime, staleTime);
  const obsolete = await trialOffer(
    root,
    library,
    sha(old),
    "resource-records-eagle-trial-v1"
  );
  for (const [invalid, reason] of [
    [expired, /请求已经超时/u],
    [obsolete, /试验协议不匹配/u]
  ]) {
    fields.request = invalid.request;
    await submit();
    assert.match(status.textContent, reason);
    assert.equal(calls.length, 0);
  }
  fields.request = first.request;
  const pending = submit();
  await Promise.race([
    started.promise,
    pending.then(() => assert.fail(status.textContent))
  ]);
  try {
    fields.request = second.request;
    create();
    assert.equal(button.disabled, true);
    await submit();
  } finally {
    proceed.resolve();
    await pending;
  }
  assert.equal(calls.length, 1);
  assert.equal(await fs.readFile(original, "utf8"), first.next);
  assert.deepEqual((await fs.readdir(second.dir)).sort(), [
    "fixed-index.json",
    "replace-request.json"
  ]);
  await assert.rejects(fs.stat(path.join(first.dir, "replace-receipt.json")), {
    code: "ENOENT"
  });
  assert.match(status.textContent, /SDK 调用.*回执.*回读.*不要重试/u);
  assert.doesNotMatch(status.textContent, /未调用 SDK/u);
  assert.equal(button.disabled, false);

  for (const error of [
    { code: Symbol("INVALID_CODE") },
    {
      get code() {
        throw new Error("unreadable SDK error code");
      }
    }
  ]) {
    sdkError = error;
    const offer = await trialOffer(root, library, sha(first.next));
    const before = calls.length;
    fields.request = offer.request;
    await submit();
    assert.equal(calls.length, before + 1);
    assert.doesNotMatch(status.textContent, /未调用 SDK/u);
    const receipt = JSON.parse(
      await fs.readFile(path.join(offer.dir, "replace-receipt.json"), "utf8")
    );
    assert.equal(receipt.outcome, "rejected");
    assert.equal(receipt.errorCode, "NO_CODE");
    assert.equal(await fs.readFile(original, "utf8"), first.next);
  }
});
