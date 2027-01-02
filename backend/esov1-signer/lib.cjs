'use strict';
const crypto = require('node:crypto');

const DOMAIN = Buffer.from('ESOV1-RELEASE-V1\n', 'ascii');
const HEX64 = /^[0-9a-f]{64}$/;
const VERSION = /^[0-9A-Za-z][0-9A-Za-z._+-]{0,63}$/;

function canonicalJson(value) {
  if (value === null) return 'null';
  if (typeof value === 'boolean') return value ? 'true' : 'false';
  if (typeof value === 'number') {
    if (!Number.isSafeInteger(value)) throw new Error('canonical JSON only accepts safe integers');
    return String(value);
  }
  if (typeof value === 'string') return JSON.stringify(value);
  if (Array.isArray(value)) return '[' + value.map(canonicalJson).join(',') + ']';
  if (typeof value === 'object') {
    return '{' + Object.keys(value).sort().map((key) =>
      JSON.stringify(key) + ':' + canonicalJson(value[key])).join(',') + '}';
  }
  throw new Error('unsupported JSON value');
}

function sha256(data) {
  return crypto.createHash('sha256').update(data).digest('hex');
}

function keyIdFromPrivate(privateKey) {
  const publicDer = crypto.createPublicKey(privateKey).export({ type: 'spki', format: 'der' });
  return sha256(publicDer);
}

function safeRelativePath(value, maxLength = 512) {
  if (typeof value !== 'string' || !value || value.length > maxLength) return false;
  if (value.includes('\\') || value.startsWith('/') || /^[A-Za-z]:/.test(value)) return false;
  if (/[\u0000-\u001f\u007f]/.test(value)) return false;
  const parts = value.split('/');
  return parts.every((part) => part && part !== '.' && part !== '..' && !/[<>:"|?*]/.test(part));
}

function isUnderRoot(path, root) {
  return path === root || path.startsWith(root + '/');
}

/** Validate the unsigned admin request before the service adds its own fields. */
function validateRequest(request, nowSeconds) {
  if (!request || typeof request !== 'object' || Array.isArray(request)) throw new Error('request must be an object');
  const allowed = new Set(['schema', 'app', 'version', 'containerSha256', 'containerSize', 'notAfter', 'protectedRoots', 'files']);
  for (const key of Object.keys(request)) if (!allowed.has(key)) throw new Error(`unknown request field: ${key}`);
  if (request.schema !== 'esov1.sign-request.v1') throw new Error('invalid request schema');
  if (request.app !== 'puresurvive') throw new Error('unsupported app');
  if (typeof request.version !== 'string' || !VERSION.test(request.version)) throw new Error('invalid version');
  if (typeof request.containerSha256 !== 'string' || !HEX64.test(request.containerSha256)) throw new Error('invalid containerSha256');
  if (!Number.isSafeInteger(request.containerSize) || request.containerSize <= 0 || request.containerSize > 1024 ** 4) throw new Error('invalid containerSize');
  if (!Number.isSafeInteger(request.notAfter) || request.notAfter <= nowSeconds || request.notAfter > nowSeconds + 10 * 365 * 24 * 3600) throw new Error('invalid notAfter');
  if (!Array.isArray(request.protectedRoots) || request.protectedRoots.length < 1 || request.protectedRoots.length > 64) throw new Error('invalid protectedRoots');
  const roots = [...new Set(request.protectedRoots)].sort();
  if (roots.length !== request.protectedRoots.length) throw new Error('duplicate protectedRoot');
  for (const root of roots) if (!safeRelativePath(root, 128)) throw new Error('invalid protectedRoot path');
  if (!Array.isArray(request.files) || request.files.length > 20000) throw new Error('invalid files');
  const seen = new Set();
  const files = request.files.map((file) => {
    if (!file || typeof file !== 'object' || Array.isArray(file)) throw new Error('invalid file record');
    if (Object.keys(file).sort().join(',') !== 'path,sha256,size') throw new Error('invalid file fields');
    if (!safeRelativePath(file.path)) throw new Error('invalid file path');
    if (seen.has(file.path)) throw new Error('duplicate file path');
    seen.add(file.path);
    if (!Number.isSafeInteger(file.size) || file.size < 0 || file.size > Number.MAX_SAFE_INTEGER) throw new Error('invalid file size');
    if (typeof file.sha256 !== 'string' || !HEX64.test(file.sha256)) throw new Error('invalid file sha256');
    if (!roots.some((root) => isUnderRoot(file.path, root))) throw new Error('file is outside protectedRoots');
    return { path: file.path, size: file.size, sha256: file.sha256 };
  }).sort((a, b) => Buffer.from(a.path).compare(Buffer.from(b.path)));
  return { ...request, protectedRoots: roots, files };
}

function createSignedRelease(request, privateKeyPem, sequence, nowSeconds = Math.floor(Date.now() / 1000)) {
  if (!Number.isSafeInteger(sequence) || sequence < 1) throw new Error('invalid sequence');
  const clean = validateRequest(request, nowSeconds);
  const privateKey = crypto.createPrivateKey(privateKeyPem);
  if (privateKey.asymmetricKeyType !== 'ed25519') throw new Error('signing key must be Ed25519');
  const keyId = keyIdFromPrivate(privateKey);
  const payload = {
    schema: 'esov1.release.v1',
    keyId,
    sequence,
    issuedAt: nowSeconds,
    app: clean.app,
    version: clean.version,
    containerSha256: clean.containerSha256,
    containerSize: clean.containerSize,
    notAfter: clean.notAfter,
    protectedRoots: clean.protectedRoots,
    files: clean.files,
  };
  const payloadBytes = Buffer.from(canonicalJson(payload), 'utf8');
  const signature = crypto.sign(null, Buffer.concat([DOMAIN, payloadBytes]), privateKey);
  return {
    schema: 'esov1.signed-release.v1',
    alg: 'Ed25519',
    keyId,
    payload: payloadBytes.toString('base64url'),
    signature: signature.toString('base64url'),
  };
}

function verifySignedRelease(envelope, publicKeyPem) {
  if (!envelope || envelope.schema !== 'esov1.signed-release.v1' || envelope.alg !== 'Ed25519') return null;
  try {
    const publicKey = crypto.createPublicKey(publicKeyPem);
    if (publicKey.asymmetricKeyType !== 'ed25519') return null;
    const publicDer = publicKey.export({ type: 'spki', format: 'der' });
    if (envelope.keyId !== sha256(publicDer)) return null;
    const payloadBytes = Buffer.from(envelope.payload, 'base64url');
    const signature = Buffer.from(envelope.signature, 'base64url');
    if (!crypto.verify(null, Buffer.concat([DOMAIN, payloadBytes]), publicKey, signature)) return null;
    const payload = JSON.parse(payloadBytes.toString('utf8'));
    if (canonicalJson(payload) !== payloadBytes.toString('utf8')) return null;
    return payload;
  } catch {
    return null;
  }
}

function publicKeyDocument(privateKeyPem) {
  const privateKey = crypto.createPrivateKey(privateKeyPem);
  const spki = crypto.createPublicKey(privateKey).export({ type: 'spki', format: 'der' });
  return {
    schema: 'esov1.release-public-key.v1',
    alg: 'Ed25519',
    keyId: keyIdFromPrivate(privateKey),
    spkiDerBase64url: spki.toString('base64url'),
    rawPublicKeyBase64url: spki.subarray(-32).toString('base64url'),
  };
}

module.exports = { DOMAIN, canonicalJson, createSignedRelease, verifySignedRelease, publicKeyDocument, validateRequest, keyIdFromPrivate };
