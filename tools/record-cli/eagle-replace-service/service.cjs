"use strict";
const http = require("node:http");
const path = require("node:path");
const { timingSafeEqual } = require("node:crypto");
const { pipeline } = require("node:stream/promises");
const { localPath } = require("./paths.cjs");
const { openOriginal, exactChunks, safeSize } = require("./files.cjs");
const { prepareReplacement } = require("./replace.cjs");

const LIMIT = 64 * 1024;
const LOOPBACK = "127.0.0.1";
const ORIGINAL = "/v1/original";
const REPLACE = "/v1/replace";
const CONTENT_TYPE = "application/json";

class Rejected extends Error {
  constructor(status) {
    super("Request rejected");
    this.status = status;
  }
}

function requireThat(ok, status = 400) {
  if (!ok) throw new Rejected(status);
}

function hasSingle(req, field) {
  return req.rawHeaders.filter((name, i) => i % 2 === 0 && name.toLowerCase() === field).length === 1;
}

function authenticate(req, port, secret) {
  requireThat(hasSingle(req, "host") && req.headers.host === `${LOOPBACK}:${port}`, 403);
  requireThat(req.headers.origin === undefined, 403);
  const auth = req.headers.authorization;
  requireThat(hasSingle(req, "authorization") && /^Bearer [A-Za-z0-9_-]{43}$/.test(auth), 401);
  requireThat(timingSafeEqual(Buffer.from(auth.slice(7), "ascii"), secret), 401);
  requireThat(hasSingle(req, "content-type") && /^application\/json(?:;\s*charset=utf-8)?$/i.test(req.headers["content-type"]), 415);
}

async function readJson(req) {
  const length = req.headers["content-length"];
  requireThat(req.headers["transfer-encoding"] === undefined && hasSingle(req, "content-length") && /^\d+$/.test(length));
  requireThat(Number(length) <= LIMIT, 413);
  const parts = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    requireThat(size <= LIMIT, 413);
    parts.push(chunk);
  }
  requireThat(size === Number(length));
  try {
    return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(parts)));
  } catch {
    throw new Rejected(400);
  }
}

function requestTarget(data, writing) {
  requireThat(data && typeof data === "object" && !Array.isArray(data));
  requireThat(Object.hasOwn(data, "libraryPath") && Object.hasOwn(data, "itemId"));
  const library = localPath(data.libraryPath);
  requireThat(library && typeof data.itemId === "string" && /^[A-Za-z0-9_-]{1,128}$/.test(data.itemId));
  const target = { library, id: data.itemId };
  if (!writing) {
    requireThat(Object.keys(data).length === 2);
    return target;
  }
  return { ...target, ...replacementFields(data) };
}

function replacementFields(data) {
  const keys = ["libraryPath", "itemId", "sourcePath", "expectedSha256"];
  requireThat(Object.keys(data).every((key) => keys.includes(key)) && Object.hasOwn(data, "sourcePath"));
  const sourcePath = localPath(data.sourcePath);
  const { expectedSha256 } = data;
  requireThat(sourcePath && (!Object.hasOwn(data, "expectedSha256") ||
    (typeof expectedSha256 === "string" && /^[a-f0-9]{64}$/.test(expectedSha256))));
  return { sourcePath, expectedSha256 };
}

