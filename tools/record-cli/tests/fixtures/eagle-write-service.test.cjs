"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const http = require("node:http");
const { createHash } = require("node:crypto");
const { createFixture } = require("./eagle-original-sdk.cjs");

const CASE = { timeout: 90000 };
const OLD = Buffer.alloc(150000, 0xa7);
const NEXT = Buffer.from([0, 255, 4, 14]);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

async function fixture(t) {
  const temp = await fs.realpath(os.tmpdir());
  const root = await fs.mkdtemp(path.join(temp, "eagle-write-fixture-"));
  let f;
  t.after(async () => {
    await f?.controller.stop();
    assert.equal(path.dirname(root), temp);
    assert.equal(await fs.realpath(root), root);
    await fs.rm(root, { recursive: true });
  });
  f = await createFixture(root, { realSettings: false });
  const original = await f.put("A", "original.bin", OLD);
  const sourcePath = path.join(root, "candidate.bin");
  await fs.writeFile(sourcePath, NEXT);
  const body = { libraryPath: f.library, itemId: "A", sourcePath };
  f.eagle.dialog.showMessageBox = async () => ({ response: 1 });
  f.eagle.item.replacement = async (item, source) => {
    assert.equal(source, sourcePath);
    await fs.copyFile(source, item.filePath);
    return true;
  };
  return { ...f, root, original, body };
}

async function start(f, mode = "read-write") {
  await f.controller.start(mode);
  assert.equal(f.controller.state().phase, "running", f.messages.at(-1)?.message);
  const snapshot = await f.settings.read();
  assert.equal(snapshot.session.mode, mode);
  return snapshot;
}

function post(snapshot, value, route = "/v1/replace", headers = {}) {
  const body = Buffer.isBuffer(value) ? value : Buffer.from(JSON.stringify(value));
  let request;
  const response = new Promise((resolve, reject) => {
    request = http.request({
      host: "127.0.0.1", port: snapshot.port, path: route, method: "POST", agent: false,
      headers: {
        authorization: `Bearer ${snapshot.session.token}`,
        "content-type": "application/json", "content-length": body.length, ...headers
      }
    }, async (res) => {
      try {
        const parts = [];
        for await (const chunk of res) parts.push(chunk);
        resolve({ code: res.statusCode, headers: res.headers, bytes: Buffer.concat(parts) });
      } catch (error) { reject(error); }
    });
    request.on("error", reject);
    request.setTimeout(20000, () => request.destroy(new Error("Fixture HTTP timeout")));
    request.end(body);
  });
  return { response, disconnect: () => request.destroy() };
}

async function receipt(request, code, body) {
  const result = await request.response;
  assert.equal(result.code, code);
  assert.equal(result.headers["content-type"], "application/json");
  assert.equal(result.headers["content-length"], String(result.bytes.length));
  assert.equal(result.headers.connection, "close");
  assert.deepEqual(JSON.parse(result.bytes), body);
}

function reached(gate, request) {
  return Promise.race([gate.promise, request.response.then(({ code }) => assert.fail(`Early response: ${code}`))]);
}

const notInvoked = { status: "not_invoked" };
const busy = { ...notInvoked, reason: "busy" };
const applied = { status: "applied" };
const unknown = { status: "unknown" };

