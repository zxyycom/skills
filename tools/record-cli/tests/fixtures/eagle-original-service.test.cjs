"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const http = require("node:http");
const net = require("node:net");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const { createFixture, freePort } = require("./eagle-original-sdk.cjs");
const CASE_TIMEOUT = 90000;

async function sandbox(t, options = { realSettings: false }) {
  const temp = await fs.realpath(os.tmpdir());
  const root = await fs.mkdtemp(path.join(temp, "eagle-original-fixture-"));
  let f;
  t.after(async () => {
    await f?.controller.stop();
    assert.equal(path.dirname(root), temp);
    assert.equal(await fs.realpath(root), root);
    await fs.rm(root, { recursive: true });
  });
  f = await createFixture(root, options);
  return { root, ...f };
}

function request(snapshot, data, headers = {}, route = "/v1/original", consume = collect) {
  const body = Buffer.isBuffer(data) ? data : Buffer.from(JSON.stringify(data));
  const all = {
    host: `127.0.0.1:${snapshot.port}`,
    authorization: `Bearer ${snapshot.session.token}`,
    "content-type": "application/json", "content-length": body.length, ...headers
  };
  const raw = Object.entries(all).flatMap(([name, values]) => [values].flat().flatMap((value) => [name, String(value)]));
  return new Promise((resolve, reject) => {
    const req = http.request({
      host: "127.0.0.1", port: snapshot.port, path: route, method: "POST", agent: false,
      headers: raw
    }, (res) => { void consume(res).then(resolve, reject); });
    req.on("error", reject);
    req.setTimeout(20000, () => req.destroy(new Error("Fixture HTTP timeout")));
    req.end(body);
  });
}

async function collect(res) {
  const chunks = [];
  for await (const chunk of res) chunks.push(chunk);
  return { code: res.statusCode, headers: res.headers, bytes: Buffer.concat(chunks) };
}

async function begin(f) {
  await f.controller.start("read");
  assert.equal(f.controller.state().phase, "running", f.messages.at(-1)?.message);
  const snapshot = await f.settings.read();
  assert.equal(snapshot.session.mode, "read");
  return snapshot;
}

const input = (f, itemId = "A") => ({ libraryPath: f.library, itemId });

