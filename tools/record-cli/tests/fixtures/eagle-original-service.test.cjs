"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { randomBytes } = require("node:crypto");
const { performance } = require("node:perf_hooks");
const { serve } = require("../../eagle-replace-service/service.cjs");
const { plainPath } = require("../../eagle-replace-service/paths.cjs");
const { post } = require("./eagle-loopback-http.cjs");
const { scratch } = require("./eagle-plugin-fixture.cjs");
const CASE = { timeout: 90000 };

test(
  "the service rejects an invalid credential, another library and a write in read mode before SDK lookup",
  CASE,
  async (t) => {
    const { root, library } = await scratch(t);
    const token = randomBytes(32).toString("base64url");
    const invalid = (token[0] === "A" ? "B" : "A") + token.slice(1);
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
      { token, libraryPath: library, mode: "read" },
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
    assert.deepEqual(await post(port, invalid, "/v1/original", item), {
      code: 401,
      body: { status: "rejected" }
    });
    assert.equal(
      (await post(port, token, "/v1/original", { ...item, libraryPath: root }))
        .code,
      409
    );
    const deniedWrite = await post(port, token, "/v1/replace", {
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
  { timeout: 5000 },
  async (t) => {
    const library = path.resolve("A.library");
    const token = "a".repeat(42) + "A";
    const enteredLookup = Promise.withResolvers();
    const lookupResult = Promise.withResolvers();
    const realNow = performance.now.bind(performance);
    let clockAdvance = 0;
    t.mock.method(performance, "now", () => realNow() + clockAdvance);
    const listener = await serve({
      library: { path: library },
      item: {
        getById() {
          enteredLookup.resolve();
          return lookupResult.promise;
        }
      }
    }, 0, { token, libraryPath: library, mode: "read-write" }, {
      active: () => true,
      invalidate() {},
      writeGate: { busy: false }
    });
    t.after(() => {
      lookupResult.resolve(undefined);
      listener.abort();
    });
    const pending = post(listener.port, token, "/v1/replace", {
      libraryPath: library,
      itemId: "A",
      sourcePath: path.resolve("candidate.bin")
    });
    await Promise.race([
      enteredLookup.promise,
      pending.then(() => assert.fail("The request never reached lookup"))
    ]);
    clockAdvance = 60_000;
    lookupResult.resolve(undefined);
    const response = await pending;
    assert.equal(response.code, 500);
    assert.equal(response.body.status, "not_invoked");
    assert.equal(response.body.diagnostic.stage, "lookup");
    assert.equal(response.body.diagnostic.code, "PREPARATION_TIMEOUT");
  }
);

test(
  "plain paths pass and paths through a real directory link are rejected",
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
    await plainPath(plain);
    await assert.rejects(plainPath(throughLink));
  }
);
