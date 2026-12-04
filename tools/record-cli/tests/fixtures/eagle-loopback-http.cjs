"use strict";

const http = require("node:http");

function request(port, route, method, headers, body, signal) {
  return new Promise((resolve, reject) => {
    const outgoing = http.request(
      {
        host: "127.0.0.1",
        port,
        path: route,
        method,
        agent: false,
        signal,
        headers
      },
      async (response) => {
        try {
          const parts = [];
          for await (const chunk of response) parts.push(chunk);
          resolve({
            code: response.statusCode,
            headers: response.headers,
            body: Buffer.concat(parts)
          });
        } catch (error) {
          reject(error);
        }
      }
    );
    outgoing.on("error", reject);
    outgoing.setTimeout(20000, () =>
      outgoing.destroy(new Error("Fixture HTTP timeout"))
    );
    outgoing.end(body);
  });
}

function postRaw(port, token, route, value, signal) {
  const body = Buffer.from(JSON.stringify(value));
  return request(port, route, "POST", {
    authorization: `Bearer ${token}`,
    "content-type": "application/json",
    "content-length": body.length
  }, body, signal);
}

async function post(port, token, route, value) {
  const response = await postRaw(port, token, route, value);
  return { code: response.code, body: JSON.parse(response.body) };
}

function challenge(port, nonce) {
  return request(port, "/v1/session-proof", "GET", {
    connection: "keep-alive",
    "x-resource-records-nonce": nonce
  });
}

module.exports = { challenge, post, postRaw };
