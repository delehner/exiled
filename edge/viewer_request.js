"use strict";

// CloudFront Lambda@Edge: viewer-request for the static site (site/dist).
//   - Runs of slashes or backslashes collapse to one "/" ("//evil.example"
//     becomes "/evil.example"), so a redirect Location is always a path on
//     this host, never a protocol-relative URL (open redirect).
//   - "/docs" (no file extension, no trailing slash) → 301 to "/docs/".
//   - "/docs/" → serves "/docs/index.html" from the S3 origin.
//   - Files ("/assets/app.js", "/favicon.ico", the updater channel
//     "/updates/latest.json" and "/updates/*.exe") pass through.
// The root "/" is served by the distribution's default root object.

const normalize = (uri) => `/${uri}`.replace(/[\/\\]+/g, "/");

const pointsToFile = (uri) => /\/[^/]+\.[^/]+$/.test(uri);

exports.handler = async (event) => {
  const request = event.Records[0].cf.request;
  const uri = normalize(request.uri);

  if (uri === "/" || pointsToFile(uri)) {
    request.uri = uri;
    return request;
  }

  if (!uri.endsWith("/")) {
    const location = request.querystring
      ? `${uri}/?${request.querystring}`
      : `${uri}/`;
    return {
      status: "301",
      statusDescription: "Moved Permanently",
      headers: {
        location: [{ key: "Location", value: location }],
      },
    };
  }

  request.uri = `${uri}index.html`;
  return request;
};