test("write authorization is per start and bound to the active library and mode", CASE, async (t) => {
  const f = await fixture(t);
  const answer = Promise.withResolvers();
  const dialog = Promise.withResolvers();
  let prompts = 0;
  f.eagle.dialog.showMessageBox = (options) => { prompts += 1; dialog.resolve(options); return answer.promise; };
  const authorizing = f.controller.start("read-write");
  assert.equal((await dialog.promise).detail, f.library);
  assert.equal(f.controller.state().phase, "authorizing");
  assert.equal((await f.settings.read()).session, null);
  f.switchLibrary(f.other);
  f.switchLibrary(f.library);
  answer.resolve({ response: 1 });
  await authorizing;
  assert.equal(f.controller.state().phase, "stopped");
  assert.equal((await f.settings.read()).session, null);

  f.eagle.dialog.showMessageBox = async () => { prompts += 1; return { response: 0 }; };
  await f.controller.start("read-write");
  assert.equal((await f.settings.read()).session, null);
  const read = await start(f, "read");
  assert.equal(prompts, 2);
  await receipt(post(read, f.body), 403, notInvoked);
  assert.throws(() => f.controller.start("read-write"), /must be stopped/);
  await f.controller.stop();
  f.eagle.dialog.showMessageBox = async () => { prompts += 1; return { response: 1 }; };
  const write = await start(f);
  assert.equal(prompts, 3);
  assert.ok(read.session.id !== write.session.id && read.session.token !== write.session.token, "mode change must rotate credentials");
  await receipt(post(read, f.body), 401, notInvoked);
  assert.equal((await post(write, { libraryPath: f.library, itemId: "A" }, "/v1/original").response).code, 200);
  assert.deepEqual(f.calls, { lookups: ["A"], writes: 0 });

  await f.controller.stop();
  f.eagle.dialog.showMessageBox = async () => { prompts += 1; return { response: 0 }; };
  await f.controller.start("read-write");
  assert.equal(prompts, 4);
  assert.equal((await f.settings.read()).session, null);
});

test("replacement only needs readable old bytes for a guard, which compares the old digest", CASE, async (t) => {
  const f = await fixture(t);
  const session = await start(f);
  // A path the SDK would report but which cannot be opened. The stub can
  // still replace by item identity; unguarded service preflight must not read it.
  f.items.get("A").filePath = path.join(f.library, "unavailable.bin");
  f.eagle.item.replacement = async (item, source) => {
    assert.equal(item.id, "A");
    assert.equal(source, f.body.sourcePath);
    await fs.copyFile(source, f.original);
    return true;
  };
  await receipt(post(session, f.body), 200, applied);
  assert.equal(f.calls.writes, 1);
  assert.deepEqual(await fs.readFile(f.original), NEXT);
  f.items.get("A").filePath = f.original;
  await receipt(post(session, { ...f.body, expectedSha256: sha(OLD) }), 409, notInvoked);
  assert.equal(f.calls.writes, 1);
  assert.deepEqual(await fs.readFile(f.original), NEXT);
  await fs.writeFile(f.original, OLD);
  // A matching source digest is NOT a valid substitute for the old bytes.
  await receipt(post(session, { ...f.body, expectedSha256: sha(NEXT) }), 409, notInvoked);
  assert.equal(f.calls.writes, 1);
  assert.deepEqual(await fs.readFile(f.original), OLD);
  await receipt(post(session, { ...f.body, expectedSha256: sha(OLD) }), 200, applied);
  assert.equal(f.calls.writes, 2);
  assert.deepEqual(await fs.readFile(f.original), NEXT);
  await fs.truncate(f.original, 0);
  await receipt(post(session, { ...f.body, expectedSha256: sha(Buffer.alloc(0)) }), 200, applied);
  assert.equal(f.calls.writes, 3);
  assert.deepEqual(await fs.readFile(f.original), NEXT);
});

test("write preflight rejects other libraries, unsafe sources and unconfirmable originals", CASE, async (t) => {
  const f = await fixture(t);
  const session = await start(f);
  const linked = path.join(f.root, "linked.bin");
  await fs.link(f.original, linked);
  const reparse = path.join(f.root, "junction");
  await fs.symlink(f.other, reparse, process.platform === "win32" ? "junction" : "dir");
  await fs.writeFile(path.join(f.other, "other.bin"), NEXT);
  f.items.set("TRASH", { id: "TRASH", filePath: f.original, isDeleted: true });
  f.items.set("THUMB", { id: "THUMB", filePath: f.original, thumbnailPath: f.original, isDeleted: false });
  f.items.set("ESCAPE", { id: "ESCAPE", filePath: f.body.sourcePath, isDeleted: false });
  f.items.set("MISSING", { id: "MISSING", filePath: path.join(f.library, "gone.bin"), isDeleted: false });
  for (const [extra, code] of [
    [{ expectedSha256: null }, 400],
    [{ expectedSha256: "A".repeat(64) }, 400],
    [{ expectedSha256: sha(OLD), extra: true }, 400],
    [{ sourcePath: undefined }, 400],
    [{ libraryPath: f.other }, 409],
    [{ itemId: "TRASH" }, 404],
    [{ itemId: "UNKNOWN" }, 404],
    [{ itemId: "THUMB", expectedSha256: sha(OLD) }, 400],
    [{ itemId: "ESCAPE", expectedSha256: sha(NEXT) }, 400],
    [{ itemId: "MISSING", expectedSha256: sha(OLD) }, 400],
    [{ sourcePath: f.original }, 409],
    [{ sourcePath: path.join(f.other, "other.bin") }, 409],
    [{ sourcePath: path.join(reparse, "other.bin") }, 400],
    [{ sourcePath: linked }, 400],
    [{ sourcePath: f.root }, 400]
  ]) await receipt(post(session, { ...f.body, ...extra }), code, notInvoked);
  assert.equal(f.calls.writes, 0);
  assert.deepEqual(await fs.readFile(f.original), OLD);
});

