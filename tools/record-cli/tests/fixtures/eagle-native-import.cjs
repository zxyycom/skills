"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const http = require("node:http");
const path = require("node:path");
const readline = require("node:readline");
const { sha } = require("./eagle-plugin-fixture.cjs");
const { createFixture } = require("./eagle-original-sdk.cjs");

const itemId = "SYNTHETIC-IMPORT-1";
const send = (value) => process.stdout.write(`${JSON.stringify(value)}\n`);

function nativeApi(root, fixture) {
  const items = [];
  const queries = [];
  let reply;
  let adds = 0;
  let faults = 0;
  let requests = 0;
  let visible = true;

  async function add({ items: sources }, response) {
    adds += 1;
    assert.equal(adds, 1, "fixture received an unexpected second item_add");
    assert.equal(sources.length, 1);
    const { source, tags, annotation } = sources[0];
    assert.equal(source.type, "path");
    const sourcePath = source.path.replace(/^\\\\\?\\/, "");
    const relative = path.relative(root, sourcePath);
    assert.ok(relative && !relative.startsWith("..") && !path.isAbsolute(relative));
    assert.equal(path.basename(sourcePath), "登记原件.bin");
    assert.equal(await fs.realpath(sourcePath), sourcePath);
    const bytes = await fs.readFile(sourcePath);
    const filePath = await fixture.put(itemId, "SDK-visible.bin", bytes);
    const markers = tags.filter((tag) => tag.startsWith("rr-registration-"));
    assert.equal(markers.length, 1);
    assert.match(markers[0], /^rr-registration-[a-f0-9]{64}$/);
    // This is the external effect: both the item and marker exist before any itemId response.
    items.push({ id: itemId, tags, annotation, isDeleted: false, filePath });
    reply = response;
    send({ event: "added", itemId, marker: markers[0], filename: path.basename(sourcePath), sha256: sha(bytes) });
  }

  async function handle(request, response) {
    requests += 1;
    assert.equal(request.method, "POST");
    assert.equal(request.url, "/api/tools/call");
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const { tool, params } = JSON.parse(Buffer.concat(chunks));
    switch (tool) {
      case "get_app_info":
        return respond(response, { libraryPath: fixture.library });
      case "item_get":
        queries.push(params);
        return respond(response, visible ? items.filter((item) =>
          (!params.ids || params.ids.includes(item.id)) &&
          (!params.tags || params.tags.every((tag) => item.tags.includes(tag)))) : []);
      case "item_add":
        return add(params, response);
      default:
        throw new Error(`unexpected native tool ${tool}`);
    }
  }

  const server = http.createServer((request, response) => {
    void handle(request, response).catch((error) => {
      faults += 1;
      console.error(error);
      response.destroy();
    });
  });
  return {
    server,
    release(delivery) {
      assert.ok(reply, "no item_add response is waiting");
      if (delivery === "disconnect") reply.destroy();
      else respond(reply, [{ itemId, success: true }]);
      reply = undefined;
    },
    replaceDisplayNote() { items[0].annotation = "# Human display, not a registration note"; },
    showInNativeSearch(next) { visible = next; },
    stats() { return { adds, faults, requests, queries, ...fixture.calls }; }
  };
}

function respond(response, data) {
  const body = JSON.stringify({ success: true, data });
  response.writeHead(200, { "Content-Type": "application/json", "Content-Length": Buffer.byteLength(body) });
  response.end(body);
}

async function serve(root) {
  root = await fs.realpath(root);
  const fixture = await createFixture(root);
  const api = nativeApi(root, fixture);
  try {
    await fixture.controller.start("read");
    assert.equal((await fixture.settings.read()).session?.mode, "read");
    // Keep the OS-selected loopback port bound for the entire test.
    await new Promise((resolve, reject) => {
      api.server.once("error", reject);
      api.server.listen({ port: 0, host: "127.0.0.1", exclusive: true }, resolve);
    });
    send({ event: "ready", port: api.server.address().port });
    for await (const command of readline.createInterface({ input: process.stdin })) {
      if (command === "stats") send(api.stats());
      else if (command === "display") { api.replaceDisplayNote(); send({ event: "displayed" }); }
      else if (command === "hide" || command === "show") {
        api.showInNativeSearch(command === "show");
        send({ event: command });
      }
      else {
        assert.ok(["confirm", "disconnect"].includes(command));
        api.release(command);
      }
    }
  } finally {
    if (api.server.listening) {
      api.server.closeAllConnections();
      await new Promise((resolve) => api.server.close(resolve));
    }
    await fixture.controller.stop();
  }
}

serve(process.argv[2]).catch((error) => { console.error(error); process.exitCode = 1; });
