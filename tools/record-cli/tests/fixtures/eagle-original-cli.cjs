"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const http = require("node:http");
const path = require("node:path");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const { scratch, sha } = require("./eagle-plugin-fixture.cjs");
const { createFixture } = require("./eagle-original-sdk.cjs");

const run = promisify(execFile);
const binary = process.argv[2];

function manifest(id, bytes, objectId = "READ-A", filename = "登记原名.png") {
  return {
    schemaVersion: 2, libraryId: id, idHighWater: 0, relations: [], receipts: {},
    currentByLineage: { Asset: "Asset@v1" },
    resources: [{
      id: "Asset", title: "Asset", lineageId: "Asset",
      versions: [{ id: "v1", parent: null,
        snapshot: { title: "Asset", tags: [], collections: [], uses: [], body: "" },
        file: { ref: "Asset@v1", originRef: "Asset@v1", objectId, itemId: objectId, filename,
          sha256: sha(bytes), registrationKey: "fixture-key" }
      }]
    }]
  };
}

async function cli(f, index, libraryId, library, args, code) {
  // Neither environment discovery nor the executable ever sees daily LOCALAPPDATA or a real Bearer.
  const binding = ["--json", "--adapter", "eagle", "--library", library, "--library-id", libraryId,
    "--index-path", index];
  const env = { SystemRoot: process.env.SystemRoot, LOCALAPPDATA: f.localAppData,
    TEMP: f.localAppData, TMP: f.localAppData, EAGLE_REPLACE_TOKEN: "fixture-legacy-value",
    RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID: "FIXED" };
  const out = await run(binary, [...binding, ...args], {
    env,
    // Leave room for companion path/ACL checks on a busy Windows runner.
    timeout: 60000, windowsHide: true
  }).then((r) => ({ ...r, code: 0 }), (e) => {
    if (typeof e.code !== "number") {
      throw new Error(`Fixture CLI ${args[0]} ${e.killed ? "timed out" : "failed to run"} (${e.code ?? e.signal ?? "no status"})`);
    }
    return e;
  });
  assert.equal(out.stderr, "");
  const answer = JSON.parse(out.stdout);
  assert.equal(out.code, code, JSON.stringify(answer));
  assert.equal(answer.ok, code === 0, JSON.stringify(answer));
  return answer.result ?? answer.error;
}

function fetch(f, index, libraryId, library, cache, code) {
  return cli(f, index, libraryId, library, ["fetch", "Asset@v1", "--cache-dir", cache], code);
}

function fixedEnvelope(value) {
  const payload = JSON.stringify({ itemId: "FIXED", parent: null, seedTag: null, manifest: value });
  return `{"format":"resource-records-fixed-index-v1","sha256":"${sha(payload)}","payload":${payload}}`;
}

async function indexReads(f, root, index, bytes) {
  const original = manifest("demo", bytes);
  const envelope = fixedEnvelope(original);
  const fixed = path.join(f.library, "replica.json");
  await fs.writeFile(fixed, envelope);
  f.items.set("FIXED", { id: "FIXED", isDeleted: false, filePath: fixed });
  const from = f.calls.lookups.length;
  const inspection = await cli(f, index, "demo", f.library, ["maintenance", "initialize-index"], 0);
  assert.equal(inspection.itemId, "FIXED");
  assert.equal(inspection.status, "existing");
  assert.equal(inspection.revision, sha(envelope));
  const restored = path.join(root, "restored.json");
  const restore = await cli(f, restored, "demo", f.library, ["restore"], 0);
  assert.equal(restore.local.status, "saved");
  assert.deepEqual(JSON.parse(await fs.readFile(restored, "utf8")), original);
  assert.deepEqual(f.calls.lookups.slice(from), ["FIXED", "FIXED"]);

  // Diagnostic read verifies the fixed document, not only transport success.
  await fs.writeFile(fixed, envelope.replace(/[0-9a-f]{64}/, "0".repeat(64)));
  const diagnostic = await cli(f, index, "demo", f.library, ["maintenance", "initialize-index"], 1);
  assert.match(diagnostic.message, /fixed index payload/);
  assert.deepEqual(f.calls.lookups.slice(from), ["FIXED", "FIXED", "FIXED"]);

  const legacy = fixedEnvelope({ schemaVersion: 1, libraryId: "demo", resources: [], relations: [] });
  await fs.writeFile(fixed, legacy);
  const preview = await cli(f, index, "demo", f.library, ["maintenance", "migrate-index", sha(legacy)], 0);
  assert.equal(preview.status, "ready");
  assert.equal(preview.itemId, "FIXED");
  assert.equal(preview.priorRevision, sha(legacy));
  assert.equal(await fs.readFile(fixed, "utf8"), legacy);
  assert.deepEqual(f.calls.lookups.slice(from), Array(4).fill("FIXED"));

  await unknownFixedRead(f, root, fixed, envelope, original);
}