test("manual read listener serves exact binary originals and cannot invoke writes", { timeout: CASE_TIMEOUT }, async (t) => {
  const f = await sandbox(t);
  const bytes = Buffer.from([0, 127, 255, 10]);
  const filePath = await f.put("A", "原件 📄 (x)'!.bin", bytes);
  f.items.set("A", { ...f.items.get("A"), thumbnailPath: filePath, noThumbnail: true, name: "Not the basename" });
  await f.put("EMPTY", "empty.bin", Buffer.alloc(0));
  const stopped = await f.settings.read();
  assert.equal(stopped.session, null);
  await assert.rejects(request({ ...stopped, session: { token: "A".repeat(43) } }, input(f)), { code: "ECONNREFUSED" });
  const snapshot = await begin(f);
  const { session } = snapshot;
  assert.equal(session.libraryPath, f.library);
  assert.match(session.id, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  assert.equal(session.token.length, 43);
  assert.equal(Buffer.from(session.token, "base64url").length, 32);
  const response = await request(snapshot, input(f), { "content-type": "application/json; charset=utf-8" });
  assert.equal(response.code, 200);
  assert.deepEqual(response.bytes, bytes);
  assert.equal(response.headers["content-type"], "application/octet-stream");
  assert.equal(response.headers["content-length"], "4");
  assert.equal(response.headers.connection, "close");
  const name = /^attachment; filename\*=UTF-8''([%a-z\d!#$&+.^_`|~-]+)$/i.exec(response.headers["content-disposition"]);
  assert.ok(name, "expected an encoded UTF-8 attachment basename");
  assert.equal(decodeURIComponent(name[1]), path.basename(filePath));
  const empty = await request(snapshot, input(f, "EMPTY"));
  assert.equal(empty.code, 200);
  assert.equal(empty.headers["content-length"], "0");
  assert.equal(empty.bytes.length, 0);
  const source = path.join(f.root, "replacement.bin");
  await fs.writeFile(source, "fixture replacement");
  const legacy = await request(snapshot, { library: f.library, itemId: "A", filePath: source }, {}, "/replace-file");
  assert.equal(legacy.code, 404);
  const refused = await request(snapshot, { ...input(f), sourcePath: source }, {}, "/v1/replace");
  assert.equal(refused.code, 403);
  assert.deepEqual(JSON.parse(refused.bytes), { status: "not_invoked" });
  assert.deepEqual(f.calls, { lookups: ["A", "EMPTY"], writes: 0 });
});

test("HTTP guards reject invalid control messages before looking up an item", { timeout: CASE_TIMEOUT }, async (t) => {
  const f = await sandbox(t);
  await f.put("A", "a.bin", "valid");
  const snapshot = await begin(f);
  const body = input(f);
  const valid = Buffer.from(JSON.stringify(body));
  for (const [data, headers, code] of [
    [body, { host: `localhost:${snapshot.port}` }, 403],
    [body, { host: [`127.0.0.1:${snapshot.port}`, "elsewhere"] }, 403],
    [body, { authorization: "Bearer wrong" }, 401],
    [body, { origin: "null" }, 403],
    [body, { "content-type": "text/plain" }, 415],
    [Buffer.from([0xc0, 0x80]), {}, 400],
    [Buffer.concat([valid, Buffer.alloc(65537 - valid.length, 32)]), {}, 413],
    [{ ...body, sourcePath: "forbidden" }, {}, 400],
    [{ ...body, itemId: "../A" }, {}, 400],
    [{ ...body, libraryPath: "relative" }, {}, 400],
    [{ ...body, libraryPath: path.join(f.root, "a.library") }, {}, 409],
    [{ ...body, libraryPath: f.other }, {}, 409]
  ]) {
    const response = await request(snapshot, data, headers);
    assert.equal(response.code, code);
    assert.equal(response.headers["access-control-allow-origin"], undefined);
    assert.deepEqual(JSON.parse(response.bytes), { status: "rejected" });
  }
  assert.deepEqual(f.calls.lookups, []);
  assert.equal((await request(snapshot, Buffer.concat([valid, Buffer.alloc(65536 - valid.length, 32)]))).code, 200);
});

test("SDK path must identify a live, regular original inside the session library", { timeout: CASE_TIMEOUT }, async (t) => {
  const f = await sandbox(t);
  const inside = await f.put("A", "a.bin", "original");
  const outside = path.join(f.other, "outside.bin");
  await fs.writeFile(outside, "other library");
  const junction = path.join(f.library, "reparse");
  await fs.symlink(f.other, junction, process.platform === "win32" ? "junction" : "dir");
  const linked = path.join(f.library, "hardlink.bin");
  await fs.link(outside, linked);
  for (const [id, fields] of [
    ["OUT", { filePath: outside }],
    ["JUNCTION", { filePath: path.join(junction, path.basename(outside)) }],
    ["HARDLINK", { filePath: linked }],
    ["DIR", { filePath: f.library }],
    ["THUMB", { filePath: inside, thumbnailPath: inside, noThumbnail: false }],
    ["META", { filePath: inside, metadataFilePath: inside }],
    ["TRASH", { filePath: inside, isDeleted: true }],
    ["MISMATCH", { filePath: inside, id: "A" }]
  ]) f.items.set(id, { id, isDeleted: false, ...fields });
  const snapshot = await begin(f);
  for (const id of ["OUT", "JUNCTION", "HARDLINK", "DIR", "THUMB", "META", "TRASH", "MISMATCH", "MISSING"]) {
    const result = await request(snapshot, input(f, id));
    assert.equal(result.code, 404, id);
    assert.deepEqual(JSON.parse(result.bytes), { status: "rejected" });
  }
  assert.equal(f.calls.writes, 0);
});

test("slow media transfer does not block an independent read and is truncated on switch", { timeout: CASE_TIMEOUT }, async (t) => {
  const f = await sandbox(t);
  const movie = await f.put("SLOW", "video.bin", "");
  const file = await fs.open(movie, "r+");
  // Keep the response above loopback buffering while the first client is paused.
  try { await file.truncate(32 * 1024 * 1024); } finally { await file.close(); }
  const bytes = Buffer.from("independent read");
  await f.put("A", "a.bin", bytes);
  const snapshot = await begin(f);
  const opened = Promise.withResolvers();
  const slow = request(snapshot, input(f, "SLOW"), {}, undefined, async (res) => {
    res.once("readable", () => opened.resolve(res)); // Remain paused to apply backpressure.
    await new Promise((resolve) => res.once("close", resolve));
    return res.complete;
  });
  void slow.catch(opened.reject);
  const stream = await opened.promise;
  assert.equal(stream.headers["content-length"], String(32 * 1024 * 1024));
  assert.equal(stream.complete, false);
  const other = await request(snapshot, input(f));
  assert.equal(other.code, 200);
  assert.deepEqual(other.bytes, bytes);
  assert.equal(stream.complete, false);
  f.switchLibrary(f.other);
  stream.resume();
  assert.equal(await slow, false);
  await f.controller.stop();
  assert.equal((await f.settings.read()).session, null);
});

test("asynchronous SDK lookup cannot survive A to B to A; restart rotates credentials", { timeout: CASE_TIMEOUT }, async (t) => {
  const f = await sandbox(t);
  await f.put("A", "a.bin", "fixture");
  const first = await begin(f);
  const lookup = Promise.withResolvers();
  const release = Promise.withResolvers();
  f.eagle.item.beforeLookup = () => { lookup.resolve(); return release.promise; };
  const pending = request(first, input(f));
  const refused = assert.rejects(pending, { code: "ECONNRESET" });
  try {
    await Promise.race([lookup.promise, pending.then(() => assert.fail("SDK lookup did not block the response"))]);
    f.switchLibrary(f.other);
    f.switchLibrary(f.library);
  } finally {
    release.resolve();
  }
  await refused;
  await f.controller.stop();
  assert.equal(f.controller.state().phase, "stopped");
  assert.equal((await f.settings.read()).session, null);
  await assert.rejects(request(first, input(f)), { code: "ECONNREFUSED" });
  const second = await begin(f);
  assert.ok(first.session.id !== second.session.id && first.session.token !== second.session.token, "session did not rotate");
  assert.equal((await request(first, input(f))).code, 401);
  assert.equal((await request(second, input(f))).code, 200);
  f.exit();
  await f.controller.stop();
  assert.equal((await f.settings.read()).session, null);
  await assert.rejects(request(second, input(f)), { code: "ECONNREFUSED" });
});

test("port edits require a stopped service; failed save and bind leave it stopped", { timeout: CASE_TIMEOUT }, async (t) => {
  const f = await sandbox(t);
  const snapshot = await begin(f);
  const another = await freePort();
  assert.throws(() => f.controller.savePort(another), /must be stopped/);
  await f.controller.stop();
  const occupied = net.createServer();
  await new Promise((resolve, reject) => {
    occupied.once("error", reject);
    occupied.listen(0, "127.0.0.1", resolve);
  });
  t.after(() => { occupied.close(); });
  const { port } = occupied.address();
  const write = f.settings.write.bind(f.settings);
  const writeFault = t.mock.method(f.settings, "write", async (next) => {
    await write(next);
    throw new Error("Synthetic error after committing the settings");
  });
  try {
    await f.controller.savePort(port);
  } finally {
    writeFault.mock.restore();
  }
  assert.equal(f.controller.state().phase, "stopped");
  assert.equal(f.controller.state().port, port, "save error must recover the actual saved port");
  assert.match(f.messages.at(-1).message, /保存失败/);
  assert.deepEqual(await f.settings.read(), { port, session: null });
  await f.controller.start("read");
  assert.equal(f.controller.state().phase, "stopped");
  assert.deepEqual(await f.settings.read(), { port, session: null });
  assert.match(f.messages.at(-1).message, /已被占用/);
  await f.controller.savePort(another);
  assert.equal((await f.settings.read()).session, null);
  const restarted = await begin(f);
  assert.equal(restarted.port, another);
  await assert.rejects(request(snapshot, input(f)), { code: "ECONNREFUSED" });
});

test("Windows session file publishes current credentials, clears stale sessions, and rejects malformed settings", {
  timeout: CASE_TIMEOUT, skip: process.platform !== "win32"
}, async (t) => {
  const f = await sandbox(t, { realSettings: true });
  await f.put("A", "a.bin", "fixture");
  const first = await begin(f);
  const diskSession = JSON.parse(await fs.readFile(f.settingsPath, "utf8"));
  assert.ok(diskSession.session.id === first.session.id && diskSession.session.token === first.session.token, "snapshot mismatch");
  await f.controller.stop();
  await f.settings.write(first); // Simulate a former process crashing with a stale snapshot.
  const newPanel = f.newPanel();
  t.after(() => newPanel.stop());
  await newPanel.ready;
  assert.deepEqual(await f.settings.read(), { port: first.port, session: null });
  await assert.rejects(request(first, input(f)), { code: "ECONNREFUSED" });
  assert.deepEqual(await fs.readdir(path.dirname(f.settingsPath)), ["settings.json"]);
  await fs.writeFile(f.settingsPath, "not JSON");
  const blocked = f.newPanel();
  await blocked.ready;
  assert.equal(blocked.state().phase, "blocked");
  assert.equal(await fs.readFile(f.settingsPath, "utf8"), "not JSON");
  assert.throws(() => blocked.start("read"), /must be stopped/);
});

test("Windows settings reject public access and a reparse-point ancestor", {
  timeout: CASE_TIMEOUT, skip: process.platform !== "win32"
}, async (t) => {
  const f = await sandbox(t, { realSettings: true });
  const expected = await fs.readFile(f.settingsPath);
  const icacls = path.join(process.env.SystemRoot ?? "C:\\Windows", "System32", "icacls.exe");
  await promisify(execFile)(icacls, [f.settingsPath, "/grant", "*S-1-1-0:R"], { windowsHide: true });
  const publicFile = f.newPanel();
  await publicFile.ready;
  assert.equal(publicFile.state().phase, "blocked");
  assert.deepEqual(await fs.readFile(f.settingsPath), expected);

  const junction = path.join(f.root, "settings-via-link");
  await fs.symlink(f.localAppData, junction, "junction");
  const { windowsSettings } = require("../../eagle-replace-service/settings.cjs");
  // Remove the broadened ACE to distinguish link rejection from ACL rejection.
  await promisify(execFile)(icacls, [f.settingsPath, "/remove:g", "*S-1-1-0"], { windowsHide: true });
  assert.deepEqual(await f.settings.read(), JSON.parse(expected));
  await assert.rejects(windowsSettings(junction).read(), /Windows settings access failed/);
});
