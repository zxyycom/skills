"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const test = require("node:test");
const { scratch, seed, sha, envelope } = require("./eagle-plugin-fixture.cjs");

async function oneWayFixture(t) {
  const { root, library } = await scratch(t);
  const mailbox = path.join(root, "inbox");
  await fs.mkdir(mailbox);
  const original = path.join(library, "index.json");
  const initial = envelope(null, null);
  await fs.writeFile(original, initial);
  const binding = {
    library,
    mailbox,
    libraryId: "fixed-index-trial",
    itemId: "FIXED"
  };
  const calls = [];
  const item = {
    id: "FIXED",
    ext: "json",
    isDeleted: false,
    filePath: original,
    tags: [seed],
    async replaceFile(file) {
      calls.push(file);
      await fs.copyFile(file, original);
    }
  };
  const eagle = {
    library: { path: library },
    item: { getById: async () => item }
  };
  const { replace } = require("../../eagle-fixed-index-service/service.cjs");
  const prior = sha(initial);
  async function offer(header = {}, data = envelope("FIXED", prior)) {
    const dir = await fs.mkdtemp(path.join(mailbox, "rr-set-"));
    await fs.writeFile(path.join(dir, "fixed-index.json"), data);
    const name = path.basename(dir) + ".request";
    const request = path.join(mailbox, name);
    await fs.writeFile(
      request,
      JSON.stringify({
        library,
        libraryId: binding.libraryId,
        itemId: "FIXED",
        prior,
        next: sha(data),
        ...header
      })
    );
    return {
      request,
      run: (enabled = async () => true) =>
        replace(eagle, binding, name, enabled)
    };
  }
  return { original, initial, prior, calls, eagle, item, offer };
}

test("one-way offer guards", async (t) => {
  const { normal } = require("../../eagle-fixed-index-service/protocol.cjs");
  assert.equal(
    normal(String.raw`\\?\D:\Library\Asset.library`, path.win32),
    String.raw`d:\library\asset.library`
  );
  const f = await oneWayFixture(t);
  const next = envelope("FIXED", f.prior);
  for (const [header, data] of [
    [{ library: path.dirname(f.original) + "-other" }, next],
    [{ libraryId: "other" }, next],
    [{ itemId: "OTHER" }, next],
    [{ prior: "a".repeat(64) }, next],
    [{ next: "a".repeat(64) }, next],
    [{ missingSource: true }, next],
    [{}, envelope("OTHER", f.prior)],
    [{}, next.replace('"relations":[]', '"relations": []')]
  ])
    await assert.rejects((await f.offer(header, data)).run());
  // Header and candidate agree; only the live fixed item differs.
  const stale = await f.offer();
  await fs.writeFile(f.original, f.initial + "\n");
  await assert.rejects(stale.run(), /target/);
  assert.equal(await fs.readFile(f.original, "utf8"), f.initial + "\n");
  await fs.writeFile(f.original, f.initial);
  const expired = await f.offer();
  await fs.utimes(expired.request, new Date(0), new Date(0));
  await assert.rejects(expired.run(), /expired/);
  assert.equal(f.calls.length, 0);
  assert.equal(await fs.readFile(f.original, "utf8"), f.initial);
  const valid = await f.offer();
  await valid.run();
  assert.equal(await fs.readFile(f.original, "utf8"), next);
  await fs.writeFile(f.original, f.initial);
  await valid.run();
  assert.equal(f.calls.length, 1);
  assert.equal(await fs.readFile(f.original, "utf8"), f.initial);
});

test("withdrawn one-way offer", async (t) => {
  const f = await oneWayFixture(t);
  for (const reason of ["binding", "withdraw", "switch"]) {
    const entered = Promise.withResolvers();
    const release = Promise.withResolvers();
    const offer = await f.offer();
    let enabled = true;
    f.eagle.item.getById = async () => {
      entered.resolve();
      await release.promise;
      return f.item;
    };
    const pending = offer.run(async () => enabled);
    await entered.promise;
    if (reason === "binding") enabled = false;
    if (reason === "withdraw") await fs.unlink(offer.request);
    if (reason === "switch") f.eagle.library.path += "-other";
    release.resolve();
    await assert.rejects(pending, /unavailable|ENOENT|binding/);
  }
  assert.equal(f.calls.length, 0);
  assert.equal(await fs.readFile(f.original, "utf8"), f.initial);
});