async function unknownFixedRead(f, root, fixed, envelope, original) {
  // Seed an interrupted publication locally; the read check never issues a write request.
  const receipts = (await fs.readdir(f.localAppData)).filter((name) =>
    name.startsWith(".resource-records-replica-") && name.endsWith(".receipt.json"));
  assert.equal(receipts.length, 1);
  const receipt = path.join(f.localAppData, receipts[0]);
  const state = JSON.parse(await fs.readFile(receipt, "utf8"));
  const digest = sha(envelope);
  assert.equal(state.confirmed.targetSha256, digest);
  const candidate = receipt.replace(/\.receipt\.json$/, `.candidate-${digest}.json`);
  state.pending = { candidate: state.confirmed, expectedTargetSha256: null, unknown: "fixture: interrupted response" };
  state.confirmed = null;
  const pending = JSON.stringify(state);
  await fs.writeFile(candidate, envelope);
  await fs.writeFile(receipt, pending);

  const from = f.calls.lookups.length;
  const output = path.join(root, "reconciled.json");
  const third = fixedEnvelope({ ...original, idHighWater: 1 });
  await fs.writeFile(fixed, third);
  const unresolved = await cli(f, output, "demo", f.library, ["restore"], 1);
  assert.equal(unresolved.index.status, "unknown");
  assert.equal(unresolved.index.candidateSha256, digest);
  assert.ok(unresolved.index.detail.includes(sha(third)));
  await assert.rejects(fs.access(output), { code: "ENOENT" });
  assert.equal(await fs.readFile(receipt, "utf8"), pending);
  assert.equal(await fs.readFile(candidate, "utf8"), envelope);

  await fs.writeFile(fixed, envelope);
  const reconciled = await cli(f, output, "demo", f.library, ["restore"], 0);
  assert.equal(reconciled.index.targetSha256, digest);
  assert.equal(reconciled.local.status, "saved");
  assert.deepEqual(JSON.parse(await fs.readFile(output, "utf8")), original);
  assert.equal(JSON.parse(await fs.readFile(receipt, "utf8")).pending, null);
  await assert.rejects(fs.access(candidate), { code: "ENOENT" });
  assert.deepEqual(f.calls.lookups.slice(from), ["FIXED", "FIXED"]);
}

async function batchReads(f, root, index) {
  const request = path.join(root, "request.yaml");
  const apply = async (operation) => {
    await fs.writeFile(request, `library_id: demo\noperations:\n${operation}\n`);
    const response = await cli(f, index, "demo", f.library, ["batch", "--request-file", request, "--apply"], 0);
    assert.equal(response.operations[0].status, "applied");
  };
  const from = f.calls.lookups.length;
  await apply("- {action: pack-create, ref: Pack@v1, title: Fixture pack, members: [{id: image, target: 'Asset@v1'}]}");
  await apply("- {action: register, target_id: auto, request_id: next-fixture, successor_of: 'Asset@v1', set: {title: Next}}");
  assert.deepEqual(f.calls.lookups.slice(from), ["READ-A", "READ-A"]);
}

async function interruptedFetches(f, root, index, bytes) {
  const { port } = await f.settings.read();
  let respond;
  const server = http.createServer((req) => {
    req.resume();
    req.once("end", () => { void respond(req.socket).catch((error) => req.socket.destroy(error)); });
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", resolve);
  });
  const session = { id: "00000000-0000-4000-8000-000000000001", token: "A".repeat(43), libraryPath: f.library, mode: "read" };
  const cache = path.join(root, "interrupted");
  try {
    for (const [length, body, revoke, error] of [
      [bytes.length + 1, bytes, false, /truncated/],
      [bytes.length, Buffer.concat([bytes, Buffer.from([7])]), false, /exceeds Content-Length/],
      [bytes.length, bytes, true, /session changed/],
    ]) {
      await f.settings.write({ port, session });
      respond = async (socket) => {
        socket.write(`HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/octet-stream\r\nContent-Length: ${length}\r\nContent-Disposition: attachment; filename*=UTF-8''ok.png\r\n\r\n`);
        socket.write(body.subarray(0, 1));
        if (revoke) await f.settings.write({ port, session: null });
        socket.end(body.subarray(1));
      };
      assert.match((await fetch(f, index, "demo", f.library, cache, 1)).message, error);
      assert.deepEqual(await fs.readdir(cache), []);
    }
  } finally {
    await new Promise((resolve) => server.close(resolve));
    await f.settings.write({ port, session: null });
  }
}

