"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { randomBytes } = require("node:crypto");
const { serve } = require("../../eagle-replace-service/service.cjs");
const { plainPath } = require("../../eagle-replace-service/paths.cjs");
const { freePort, post } = require("./eagle-loopback-http.cjs");
const { scratch } = require("./eagle-plugin-fixture.cjs");
const CASE = { timeout: 90000 };

test(
  "the service rejects an invalid credential, another library and a write in read mode before SDK lookup",
  CASE,
  async (t) => {
    const { root, library } = await scratch(t);
    const port = await freePort();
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
      port,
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
    const item = { libraryPath: library, itemId: "A" };
    assert.equal((await post(port, invalid, "/v1/original", item)).code, 401);
    assert.equal(
      (await post(port, token, "/v1/original", { ...item, libraryPath: root }))
        .code,
      409
    );
    assert.deepEqual(
      await post(port, token, "/v1/replace", {
        ...item,
        sourcePath: path.join(root, "candidate.bin")
      }),
      { code: 403, body: { status: "not_invoked" } }
    );
    assert.deepEqual(lookups, []);
    assert.equal(
      revoked,
      false,
      "Denied requests must not revoke an otherwise valid session"
    );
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
