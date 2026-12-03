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
const fixedId = "FIXED";
const mediaId = "MEDIA";

function manifest(title) {
  return {
    schemaVersion: 2, libraryId: "demo", idHighWater: 0, relations: [], receipts: {},
    currentByLineage: { Asset: "Asset@v1" },
    resources: [{ id: "Asset", title, lineageId: "Asset", versions: [{ id: "v1", parent: null,
      snapshot: { title, tags: ["fixture"], collections: [], uses: [], body: `Notes: ${title}` },
      file: { ref: "Asset@v1", originRef: "Asset@v1", objectId: mediaId, itemId: mediaId,
        filename: "原件.png", sha256: sha("fixture media"), registrationKey: "fixture-key" }
    }] }]
  };
}

function envelope(value) {
  const payload = JSON.stringify({ itemId: fixedId, parent: null, seedTag: null, manifest: value });
  return `{"format":"resource-records-fixed-index-v1","sha256":"${sha(payload)}","payload":${payload}}`;
}

async function webFixture(library) {
  const item = { id: mediaId, name: "Old display", tags: [], annotation: "Old notes", isDeleted: false };
  let rejectPatch = true;
  let patches = 0;
  const errors = [];
  const server = http.createServer((req, res) => {
    void (async () => {
      let data;
      switch (`${req.method} ${req.url}`) {
        case "GET /api/v2/library/info": data = { path: library }; break;
        case `GET /api/v2/item/get?id=${mediaId}`: data = item; break;
        case "POST /api/v2/item/update": {
          let body = "";
          for await (const chunk of req) body += chunk;
          const patch = JSON.parse(body);
          assert.equal(patch.id, mediaId);
          patches += 1;
          if (rejectPatch) {
            res.writeHead(409, { Connection: "close" });
            res.end(JSON.stringify({ status: "error", message: "fixture display rejection" }));
            return;
          }
          Object.assign(item, patch);
          data = item;
          break;
        }
        default: throw new Error(`unexpected Web API request ${req.method} ${req.url}`);
      }
      const body = JSON.stringify({ status: "success", data });
      res.writeHead(200, { "Content-Length": Buffer.byteLength(body), Connection: "close" });
      res.end(body);
    })().catch((error) => { errors.push(error); res.destroy(); });
  });
  // Never start the CLI unless this substitute owns its built-in Web API endpoint.
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen({ port: 41595, host: "127.0.0.1", exclusive: true }, resolve);
  });
  return { item, get patches() { return patches; }, allowPatch() { rejectPatch = false; },
    async stop() {
      server.closeAllConnections();
      await new Promise((resolve) => server.close(resolve));
      assert.deepEqual(errors, []);
    }
  };
}

async function cli(f, main, args, code) {
  const flags = ["--json", "--adapter", "eagle", "--library", f.library, "--library-id", "demo", "--index-path", main];
  const env = { SystemRoot: process.env.SystemRoot, LOCALAPPDATA: f.localAppData, TEMP: f.localAppData,
    TMP: f.localAppData, RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID: fixedId,
    EAGLE_REPLACE_TOKEN: "legacy-env-token-not-used-by-replacement" };
  // Leave room for companion path/ACL checks on a busy Windows runner.
  const out = await run(binary, [...flags, ...args], { env, timeout: 60000, windowsHide: true })
    .then((r) => ({ ...r, code: 0 }), (e) => {
      if (typeof e.code !== "number") {
        throw new Error(`Fixture CLI ${args[0]} ${e.killed ? "timed out" : "failed to run"} (${e.code ?? e.signal ?? "no status"})`);
      }
      return e;
    });
  assert.equal(out.stderr, "");
  const reply = JSON.parse(out.stdout);
  assert.equal(out.code, code, JSON.stringify(reply));
  assert.equal(reply.ok, code === 0, JSON.stringify(reply));
  return reply.result ?? reply.error;
}