async function verify(root) {
  const f = await createFixture(root);
  const cache = path.join(root, "cache");
  const index = path.join(root, "main.json");
  const bytes = Buffer.from([1, 3, 2, 0, 255]);
  await fs.writeFile(index, JSON.stringify(manifest("demo", bytes)));
  const original = await f.put("READ-A", "当前 Eagle 名 💡.png", bytes);
  const upper = path.join(root, "K.library");
  const kelvin = path.join(root, "K.library");
  await fs.rename(f.library, upper);
  await fs.mkdir(kelvin);
  const stat = (name) => fs.stat(name, { bigint: true });
  assert.notEqual((await stat(upper)).ino, (await stat(kelvin)).ino);
  f.library = upper;
  f.eagle.library.path = upper;
  const item = path.join(upper, path.basename(original));
  f.items.get("READ-A").filePath = item;
  await f.controller.start("read");
  try {
    const cold = await fetch(f, index, "demo", f.library, cache, 0);
    assert.equal(cold.cacheStatus, "miss");
    assert.equal(cold.sha256, sha(bytes));
    assert.deepEqual(await fs.readFile(cold.path), bytes);
    assert.deepEqual(f.calls.lookups, ["READ-A"]);

    // Same bytes at a different physical path or logical library are not a cache hit.
    const wrong = await fetch(f, index, "demo", f.other, cache, 1);
    assert.match(wrong.message, /different library/);
    const unicodeWrong = await fetch(f, index, "demo", kelvin, cache, 1);
    assert.match(unicodeWrong.message, /different library/);
    const otherIndex = path.join(root, "other.json");
    await fs.writeFile(otherIndex, JSON.stringify(manifest("other", bytes)));
    const other = await fetch(f, otherIndex, "other", f.library, cache, 0);
    assert.equal(other.cacheStatus, "miss");
    assert.notEqual(other.path, cold.path);

    // Once the service is stopped even SDK lookups are impossible; verified warm cache still works.
    await f.controller.stop();
    const warm = await fetch(f, index, "demo", f.library, cache, 0);
    assert.equal(warm.cacheStatus, "hit");
    assert.equal(warm.path, cold.path);
    const unicodeOffline = await fetch(f, index, "demo", kelvin, cache, 1);
    assert.match(unicodeOffline.message, /service is stopped/);
    const otherItem = path.join(root, "other-item.json");
    await fs.writeFile(otherItem, JSON.stringify(manifest("demo", bytes, "READ-B")));
    const wrongItem = await fetch(f, otherItem, "demo", f.library, cache, 1);
    assert.match(wrongItem.message, /service is stopped/);
    await fs.writeFile(cold.path, "damaged");
    const damaged = await fetch(f, index, "demo", f.library, cache, 1);
    assert.match(damaged.message, /existing copy was not overwritten/);
    assert.equal(await fs.readFile(cold.path, "utf8"), "damaged");
    assert.deepEqual(f.calls.lookups, ["READ-A", "READ-A"]);

    await f.controller.start("read");
    const fresh = path.join(root, "uncached");
    await fs.writeFile(item, "unexpected bytes");
    const badHash = await fetch(f, index, "demo", f.library, fresh, 1);
    assert.match(badHash.message, /SHA-256 mismatch/);
    assert.deepEqual(await fs.readdir(fresh), []);
    await fs.writeFile(item, bytes);
    const alias = `${f.settingsPath}.fixture-hardlink`;
    await fs.link(f.settingsPath, alias);
    try {
      const unsafeSettings = await fetch(f, index, "demo", f.library, fresh, 1);
      assert.match(unsafeSettings.message, /single-link/);
      assert.deepEqual(await fs.readdir(fresh), []);
    } finally {
      await fs.unlink(alias);
    }
    await indexReads(f, root, index, bytes);
    await batchReads(f, root, index);
    assert.equal(f.calls.writes, 0);
  } finally {
    await f.controller.stop();
  }
  await interruptedFetches(f, root, index, bytes);
}

const teardown = [];
scratch({ after(callback) { teardown.push(callback); } })
  .then(({ root }) => verify(root))
  .catch((error) => { console.error(error); process.exitCode = 1; })
  .finally(async () => { for (const callback of teardown) await callback(); });
