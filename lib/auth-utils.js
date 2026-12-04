const crypto = require("node:crypto");
const { promisify } = require("node:util");

const scrypt = promisify(crypto.scrypt);
const SESSION_COOKIE = "retroos_session";
const SESSION_MAX_AGE = 30 * 24 * 60 * 60;
const SCRYPT_OPTIONS = { N: 16_384, r: 8, p: 1, maxmem: 64 * 1024 * 1024 };

function normalizeUsername(username) {
  if (typeof username !== "string" || !/^[a-zA-Z0-9_]{3,16}$/.test(username)) return null;
  return username.toLowerCase();
}

function validPassword(password) {
  return typeof password === "string" && password.length >= 8 && password.length <= 128;
}

async function hashPassword(password) {
  const salt = crypto.randomBytes(16);
  const derived = await scrypt(password, salt, 64, SCRYPT_OPTIONS);
  return `${salt.toString("hex")}:${derived.toString("hex")}`;
}

async function verifyPassword(password, storedHash) {
  if (!validPassword(password) || typeof storedHash !== "string") return false;
  const [saltHex, derivedHex, extra] = storedHash.split(":");
  if (extra !== undefined || !/^[0-9a-f]{32}$/i.test(saltHex) || !/^[0-9a-f]{128}$/i.test(derivedHex)) return false;
  const salt = Buffer.from(saltHex, "hex");
  const expected = Buffer.from(derivedHex, "hex");
  const actual = await scrypt(password, salt, expected.length, SCRYPT_OPTIONS);
  return crypto.timingSafeEqual(actual, expected);
}

function hashSessionToken(token) {
  return crypto.createHash("sha256").update(token).digest("hex");
}

function readSessionToken(req) {
  const cookies = String(req.headers.cookie || "").split(";");
  for (const cookie of cookies) {
    const [name, value] = cookie.trim().split("=", 2);
    if (name === SESSION_COOKIE && /^[A-Za-z0-9_-]{43}$/.test(value || "")) return value;
  }
  return "";
}

function setSessionCookie(res, token, req, remember = true) {
  const secure = process.env.VERCEL || process.env.NODE_ENV === "production"
    || req.headers["x-forwarded-proto"] === "https";
  const lifetime = remember ? `; Max-Age=${SESSION_MAX_AGE}` : "";
  res.setHeader("set-cookie", `${SESSION_COOKIE}=${token}; Path=/; HttpOnly; SameSite=Lax${lifetime}${secure ? "; Secure" : ""}`);
}

function clearSessionCookie(res, req) {
  const secure = process.env.VERCEL || process.env.NODE_ENV === "production"
    || req.headers["x-forwarded-proto"] === "https";
  res.setHeader("set-cookie", `${SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT${secure ? "; Secure" : ""}`);
}

module.exports = {
  clearSessionCookie,
  hashPassword,
  hashSessionToken,
  normalizeUsername,
  readSessionToken,
  setSessionCookie,
  validPassword,
  verifyPassword,
};