test("SDK non-true results and exceptions are unknown despite independently observable bytes", CASE, async (t) => {
  const f = await fixture(t);
  const session = await start(f);
  for (const [outcome, save] of [[false, false], [undefined, true], [1, true], [new Error("SDK exception"), true]]) {
    await fs.writeFile(f.original, OLD);
    f.eagle.item.replacement = async (item, source) => {
      if (save) await fs.copyFile(source, item.filePath);
      if (outcome instanceof Error) throw outcome;
      return outcome;
    };
    await receipt(post(session, f.body), 502, unknown);
    const observed = await post(session, { libraryPath: f.library, itemId: "A" }, "/v1/original").response;
    assert.equal(observed.code, 200);
    assert.equal(sha(observed.bytes), sha(save ? NEXT : OLD));
    assert.deepEqual(await fs.readFile(f.body.sourcePath), NEXT);
  }
  assert.equal(f.calls.writes, 4);
});

test("an SDK lookup that spans a switch never enters the write SDK", CASE, async (t) => {
  const f = await fixture(t);
  const session = await start(f);
  const lookup = Promise.withResolvers();
  const release = Promise.withResolvers();
  f.eagle.item.beforeLookup = () => { lookup.resolve(); return release.promise; };
  const pending = post(session, f.body);
  const disconnected = assert.rejects(pending.response, { code: "ECONNRESET" });
  try {
    await reached(lookup, pending);
    await receipt(post(session, f.body), 409, busy);
    f.switchLibrary(f.other);
    f.switchLibrary(f.library);
  } finally {
    release.resolve();
  }
  await disconnected;
  await f.controller.stop();
  assert.equal(f.calls.writes, 0);
  assert.deepEqual(await fs.readFile(f.original), OLD);
});

for (const interruption of ["client disconnect", "library switch"]) {
  test(`SDK already entered survives ${interruption} without a claimed result or duplicate write`, CASE, async (t) => {
    const f = await fixture(t);
    const session = await start(f);
    const entered = Promise.withResolvers();
    const release = Promise.withResolvers();
    const saved = Promise.withResolvers();
    f.eagle.item.replacement = async (item, source) => {
      entered.resolve();
      await release.promise;
      try { await fs.copyFile(source, item.filePath); } finally { saved.resolve(); }
      return true;
    };
    const pending = post(session, f.body);
    const disconnected = assert.rejects(pending.response, { code: "ECONNRESET" });
    let current = session;
    try {
      await reached(entered, pending);
      if (interruption === "client disconnect") pending.disconnect();
      else {
        f.switchLibrary(f.other);
        f.switchLibrary(f.library);
        await f.controller.stop();
        current = await start(f);
        await receipt(post(session, f.body), 401, notInvoked);
      }
      await disconnected;
      await receipt(post(current, f.body), 409, busy);
    } finally {
      release.resolve();
      if (f.calls.writes > 0) await saved.promise;
    }
    const observed = await post(current, { libraryPath: f.library, itemId: "A" }, "/v1/original").response;
    assert.equal(observed.code, 200);
    assert.equal(sha(observed.bytes), sha(NEXT));
    assert.equal(f.calls.writes, 1);
    assert.deepEqual(await fs.readFile(f.body.sourcePath), NEXT);
  });
}
