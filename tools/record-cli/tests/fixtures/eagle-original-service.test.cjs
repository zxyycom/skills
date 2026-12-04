"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { webcrypto } = require("node:crypto");
const { channel } = require("node:diagnostics_channel");
const { performance } = require("node:perf_hooks");
const { serve } = require("../../eagle-replace-service/service.cjs");
const { plainPath } = require("../../eagle-replace-service/paths.cjs");
const replacement = require("../../eagle-replace-service/replace.cjs");
const { challenge, post, postRaw } = require("./eagle-loopback-http.cjs");
const { scratch } = require("./eagle-plugin-fixture.cjs");
const CASE = { timeout: 90000 };
const HTTP_CASE = { timeout: 5000 };
const TOKEN = "a".repeat(42) + "A";

function mockPreparedReplacement(t) {
  t.mock.method(replacement, "prepareReplacement", async (item, { sourcePath }) => ({
    invoke: () => item.replaceFile(sourcePath),
    file: { async close() {} }
  }));
}

test(
  "automatic loopback listener answers the unauthenticated session proof challenge",
  HTTP_CASE,
  async (t) => {
    const library = path.resolve("A.library");
    const listener = await serve({ library: { path: library } }, 0,
      { token: TOKEN, libraryPath: library, mode: "read" },
      { active: () => true, invalidate() {}, writeGate: { busy: false } });
    t.after(() => listener.abort());
    const nonce = "01".repeat(32);
    const key = await webcrypto.subtle.importKey(
      "raw", Buffer.from(TOKEN, "ascii"), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]
    );
    const message = Buffer.from(`resource-records-companion/v1:${listener.port}:${nonce}`, "ascii");
    const expected = Buffer.from(await webcrypto.subtle.sign("HMAC", key, message)).toString("hex");
    const response = await challenge(listener.port, nonce);
    assert.equal(response.code, 200);
    assert.equal(response.headers["content-type"], "text/plain");
    assert.equal(response.headers["content-length"], "64");
    assert.equal(response.headers.connection, "keep-alive");
    assert.equal(response.body.toString("ascii"), expected);
  }
);

test(
  "the service rejects an invalid credential, another library and a write in read mode before SDK lookup",
  HTTP_CASE,
  async (t) => {
    const root = path.resolve("fixture");
    const library = path.join(root, "test.library");
    const invalid = "b" + TOKEN.slice(1);
    const lookups = [];
    let revoked = false;
    const eagle = {
      library: { path: library },
      item: {
        async getById(id) {
          lookups.push(id);
        }
      }
    };
    const listener = await serve(
      eagle,
      0,
      { token: TOKEN, libraryPath: library, mode: "read" },
      {
        active: () => true,
        invalidate: () => {
          revoked = true;
        },
        writeGate: { busy: false }
      }
    );
    t.after(() => listener.abort());
    const { port } = listener;
    const item = { libraryPath: library, itemId: "A" };
    const unauthorized = await post(port, invalid, "/v1/original", item);
    assert.equal(unauthorized.code, 401);
    assert.equal(unauthorized.body.status, "rejected");
    assert.equal(Object.hasOwn(unauthorized.body, "diagnostic"), false);
    assert.equal(
      (await post(port, TOKEN, "/v1/original", { ...item, libraryPath: root }))
        .code,
      409
    );
    const deniedWrite = await post(port, TOKEN, "/v2/replace", {
      ...item,
      sourcePath: path.join(root, "candidate.bin")
    });
    assert.equal(deniedWrite.code, 403);
    assert.equal(deniedWrite.body.status, "not_invoked");
    assert.equal(deniedWrite.body.diagnostic.stage, "session");
    assert.equal(deniedWrite.body.diagnostic.code, "READ_ONLY");
    assert.deepEqual(lookups, []);
    assert.equal(
      revoked,
      false,
      "Denied requests must not revoke an otherwise valid session"
    );
  }
);

test(
  "a lookup returning after the replacement preparation deadline is refused before SDK entry",
  HTTP_CASE,
  async (t) => {
    const library = path.resolve("A.library");
    const sourcePath = path.resolve("candidate.bin");
    const enteredLookup = Promise.withResolvers();
    const lookupResult = Promise.withResolvers();
    let now = 100;
    t.mock.method(performance, "now", () => now);
    mockPreparedReplacement(t);
    const replaceFile = t.mock.fn(async () => {});
    const listener = await serve({
      library: { path: library },
      item: {
        getById() {
          enteredLookup.resolve();
          return lookupResult.promise;
        }
      }
    }, 0, { token: TOKEN, libraryPath: library, mode: "read-write" }, {
      active: () => true,
      invalidate() {},
      writeGate: { busy: false }
    });
    t.after(() => {
      lookupResult.resolve(undefined);
      listener.abort();
    });
    const pending = post(listener.port, TOKEN, "/v2/replace", {
      libraryPath: library,
      itemId: "A",
      sourcePath
    });
    await Promise.race([
      enteredLookup.promise,
      pending.then(() => assert.fail("The request never reached lookup"))
    ]);
    now += 6001;
    lookupResult.resolve({ id: "A", replaceFile });
    const response = await pending;
    assert.equal(response.code, 500);
    assert.equal(response.body.status, "not_invoked");
    assert.equal(response.body.diagnostic.stage, "lookup");
    assert.equal(response.body.diagnostic.code, "PREPARATION_TIMEOUT");
    assert.equal(replaceFile.mock.callCount(), 0);
  }
);

