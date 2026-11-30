"use strict";

// Handler checks: `node edge/test.js` (also run by site-deploy.yml).
const assert = require("node:assert/strict");
const viewerRequest = require("./viewer_request.js");
const viewerResponse = require("./viewer_response.js");

const request = (uri, querystring = "") =>
  viewerRequest.handler({ Records: [{ cf: { request: { uri, querystring } } }] });

const cases = [
  // [uri, querystring, expected uri or [status, location]]
  ["/", "", "/"],
  ["/assets/app.js", "", "/assets/app.js"],
  ["/docs/", "", "/docs/index.html"],
  ["/docs", "", ["301", "/docs/"]],
  ["/docs", "a=1", ["301", "/docs/?a=1"]],
  ["//evil.example", "", "/evil.example"],
  ["//evil", "", ["301", "/evil/"]],
  ["/\\evil", "", ["301", "/evil/"]],
  ["\\\\evil", "", ["301", "/evil/"]],
  ["///evil//x", "", ["301", "/evil/x/"]],
  ["//", "", "/"],
  // Updater channel (release.yml): files pass through untouched.
  ["/updates/latest.json", "", "/updates/latest.json"],
  ["/updates/exiled_0.2.0_x64-setup.exe", "", "/updates/exiled_0.2.0_x64-setup.exe"],
  ["/updates/exiled_0.2.0_x64-setup.exe.sig", "", "/updates/exiled_0.2.0_x64-setup.exe.sig"],
  ["/updates/Exiled%200.2.0_x64-setup.exe", "", "/updates/Exiled%200.2.0_x64-setup.exe"],
  ["/updates/latest.json", "t=1", "/updates/latest.json"],
  ["/updates", "", ["301", "/updates/"]],
];

(async () => {
  for (const [uri, qs, expected] of cases) {
    const result = await request(uri, qs);
    if (Array.isArray(expected)) {
      assert.equal(result.status, expected[0], uri);
      assert.equal(result.headers.location[0].value, expected[1], uri);
    } else {
      assert.equal(result.uri, expected, uri);
    }
  }

  const response = await viewerResponse.handler({
    Records: [{ cf: { response: { headers: {} } } }],
  });
  assert.equal(
    response.headers["strict-transport-security"][0].key,
    "Strict-Transport-Security",
  );
  assert.equal(response.headers["x-content-type-options"][0].value, "nosniff");

  console.log(`edge handlers: ${cases.length + 1} checks passed`);
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
