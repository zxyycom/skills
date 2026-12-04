"use strict";

const net = require("node:net");
const http = require("node:http");

async function freePort() {
  const probe = net.createServer();
  await new Promise((resolve, reject) => {
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", resolve);
  });
  const { port } = probe.address();
  await new Promise((resolve) => probe.close(resolve));
  return port;
}

function post(port, token, route, value) {
  const body = Buffer.from(JSON.stringify(value));
  return new Promise((resolve, reject) => {
    const request = http.request(
      {
        host: "127.0.0.1",
        port,
        path: route,
        method: "POST",
        agent: false,
        headers: {
          authorization: `Bearer ${token}`,
          "content-type": "application/json",
          "content-length": body.length
        }
      },
      async (response) => {
        try {
          const parts = [];
          for await (const chunk of response) parts.push(chunk);
          resolve({
            code: response.statusCode,
            body: JSON.parse(Buffer.concat(parts))
          });
        } catch (error) {
          reject(error);
        }
      }
    );
    request.on("error", reject);
    request.setTimeout(20000, () =>
      request.destroy(new Error("Fixture HTTP timeout"))
    );
    request.end(body);
  });
}

module.exports = { freePort, post };