test(
  "the legacy replace route refuses a valid read-write caller before SDK lookup",
  HTTP_CASE,
  async (t) => {
    const library = path.resolve("A.library");
    const sourcePath = path.resolve("candidate.bin");
    const getById = t.mock.fn();
    const listener = await serve({
      library: { path: library },
      item: { getById }
    }, 0, { token: TOKEN, libraryPath: library, mode: "read-write" }, {
      active: () => true,
      invalidate() {},
      writeGate: { busy: false }
    });
    t.after(() => listener.abort());
    const response = await post(listener.port, TOKEN, "/v1/replace", { libraryPath: library, itemId: "A", sourcePath });
    assert.equal(response.code, 409);
    assert.equal(response.body.status, "not_invoked");
    assert.equal(response.body.diagnostic.code, "PROTOCOL_MISMATCH");
    assert.equal(getById.mock.callCount(), 0);
  }
);

test(
  "disconnecting an original read during SDK lookup releases the same target for replacement",
  HTTP_CASE,
  async (t) => {
    const library = path.resolve("A.library");
    const target = { libraryPath: library, itemId: "A" };
    const replacementRequest = { ...target, sourcePath: path.resolve("candidate.bin") };
    const reader = new AbortController();
    const enteredLookup = Promise.withResolvers();
    const stalledLookup = Promise.withResolvers();
    const readDisconnected = Promise.withResolvers();
    mockPreparedReplacement(t);
    const replacements = [];
    const item = { id: "A", replaceFile: (sourcePath) => { replacements.push(sourcePath); } };
    const getById = t.mock.fn(() => item);
    getById.mock.mockImplementationOnce(() => {
      enteredLookup.resolve();
      return stalledLookup.promise;
    }, 0);
    const listener = await serve({ library: { path: library }, item: { getById } }, 0,
      { token: TOKEN, libraryPath: library, mode: "read-write" },
      { active: () => true, invalidate() {}, writeGate: { busy: false } });
    // Wait for the server's close, not just the client's abort exception.
    const requests = channel("http.server.request.start");
    const observe = ({ request, response }) => {
      if (request.socket.localPort === listener.port && request.url === "/v1/original") {
        response.once("close", readDisconnected.resolve);
      }
    };
    requests.subscribe(observe);
    t.after(() => {
      requests.unsubscribe(observe);
      reader.abort();
      stalledLookup.resolve(undefined);
      listener.abort();
    });

    const disconnected = assert.rejects(
      postRaw(listener.port, TOKEN, "/v1/original", target, reader.signal),
      { name: "AbortError" }
    );
    await Promise.race([
      enteredLookup.promise,
      disconnected.then(() => assert.fail("Original read never reached SDK lookup"))
    ]);
    const offer = () => post(listener.port, TOKEN, "/v2/replace", replacementRequest);
    const busy = await offer();
    assert.equal(busy.code, 409);
    assert.equal(busy.body.diagnostic.code, "BUSY");

    reader.abort();
    await Promise.all([disconnected, readDisconnected.promise]);
    assert.deepEqual(await offer(), { code: 202, body: { status: "submitted" } });
    assert.deepEqual(replacements, [replacementRequest.sourcePath]);
  }
);

test(
  "a synchronous SDK throw yields an unknown replacement receipt",
  HTTP_CASE,
  async (t) => {
    const library = path.resolve("A.library");
    const sourcePath = path.resolve("candidate.bin");
    mockPreparedReplacement(t);
    const listener = await serve({
      library: { path: library },
      item: {
        getById: () => ({
          id: "A",
          replaceFile() {
            throw Object.assign(new Error(`SDK entry failed\nBearer ${TOKEN}`), { code: "SDK_THROW" });
          }
        })
      }
    }, 0, { token: TOKEN, libraryPath: library, mode: "read-write" }, {
      active: () => true,
      invalidate() {},
      writeGate: { busy: false }
    });
    t.after(() => listener.abort());
    const response = await post(listener.port, TOKEN, "/v2/replace", { libraryPath: library, itemId: "A", sourcePath });
    assert.deepEqual(response, {
      code: 502,
      body: {
        status: "unknown",
        diagnostic: { stage: "replace-sdk", code: "SDK_THROW", message: "SDK entry failed Bearer [redacted]" }
      }
    });
  }
);

test(
  "paths through a real directory link are rejected",
  CASE,
  async (t) => {
    const { root, library } = await scratch(t);
    const outside = path.join(root, "outside");
    const linked = path.join(library, "linked");
    const plain = path.join(outside, "original.bin");
    const throughLink = path.join(linked, "original.bin");
    await fs.mkdir(outside);
    await fs.writeFile(plain, "original bytes");
    await fs.symlink(
      outside,
      linked,
      process.platform === "win32" ? "junction" : "dir"
    );
    assert.equal(await fs.realpath(throughLink), await fs.realpath(plain));
    await assert.rejects(plainPath(throughLink), /Reparse point rejected|Path resolves through an alias/);
  }
);
