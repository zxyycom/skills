"use strict";

const http = require("node:http");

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

module.exports = { post };
