"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const http = require("node:http");
const { createHash } = require("node:crypto");
const { start } = require("../../eagle-replace-service/service.cjs");
const token = "test_token_0123456789_abcdefghijklmnopqrstuvwxyz";
let port;
function request(data, headers = {}, route = "/replace-file") {
  const body = Buffer.from(
    typeof data === "string" ? data : JSON.stringify(data)
  );
  return new Promise((resolve, reject) => {
    const req = http.request(
      {
        host: "127.0.0.1",
        port,
        path: route,
        method: "POST",
        headers: {
          authorization: `Bearer ${token}`,
          "content-type": "application/json",
          "content-length": body.length,
          ...headers
        }
      },
      (res) => {
        const parts = [];
        res.on("data", (x) => parts.push(x));
        res.on("end", () => {
          const bytes = Buffer.concat(parts);
          resolve({
            code: res.statusCode,
            headers: res.headers,
            bytes,
            body: JSON.parse(bytes)
          });
        });
      }
    );
    req.on("error", reject);
    req.end(body);
  });
}

test("loopback replacement preserves boundaries and reports SDK uncertainty", async (t) => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), "replace-service-"));
  const library = path.join(root, "test.library");
  await fs.mkdir(library);
  const a = path.join(library, "a.png"),
    b = path.join(library, "b.txt"),
    source = path.join(root, "new.bin");
  await fs.writeFile(a, "old-a");
  await fs.writeFile(b, "old-b");
  await fs.writeFile(source, "new");
  const calls = [];
  let result = true;
  let wait;
  let lookupWait;
  let lookupStarted;
  const eagle = {
    library: { path: library },
    item: {
      async getById(id) {
        if (lookupWait) {
          lookupStarted();
          await lookupWait;
        }
        const target = { A: a, B: b }[id];
        if (!target) return null;
        return {
          id,
          isDeleted: false,
          filePath: target,
          async replaceFile(file) {
            calls.push(id);
            if (wait) await wait;
            if (result === "throw") throw new Error("sdk failure");
            await fs.copyFile(file, target);
            return result;
          }
        };
      }
    }
  };
  assert.throws(() => start(eagle, "short"));
  const server = await start(eagle, token, 0);
  port = server.address().port;
  t.after(async () => {
    if (server.listening) await new Promise((resolve) => server.close(resolve));
    await fs.rm(root, { recursive: true, force: true });
  });
  const digest = createHash("sha256").update("old-a").digest("hex");
  const extended = (p) => (process.platform === "win32" ? `\\\\?\\${p}` : p);
  const req = {
    library: extended(library),
    itemId: "A",
    filePath: extended(source),
    expectedSha256: digest
  };
  let r = await request(req);
  assert.equal(r.code, 200);
  assert.deepEqual(r.body, { status: "replaced" });
  assert.equal(+r.headers["content-length"], r.bytes.length);
  assert.equal(await fs.readFile(a, "utf8"), "new");
  result = undefined;
  r = await request({ library, itemId: "B", filePath: source });
  assert.equal(r.code, 202);
  assert.deepEqual(r.body, { status: "unconfirmed" });
  assert.equal(await fs.readFile(b, "utf8"), "new");
  result = "throw";
  r = await request({ library, itemId: "A", filePath: source });
  assert.equal(r.code, 202);
  assert.deepEqual(r.body, { status: "unconfirmed" });
  const before = calls.length;
  for (const [data, headers, route, code] of [
    [req, { authorization: "Bearer wrong" }, undefined, 401],
    [req, { origin: "http://localhost" }, undefined, 403],
    [req, {}, "/other", 404],
    [req, { "content-type": "text/plain" }, undefined, 415],
    [{ ...req, expectedSha256: "0".repeat(64) }, {}, undefined, 409],
    [{ ...req, filePath: a }, {}, undefined, 400],
    [{ ...req, filePath: "\\\\server\\share\\file" }, {}, undefined, 400],
    [
      { ...req, filePath: "\\\\?\\UNC\\server\\share\\file" },
      {},
      undefined,
      400
    ],
    [{ ...req, filePath: "\\\\.\\C:\\file" }, {}, undefined, 400],
    ["{".repeat(8193), {}, undefined, 413],
    [{ ...req, itemId: "missing" }, {}, undefined, 404]
  ]) {
    r = await request(data, headers, route);
    assert.equal(r.code, code);
  }
  assert.equal(calls.length, before);
  let release;
  wait = new Promise((resolve) => {
    release = resolve;
  });
  result = true;
  const first = request({ library, itemId: "A", filePath: source });
  while (calls.length === before)
    await new Promise((resolve) => setTimeout(resolve, 5));
  r = await request({ library, itemId: "B", filePath: source });
  assert.equal(r.code, 409);
  release();
  assert.equal((await first).code, 200);
  wait = null;
  let resumeLookup;
  lookupWait = new Promise((resolve) => {
    resumeLookup = resolve;
  });
  const started = new Promise((resolve) => {
    lookupStarted = resolve;
  });
  const pending = request({ library, itemId: "A", filePath: source });
  await started;
  const closing = new Promise((resolve) => server.close(resolve));
  resumeLookup();
  assert.equal((await pending).code, 409);
  await closing;
  assert.equal(calls.length, before + 1);
});
