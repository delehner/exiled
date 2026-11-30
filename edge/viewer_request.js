"use strict";

// CloudFront Lambda@Edge: viewer-request for the static site (site/dist).
//   - "/docs" (no file extension, no trailing slash) → 301 to "/docs/".
//   - "/docs/" → serves "/docs/index.html" from the S3 origin.
//   - Files ("/assets/app.js", "/favicon.ico") pass through unchanged.
// The root "/" is served by the distribution's default root object.

const pointsToFile = (uri) => /\/[^/]+\.[^/]+$/.test(uri);

exports.handler = async (event) => {
  const request = event.Records[0].cf.request;
  const uri = request.uri;

  if (uri === "/" || pointsToFile(uri)) {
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
