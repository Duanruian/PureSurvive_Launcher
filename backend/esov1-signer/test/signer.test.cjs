'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');
const { createSignedRelease, verifySignedRelease, publicKeyDocument, canonicalJson } = require('../lib.cjs');
const { createApp } = require('../server.cjs');

const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
const privatePem = privateKey.export({ type: 'pkcs8', format: 'pem' });
const publicPem = publicKey.export({ type: 'spki', format: 'pem' });
const now = 2_000_000_000;
const request = {
  schema: 'esov1.sign-request.v1',
  app: 'puresurvive',
  version: '0.2.3',
  containerSha256: 'a'.repeat(64),
  containerSize: 123456,
  notAfter: now + 3600,
  protectedRoots: ['mods', 'config'],
  files: [
    { path: 'mods/b.jar', size: 10, sha256: 'b'.repeat(64) },
    { path: 'config/a.json', size: 20, sha256: 'c'.repeat(64) },
  ],
};

test('canonical JSON is deterministic and signs the exact bytes', () => {
  assert.equal(canonicalJson({ z: 1, a: 'x', arr: [true, null] }), '{"a":"x","arr":[true,null],"z":1}');
  assert.throws(() => canonicalJson({ n: 1.5 }));
  const signed = createSignedRelease(request, privatePem, 7, now);
  const payload = verifySignedRelease(signed, publicPem);
  assert.equal(payload.sequence, 7);
  assert.equal(payload.keyId, signed.keyId);
  assert.equal(payload.files[0].path, 'config/a.json');
  assert.equal(Object.hasOwn(payload, 'adminToken'), false);
});

test('tampering with payload or signature is rejected', () => {
  const signed = createSignedRelease(request, privatePem, 1, now);
  const payload = JSON.parse(Buffer.from(signed.payload, 'base64url').toString('utf8'));
  payload.containerSha256 = 'd'.repeat(64);
  assert.equal(verifySignedRelease({ ...signed, payload: Buffer.from(canonicalJson(payload)).toString('base64url') }, publicPem), null);
  assert.equal(verifySignedRelease({ ...signed, signature: 'A'.repeat(86) }, publicPem), null);
  assert.equal(verifySignedRelease(signed, publicKey.export({ type: 'spki', format: 'pem' }).toString().replace('PUBLIC KEY', 'X')), null);
});

test('rejects path traversal, extra roots, missing digests and duplicates', () => {
  assert.throws(() => createSignedRelease({ ...request, files: [{ path: 'mods/../evil.jar', size: 1, sha256: 'a'.repeat(64) }] }, privatePem, 1, now));
  assert.throws(() => createSignedRelease({ ...request, files: [{ path: 'outside/a.jar', size: 1, sha256: 'a'.repeat(64) }] }, privatePem, 1, now));
  assert.throws(() => createSignedRelease({ ...request, files: [{ path: 'mods/a.jar', size: 1 }] }, privatePem, 1, now));
  assert.throws(() => createSignedRelease({ ...request, files: [request.files[0], request.files[0]] }, privatePem, 1, now));
  assert.throws(() => createSignedRelease({ ...request, extra: true }, privatePem, 1, now));
});