function disposition(name) {
  const stem = name.split(".", 1)[0].trimEnd();
  requireThat(name.trim() && name.length <= 255 && !/[<>:"/\\|?*\p{Cc}]|[. ]$/u.test(name) &&
    !/^(?:CON|PRN|AUX|NUL|CONIN\$|CONOUT\$|COM[1-9¹²³]|LPT[1-9¹²³])$/i.test(stem), 404);
  const encoded = encodeURIComponent(name).replace(/['()*]/g, (char) => `%${char.charCodeAt(0).toString(16).toUpperCase()}`);
  return `attachment; filename*=UTF-8''${encoded}`;
}

function reply(res, code, payload = { status: "rejected" }) {
  const bytes = Buffer.from(JSON.stringify(payload));
  res.writeHead(code, {
    "Content-Type": CONTENT_TYPE,
    "Content-Length": bytes.length,
    "Cache-Control": "no-store",
    Connection: "close"
  });
  res.end(bytes);
}

async function sendOriginal(res, opened, signal, check) {
  const { file } = opened;
  try {
    const size = safeSize(opened);
    const header = disposition(path.basename(opened.filePath));
    check();
    res.writeHead(200, {
      "Content-Type": "application/octet-stream",
      "Content-Length": size,
      "Content-Disposition": header,
      "Cache-Control": "no-store",
      Connection: "close"
    });
    if (size === 0) res.end();
    else {
      const source = file.createReadStream({ end: size - 1, autoClose: false });
      await pipeline(source, (chunks) => exactChunks(chunks, size, check), res, { signal });
    }
  } finally {
    await file.close();
  }
}

async function sendReplacement(res, item, target, check) {
  const prepared = await prepareReplacement(item, target, check);
  requireThat(prepared, 409);
  let enteredSdk = false;
  try {
    let result;
    try {
      check();
      enteredSdk = true;
      result = await prepared.invoke();
    } finally {
      try { await prepared.file.close(); } catch {
        // The SDK result stands independently of handle cleanup.
      }
    }
    check();
    if (result === true) reply(res, 200, { status: "applied" });
    else reply(res, 502, { status: "unknown" });
  } catch (error) {
    if (!enteredSdk) throw error;
    if (res.destroyed || res.headersSent) res.destroy();
    else reply(res, 502, { status: "unknown" });
  }
}

async function serve(eagle, port, session, lifecycle) {
  const { active, invalidate, writeGate } = lifecycle;
  const abort = new AbortController();
  const secret = Buffer.from(session.token, "ascii");
  const sockets = new Set();
  function checkSession(res, signal) {
    requireThat(active() && !abort.signal.aborted && !signal.aborted && !res.destroyed, 409);
    if (localPath(eagle.library.path) !== session.libraryPath) {
      invalidate();
      throw new Rejected(409);
    }
  }
  async function lookup(target, check) {
    const item = await eagle.item.getById(target.id);
    check();
    requireThat(item?.id === target.id && item.isDeleted === false, 404);
    return item;
  }
  async function replace(target, res, check) {
    if (writeGate.busy) {
      reply(res, 409, { status: "not_invoked", reason: "busy" });
      return;
    }
    writeGate.busy = true;
    try {
      const item = await lookup(target, check);
      await sendReplacement(res, item, target, check);
    } finally {
      writeGate.busy = false;
    }
  }
  async function handle(req, res) {
    // Reject before body/SDK work. Once opened, a disconnected consumer also aborts its own stream.
    const transfer = new AbortController();
    res.once("close", () => transfer.abort());
    const check = () => checkSession(res, transfer.signal);
    const writing = req.url === REPLACE;
    try {
      requireThat(req.method === "POST" && (writing || req.url === ORIGINAL), 404);
      authenticate(req, port, secret);
      check();
      requireThat(!writing || session.mode === "read-write", 403);
      const target = requestTarget(await readJson(req), writing);
      // Match the SDK's captured spelling: folding path components can merge distinct libraries.
      requireThat(target.library === session.libraryPath, 409);
      check();
      if (writing) {
        await replace(target, res, check);
      } else {
        const item = await lookup(target, check);
        await sendOriginal(res, await openOriginal(item, target.library, check), transfer.signal, check);
      }
    } catch (error) {
      rejectRequest(res, error, writing);
    }
  }
  const server = http.createServer({ requestTimeout: 10000 }, (req, res) => void handle(req, res));
  function rejectExpectation(req, res) {
    if (req.url === REPLACE) reply(res, 417, { status: "not_invoked" });
    else reply(res, req.url === ORIGINAL ? 417 : 404);
  }
  server.on("checkContinue", rejectExpectation);
  server.on("checkExpectation", rejectExpectation);
  server.on("connection", (socket) => {
    sockets.add(socket);
    socket.once("close", () => sockets.delete(socket));
  });
  server.setTimeout(15000, (socket) => socket.destroy());
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen({ port, host: LOOPBACK, exclusive: true }, resolve);
  });
  server.removeAllListeners("error");
  server.on("error", invalidate);
  return {
    abort() {
      abort.abort();
      server.close();
      for (const socket of sockets) socket.destroy();
    }
  };
}

function rejectRequest(res, error, writing) {
  if (res.destroyed || res.headersSent) return res.destroy();
  const code = error instanceof Rejected ? error.status : (writing ? 400 : 404);
  reply(res, code, writing ? { status: "not_invoked" } : undefined);
}
module.exports = { serve };