async function verify(root) {
  const f = await createFixture(root);
  const web = await webFixture(f.library);
  try {
    const main = path.join(root, "main.json");
    const first = manifest("First index");
    const second = manifest("Second index");
    const old = envelope(manifest("Old index"));
    const fixed = await f.put(fixedId, "index.json", old);
    await fs.writeFile(main, JSON.stringify(first));
    f.eagle.dialog.showMessageBox = async () => ({ response: 1 });
    let disconnect = false;
    f.eagle.item.replacement = async (item, source) => {
      assert.equal(item.id, fixedId);
      assert.ok(source.startsWith(`${f.localAppData}${path.sep}`));
      assert.equal(await fs.realpath(source), source);
      const offered = await fs.readFile(source);
      await fs.writeFile(fixed, offered);
      f.items.get(fixedId).filePath = fixed;
      if (disconnect) await f.controller.stop(); // Bytes changed, response socket is gone.
      return true;
    };

    await f.controller.start("read");
    assert.equal((await f.settings.read()).session?.mode, "read", f.messages.at(-1)?.message);
    const readOnly = await cli(f, main, ["sync"], 1);
    assert.equal(readOnly.index.status, "notInvoked");
    assert.match(readOnly.index.detail, /read-only/);
    assert.deepEqual(f.calls.lookups, []);
    await f.controller.stop();
    await f.controller.start("read-write");
    assert.equal((await f.settings.read()).session?.mode, "read-write", f.messages.at(-1)?.message);

    const mismatch = await cli(f, main, ["sync", "--expected-target-sha256", "0".repeat(64)], 1);
    assert.equal(mismatch.index.status, "notInvoked");
    assert.equal(f.calls.writes, 0);
    assert.equal(await fs.readFile(fixed, "utf8"), old);
    assert.deepEqual(f.calls.lookups, [fixedId]);

    // With no guard the plugin may invoke without opening the old original.
    // If either side pre-reads, this deliberately unopenable old path fails.
    f.items.get(fixedId).filePath = path.join(f.library, "does-not-exist.json");
    const applied = await cli(f, main, ["sync"], 1);
    assert.equal(applied.index.status, "published");
    assert.equal(applied.display.status, "incomplete");
    const firstFixed = await fs.readFile(fixed);
    assert.equal(applied.index.targetSha256, sha(firstFixed));
    assert.deepEqual(JSON.parse(firstFixed).payload.manifest, first);
    assert.deepEqual(f.calls.lookups, [fixedId, fixedId], "SDK true needs no original-stream readback");
    assert.equal(f.calls.writes, 1);

    web.allowPatch();
    const displayOnly = await cli(f, main, ["sync"], 0);
    assert.equal(displayOnly.index.status, "unchanged");
    assert.equal(displayOnly.display.status, "complete");
    assert.equal(web.item.annotation, "Notes: First index");
    assert.equal(web.patches, 2);
    assert.equal(f.calls.writes, 1);
    assert.deepEqual(f.calls.lookups, [fixedId, fixedId]);

    await fs.writeFile(main, JSON.stringify(second));
    disconnect = true;
    const lost = await cli(f, main, ["sync", "--expected-target-sha256", sha(firstFixed)], 1);
    assert.equal(lost.index.status, "unknown");
    assert.equal(lost.display.status, "notAttempted");
    const secondFixed = await fs.readFile(fixed);
    assert.equal(lost.index.candidateSha256, sha(secondFixed));
    assert.deepEqual(JSON.parse(secondFixed).payload.manifest, second);
    assert.deepEqual(f.calls.lookups, Array(3).fill(fixedId));
    assert.equal(f.calls.writes, 2);
    const entries = await fs.readdir(f.localAppData);
    const [receiptName] = entries.filter((name) => name.endsWith(".receipt.json"));
    const [candidateName] = entries.filter((name) => name.endsWith(`.candidate-${sha(secondFixed)}.json`));
    const receipt = path.join(f.localAppData, receiptName);
    const candidate = path.join(f.localAppData, candidateName);
    const pending = await fs.readFile(receipt);
    assert.equal(JSON.parse(pending).pending.candidate.targetSha256, sha(secondFixed));
    assert.deepEqual(await fs.readFile(candidate), secondFixed);

    await f.controller.stop();
    await f.controller.start("read");
    const third = envelope(manifest("Third observation"));
    await fs.writeFile(fixed, third);
    const output = path.join(root, "restored.json");
    const unproved = await cli(f, output, ["restore"], 1);
    assert.equal(unproved.index.status, "unknown");
    assert.ok(unproved.index.detail.includes(sha(third)));
    await assert.rejects(fs.access(output), { code: "ENOENT" });
    assert.deepEqual(await fs.readFile(receipt), pending);
    assert.deepEqual(await fs.readFile(candidate), secondFixed);
    await fs.writeFile(fixed, secondFixed);
    const confirmed = await cli(f, output, ["restore"], 0);
    assert.equal(confirmed.index.targetSha256, sha(secondFixed));
    assert.deepEqual(JSON.parse(await fs.readFile(output, "utf8")), second);
    assert.equal(JSON.parse(await fs.readFile(receipt, "utf8")).pending, null);
    await assert.rejects(fs.access(candidate), { code: "ENOENT" });
    assert.deepEqual(f.calls.lookups, Array(5).fill(fixedId));
    assert.equal(f.calls.writes, 2);
  } finally {
    try { await f.controller.stop(); }
    finally { await web.stop(); }
  }
}

const teardown = [];
scratch({ after(callback) { teardown.push(callback); } })
  .then(({ root }) => verify(root))
  .catch((error) => { console.error(error); process.exitCode = 1; })
  .finally(async () => { for (const callback of teardown) await callback(); });
