"use strict";
const http = require("node:http");
const path = require("node:path");
const { createHmac, timingSafeEqual } = require("node:crypto");
const { performance } = require("node:perf_hooks");
const { pipeline } = require("node:stream/promises");
const { localPath, windowsName } = require("./paths.cjs");
const { openOriginal, exactChunks, safeSize } = require("./files.cjs");
const replacement = require("./replace.cjs");
const { diagnostic } = require("./diagnostic.cjs");

const LIMIT = 64 * 1024;
const LOOPBACK = "127.0.0.1";
const ORIGINAL = "/v1/original";
const REPLACE = "/v2/replace";
const LEGACY_REPLACE = "/v1/replace";
const SESSION_PROOF = "/v1/session-proof";
const CONTENT_TYPE = "application/json";
const PREPARATION_TIMEOUT_MS = 6000;

class Rejected extends Error {
  constructor(status, code, message) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

function reject(status, code, message) {
  throw new Rejected(status, code, message);
}

function requireThat(ok, status = 400, code = "INVALID_REQUEST", message = "Invalid request parameters") {
  if (!ok) reject(status, code, message);
}

function hasSingle(req, field) {
  return req.rawHeaders.filter((name, i) => i % 2 === 0 && name.toLowerCase() === field).length === 1;
}

function checkLocalRequest(req, port) {
  requireThat(hasSingle(req, "host") && req.headers.host === `${LOOPBACK}:${port}`, 403);
  requireThat(req.headers.origin === undefined, 403);
}

function authenticate(req, port, secret) {
  checkLocalRequest(req, port);
  const auth = req.headers.authorization;
  requireThat(hasSingle(req, "authorization") && /^Bearer [A-Za-z0-9_-]{43}$/.test(auth), 401);
  requireThat(timingSafeEqual(Buffer.from(auth.slice(7), "ascii"), secret), 401);
}

function sendProof(req, res, port, secret, check) {
  checkLocalRequest(req, port);
  const header = "x-resource-records-nonce";
  const nonce = req.headers[header];
  requireThat(req.method === "GET" && req.httpVersion === "1.1" &&
    req.headers.connection?.toLowerCase() === "keep-alive" && req.headers.authorization === undefined &&
    req.headers["content-length"] === undefined && req.headers["transfer-encoding"] === undefined &&
    hasSingle(req, header) && /^[a-f0-9]{64}$/.test(nonce));
  check();
  const proof = createHmac("sha256", secret).update(`resource-records-companion/v1:${port}:${nonce}`).digest("hex");
  res.writeHead(200, {
    "Content-Type": "text/plain",
    "Content-Length": proof.length,
    "Cache-Control": "no-store",
    Connection: "keep-alive"
  });
  res.end(proof);
}

async function readJson(req) {
  const length = req.headers["content-length"];
  requireThat(hasSingle(req, "content-type") && /^application\/json(?:;\s*charset=utf-8)?$/i.test(req.headers["content-type"]),
    400, "INVALID_CONTENT_TYPE", "Expected application/json");
  requireThat(req.headers["transfer-encoding"] === undefined && hasSingle(req, "content-length") && /^\d+$/.test(length),
    400, "INVALID_CONTENT_LENGTH", "Expected one fixed Content-Length");
  requireThat(Number(length) <= LIMIT, 413, "REQUEST_TOO_LARGE", "Request exceeds 64 KiB");
  const parts = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    requireThat(size <= LIMIT, 413, "REQUEST_TOO_LARGE", "Request exceeds 64 KiB");
    parts.push(chunk);
  }
  requireThat(size === Number(length));
  try {
    return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(parts)));
  } catch {
    return reject(400, "INVALID_JSON", "Expected a UTF-8 JSON request body");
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
  requireThat(name.trim() && name.length <= 255 && windowsName(name), 500,
    "INVALID_ORIGINAL_NAME", "Eagle supplied an invalid original basename");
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

async function prepareWithinBudget(prepare, checkSession, signal) {
  const deadline = performance.now() + PREPARATION_TIMEOUT_MS;
  const timedOut = new Rejected(500, "PREPARATION_TIMEOUT", "Preparation timed out before invoking Eagle replaceFile");
  let interruption;
  const check = () => {
    if (interruption) throw interruption;
    checkSession();
    if (performance.now() >= deadline) throw timedOut;
  };
  check();
  let timer;
  let onDisconnect;
  const interrupted = new Promise((_, rejectPreparation) => {
    const interrupt = (error) => {
      interruption ??= error;
      rejectPreparation(interruption);
    };
    timer = setTimeout(() => interrupt(timedOut), PREPARATION_TIMEOUT_MS);
    onDisconnect = () => interrupt(signal.reason);
    signal.addEventListener("abort", onDisconnect, { once: true });
  });
  try {
    const pending = prepare(check).then(async (prepared) => {
      // If the race ended while the handle was being handed off, dispose it here.
      try {
        check();
        return prepared;
      } catch (error) {
        await prepared.file.close().catch(() => {});
        throw error;
      }
    });
    const prepared = await Promise.race([pending, interrupted]);
    return { prepared, check };
  } finally {
    clearTimeout(timer);
    signal.removeEventListener("abort", onDisconnect);
  }
}

function readKey(target) {
  return `${target.library}\0${target.id}`;
}

async function serve(eagle, port, session, lifecycle) {
  const { active, invalidate, writeGate } = lifecycle;
  const reads = writeGate.reads ??= new Map();
  const abort = new AbortController();
  const secret = Buffer.from(session.token, "ascii");
  const sockets = new Set();
  function checkSession(res, signal) {
    requireThat(active() && !abort.signal.aborted && !signal.aborted && !res.destroyed,
      409, "SESSION_REVOKED", "Original service session is no longer active");
    if (localPath(eagle.library?.path) !== session.libraryPath) {
      invalidate();
      reject(409, "LIBRARY_CHANGED", "The active Eagle library changed");
    }
  }
  async function lookup(target, check) {
    const item = await eagle.item.getById(target.id);
    check();
    requireThat(item?.id === target.id && (item.isDeleted === false || item.isDeleted === undefined), 404,
      "ITEM_NOT_FOUND", `Eagle item was not found (${target.id})`);
    return item;
  }
  async function lookupForRead(target, check, signal) {
    // A disconnected lookup owns no file. Release its read reservation even if SDK lookup stalls.
    signal.throwIfAborted();
    let onDisconnect;
    const disconnected = new Promise((_, rejectLookup) => {
      onDisconnect = () => rejectLookup(signal.reason);
      signal.addEventListener("abort", onDisconnect, { once: true });
    });
    try {
      return await Promise.race([lookup(target, check), disconnected]);
    } finally {
      signal.removeEventListener("abort", onDisconnect);
    }
  }
  function requireNoReaders(key) {
    requireThat(!reads.has(key), 409, "BUSY", "An original read for this item is in progress. Retry the replacement after the read ends");
  }
  async function replace(target, res, check, atStage, signal) {
    atStage("write-gate");
    requireThat(!writeGate.busy, 409, "BUSY", "Replacement service is busy. Wait for Eagle to finish and check the panel before trying again");
    const key = readKey(target);
    requireNoReaders(key);
    writeGate.busy = true;
    let prepared;
    let handedOff = false;
    try {
      const preparation = await prepareWithinBudget(async (checkPreparation) => {
        atStage("lookup");
        const item = await lookup(target, checkPreparation);
        atStage("replace-source");
        return replacement.prepareReplacement(item, target, checkPreparation, atStage, reject);
      }, check, signal);
      prepared = preparation.prepared;
      preparation.check();
      atStage("write-gate");
      requireNoReaders(key);
      atStage("replace-sdk");
      writeGate.inFlight = { itemId: target.id, libraryPath: target.library, startedAt: Date.now() };
      let result;
      try {
        result = prepared.invoke();
      } catch (error) {
        const failure = replacement.recordSdkFailure(writeGate, diagnostic(error, session.token));
        return reply(res, 502, { status: "unknown", diagnostic: failure });
      }
      // The HTTP request owns no busy state or source handle after this point.
      handedOff = true;
      void replacement.settleReplacement(writeGate, prepared.file, result, session.token);
      reply(res, 202, { status: "submitted" });
    } finally {
      if (!handedOff) await replacement.releaseWrite(writeGate, prepared?.file);
    }
  }
  async function readOriginal(target, res, check, atStage, signal) {
    atStage("original-open");
    const { inFlight } = writeGate;
    requireThat(inFlight?.itemId !== target.id || inFlight.libraryPath !== target.library,
      409, "BUSY", "Eagle is still replacing this original. Retry the read after Eagle finishes");
    // Keep the verified read free of an overlapping write, even if lookup or streaming yields.
    const key = readKey(target);
    reads.set(key, (reads.get(key) ?? 0) + 1);
    try {
      atStage("lookup");
      const item = await lookupForRead(target, check, signal);
      atStage("original-open");
      const opened = await openOriginal(item, target.library, check);
      await sendOriginal(res, opened, signal, check);
    } finally {
      const remaining = reads.get(key) - 1;
      if (remaining === 0) reads.delete(key);
      else reads.set(key, remaining);
    }
  }
  async function handleAuthorized(req, res, context) {
    const { check, atStage, writing, signal } = context;
    requireThat(req.url !== LEGACY_REPLACE, 409,
      "PROTOCOL_MISMATCH", "Upgrade the Resource Records CLI to the version paired with this Eagle plugin");
    atStage("session");
    check();
    requireThat(!writing || session.mode === "read-write", 403,
      "READ_ONLY", "Start an authorized read-write session in the Eagle panel");
    atStage("request");
    const target = requestTarget(await readJson(req), writing);
    // Match the SDK's captured spelling: folding path components can merge distinct libraries.
    atStage("session");
    requireThat(target.library === session.libraryPath, 409,
      "WRONG_LIBRARY", "The request library differs from the authorized Eagle library");
    check();
    if (writing) return replace(target, res, check, atStage, signal);
    return readOriginal(target, res, check, atStage, signal);
  }
  async function handle(req, res) {
    // Reject before body/SDK work. Once opened, a disconnected consumer also aborts its own stream.
    const transfer = new AbortController();
    res.once("close", () => transfer.abort());
    const check = () => checkSession(res, transfer.signal);
    const writing = req.url === REPLACE || req.url === LEGACY_REPLACE;
    let authenticated = false;
    let stage = "request";
    const atStage = (next) => { stage = next; };
    try {
      if (req.url === SESSION_PROOF) return sendProof(req, res, actualPort, secret, check);
      requireThat(req.method === "POST" && (writing || req.url === ORIGINAL), 404);
      authenticate(req, actualPort, secret);
      authenticated = true;
      await handleAuthorized(req, res, { check, atStage, writing, signal: transfer.signal });
    } catch (error) {
      rejectRequest(res, error, { writing, authenticated, stage, token: session.token });
    }
  }
  const server = http.createServer({ requestTimeout: 10000 }, (req, res) => void handle(req, res));
  function rejectExpectation(req, res) {
    if (req.url === REPLACE || req.url === LEGACY_REPLACE) reply(res, 417, { status: "not_invoked" });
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
  const actualPort = server.address().port;
  server.removeAllListeners("error");
  server.on("error", invalidate);
  return {
    port: actualPort,
    abort() {
      abort.abort();
      server.close();
      for (const socket of sockets) socket.destroy();
    }
  };
}

function rejectRequest(res, error, context) {
  const { writing, authenticated, stage, token } = context;
  // A broken transfer or revoked post-entry session cannot yield a refusal.
  if (res.destroyed || res.headersSent || stage === "replace-sdk") return res.destroy();
  const status = error instanceof Rejected ? error.status : 500;
  const payload = { status: writing ? "not_invoked" : "rejected" };
  if (authenticated) {
    payload.diagnostic = { stage, ...diagnostic(error, token) };
    if (writing && error instanceof Rejected && error.code === "BUSY") payload.reason = "busy";
  }
  reply(res, status, payload);
}
module.exports = { serve };
