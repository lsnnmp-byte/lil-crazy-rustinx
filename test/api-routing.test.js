const assert = require("node:assert/strict");
const { test } = require("node:test");
const { resolveApiPath } = require("../api/index");

test("resolves direct and Vercel-rewritten API paths consistently", () => {
  assert.equal(resolveApiPath(new URL("https://example.test/api/projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/projects/")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/index?path=projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/index?path=projects/")), "/api/projects");
});
