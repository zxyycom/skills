"use strict";

const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const { EventEmitter } = require("node:events");
const fs = require("node:fs/promises");
const { createRequire } = require("node:module");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");

const tools = path.resolve(__dirname, "../..");

async function scratch(t) {
  const root = await fs.mkdtemp(
    path.join(await fs.realpath(os.tmpdir()), "rr-plugin-")
  );
  t.after(async () => await fs.rm(root, { recursive: true, force: true }));
  const library = path.join(root, "test.library");
  await fs.mkdir(library);
  return { root, library };
}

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
            watch: () => {
              watches++;
              return watcher;
            }
          }
        : undefined
  );
  watcher.close = () => {
    closes++;
  };
  const status = {};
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
  watcher.emit("error", new Error("synthetic watch failure"));
  assert.match(status.textContent, /监听已停止.*对账.*不要重发/u);
  await lifecycle.create(plugin);
  lifecycle.exit();
  assert.equal(watches, 1);
  assert.equal(closes, 1);
});

const seed = "rr-fixed-trial-seed-resource-records-eagle-fixture";
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

function envelope(itemId, parent) {
  const manifest = {
    schemaVersion: 1,
    libraryId: "fixed-index-trial",
    resources: [],
    relations: []
  };
  const payload = { itemId, parent, seedTag: seed, manifest };
  return JSON.stringify({
    format: "resource-records-fixed-index-v1",
    sha256: sha(JSON.stringify(payload)),
    payload
  });
}

async function trialOffer(root, library, prior) {
  const dir = await fs.mkdtemp(path.join(root, "resource-records-eagle-"));
  const request = path.join(dir, "replace-request.json");
  const next = envelope("FIXED", prior);
  await fs.writeFile(path.join(dir, "fixed-index.json"), next);
  await fs.writeFile(
    request,
    JSON.stringify({
      format: "resource-records-eagle-trial-v1",
      itemId: "FIXED",
      seedTag: seed,
      library,
      prior,
      next: sha(next),
      missingSource: false,
      expiresAt: Date.now() + 30_000
    })
  );
  return { dir, request, next };
}

test("trial lifecycle", { timeout: 5000 }, async (t) => {
  const { root, library } = await scratch(t);
  const original = path.join(library, "original.json");
  const old = envelope(null, null);
  await fs.writeFile(original, old);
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
  const pending = submit();
  await started.promise;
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
