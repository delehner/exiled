"use strict";

// CloudFront Lambda@Edge: viewer-response for the static site.
// Adds baseline security headers to every response.

const securityHeaders = {
  "strict-transport-security": "max-age=31536000; includeSubDomains",
  "x-content-type-options": "nosniff",
  "x-frame-options": "DENY",
  "referrer-policy": "strict-origin-when-cross-origin",
};

const canonical = (name) =>
  name.replace(/(^|-)([a-z])/g, (_, dash, letter) => dash + letter.toUpperCase());

exports.handler = async (event) => {
  const response = event.Records[0].cf.response;

  for (const [name, value] of Object.entries(securityHeaders)) {
    response.headers[name] = [{ key: canonical(name), value }];
  }

  return response;
};