test('HTTP service authenticates admin and sequence cannot roll back across restart', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'esov1-signer-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const stateFile = path.join(dir, 'state.json');
  const token = crypto.randomBytes(32).toString('base64url');
  const app = createApp({ privateKeyPem: privatePem, adminToken: token, stateFile, now: () => now });
  await new Promise((resolve) => app.listen(0, '127.0.0.1', resolve));
  t.after(() => app.close());
  const base = `http://127.0.0.1:${app.address().port}`;
  const health = await fetch(base + '/health');
  assert.equal(health.status, 200);
  assert.equal((await health.json()).keyId, publicKeyDocument(privatePem).keyId);
  const expected = await fetch(base + '/v1/public-key');
  assert.equal((await expected.json()).rawPublicKeyBase64url, publicKeyDocument(privatePem).rawPublicKeyBase64url);
  const denied = await fetch(base + '/v1/admin/sign', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(request) });
  assert.equal(denied.status, 401);
  const sign = () => fetch(base + '/v1/admin/sign', {
    method: 'POST',
    headers: { authorization: 'Bearer ' + token, 'content-type': 'application/json' },
    body: JSON.stringify(request),
  });
  const first = await sign();
  assert.equal(first.status, 200);
  const firstDoc = await first.json();
  assert.equal(verifySignedRelease(firstDoc, publicPem).sequence, 1);
  assert.equal((await sign()).status, 200);
  await new Promise((resolve) => app.close(resolve));
  const restarted = createApp({ privateKeyPem: privatePem, adminToken: token, stateFile, now: () => now });
  await new Promise((resolve) => restarted.listen(0, '127.0.0.1', resolve));
  t.after(() => restarted.close());
  const after = await fetch(`http://127.0.0.1:${restarted.address().port}/v1/admin/sign`, {
    method: 'POST',
    headers: { authorization: 'Bearer ' + token, 'content-type': 'application/json' },
    body: JSON.stringify(request),
  });
  assert.equal(verifySignedRelease(await after.json(), publicPem).sequence, 3);
});

test('v3 publish stores CK privately; launcher token receives latest signed release only', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'esov1-v3-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const adminToken = crypto.randomBytes(32).toString('base64url');
  const app = createApp({ privateKeyPem: privatePem, adminToken, stateFile: path.join(dir, 'state.json'), now: () => now });
  await new Promise((resolve) => app.listen(0, '127.0.0.1', resolve));
  t.after(() => app.close());
  const base = `http://127.0.0.1:${app.address().port}`;
  const admin = { authorization: 'Bearer ' + adminToken, 'content-type': 'application/json' };
  const contentKey = crypto.randomBytes(32).toString('base64url');
  const published = await fetch(base + '/v1/admin/publish', {
    method: 'POST', headers: admin,
    body: JSON.stringify({ schema: 'esov1.publish-request.v1', request, contentKey }),
  });
  assert.equal(published.status, 200);
  assert.equal(verifySignedRelease(await published.json(), publicPem).sequence, 1);
  const releaseFile = path.join(dir, 'releases', '1.json');
  if (process.platform !== 'win32') assert.equal(fs.statSync(releaseFile).mode & 0o777, 0o600);
  assert.equal(JSON.parse(fs.readFileSync(releaseFile, 'utf8')).contentKey, contentKey);
  const tokenResponse = await fetch(base + '/v1/admin/tokens', {
    method: 'POST', headers: admin,
    body: JSON.stringify({ schema: 'esov1.token-request.v1', label: 'test-launcher' }),
  });
  assert.equal(tokenResponse.status, 200);
  const launcherToken = (await tokenResponse.json()).token;
  assert.equal((await fetch(base + '/v1/release/current')).status, 401);
  const publicAccess = await fetch(base + '/v1/release/public');
  assert.equal(publicAccess.status, 200);
  assert.equal((await publicAccess.json()).contentKey, contentKey);
  const access = await fetch(base + '/v1/release/current', { headers: { authorization: 'Bearer ' + launcherToken } });
  assert.equal(access.status, 200);
  assert.equal(access.headers.get('cache-control'), 'no-store');
  const bundle = await access.json();
  assert.equal(bundle.schema, 'esov1.release-access.v1');
  assert.equal(bundle.contentKey, contentKey);
  assert.equal(bundle.leaseExpiresAt, now + 300);
  assert.equal(verifySignedRelease(bundle.release, publicPem).sequence, 1);
  const revoked = await fetch(base + '/v1/admin/tokens/revoke', {
    method: 'POST', headers: admin,
    body: JSON.stringify({ schema: 'esov1.token-revoke.v1', token: launcherToken }),
  });
  assert.equal((await revoked.json()).revoked, true);
  assert.equal((await fetch(base + '/v1/release/current', { headers: { authorization: 'Bearer ' + launcherToken } })).status, 401);
  assert.equal((await fetch(base + '/v1/release/public')).status, 200);
});
