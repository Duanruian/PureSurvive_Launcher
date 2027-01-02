'use strict';
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { createSignedRelease, keyIdFromPrivate, publicKeyDocument } = require('./lib.cjs');

const MAX_BODY = 8 * 1024 * 1024;

function send(res, status, value) {
  const body = Buffer.from(JSON.stringify(value), 'utf8');
  res.writeHead(status, {
    'content-type': 'application/json; charset=utf-8',
    'content-length': body.length,
    'cache-control': 'no-store',
    'x-content-type-options': 'nosniff',
  });
  res.end(body);
}

function authorized(header, token) {
  const expected = Buffer.from('Bearer ' + token, 'utf8');
  const actual = Buffer.from(typeof header === 'string' ? header : '', 'utf8');
  return expected.length === actual.length && crypto.timingSafeEqual(expected, actual);
}

async function readJson(req) {
  if (!/^application\/json(?:\s*;|$)/i.test(req.headers['content-type'] || '')) throw new Error('content-type must be application/json');
  const chunks = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    if (size > MAX_BODY) throw Object.assign(new Error('request body too large'), { status: 413 });
    chunks.push(chunk);
  }
  try { return JSON.parse(Buffer.concat(chunks).toString('utf8')); }
  catch { throw new Error('invalid JSON'); }
}

function createApp({ privateKeyPem, adminToken, stateFile, now = () => Math.floor(Date.now() / 1000) }) {
  const privateKey = crypto.createPrivateKey(privateKeyPem);
  if (privateKey.asymmetricKeyType !== 'ed25519') throw new Error('signing key must be Ed25519');
  if (typeof adminToken !== 'string' || adminToken.length < 32) throw new Error('admin token is too short');
  const keyId = keyIdFromPrivate(privateKey);
  const publicKey = publicKeyDocument(privateKeyPem);
  let state = { lastSequence: 0 };
  if (fs.existsSync(stateFile)) {
    const saved = JSON.parse(fs.readFileSync(stateFile, 'utf8'));
    if (!Number.isSafeInteger(saved.lastSequence) || saved.lastSequence < 0) throw new Error('invalid signer state');
    state.lastSequence = saved.lastSequence;
  }

  function nextSequence() {
    const sequence = state.lastSequence + 1;
    if (!Number.isSafeInteger(sequence)) throw new Error('sequence exhausted');
    const temp = stateFile + '.tmp-' + process.pid;
    fs.writeFileSync(temp, JSON.stringify({ lastSequence: sequence }) + '\n', { mode: 0o600 });
    fs.renameSync(temp, stateFile);
    state.lastSequence = sequence;
    return sequence;
  }

  return http.createServer(async (req, res) => {
    try {
      const url = new URL(req.url, 'http://127.0.0.1');
      if (req.method === 'GET' && url.pathname === '/health') {
        return send(res, 200, { ok: true, service: 'esov1-signer', keyId });
      }
      if (req.method === 'GET' && url.pathname === '/v1/public-key') {
        return send(res, 200, publicKey);
      }
      if (url.pathname === '/v1/admin/sign') {
        if (req.method !== 'POST') return send(res, 405, { error: 'method_not_allowed' });
        if (!authorized(req.headers.authorization, adminToken)) {
          return send(res, 401, { error: 'unauthorized' });
        }
        const request = await readJson(req);
        const signed = createSignedRelease(request, privateKeyPem, nextSequence(), now());
        return send(res, 200, signed);
      }
      return send(res, 404, { error: 'not_found' });
    } catch (error) {
      const status = Number.isInteger(error && error.status) ? error.status : 400;
      if (status >= 500) console.error('signer request failed');
      return send(res, status, { error: status === 413 ? 'request_too_large' : 'invalid_request' });
    }
  });
}

function main() {
  const credentials = process.env.CREDENTIALS_DIRECTORY;
  if (!credentials) throw new Error('CREDENTIALS_DIRECTORY is required');
  const privateKeyPem = fs.readFileSync(path.join(credentials, 'signing_key'));
  const adminToken = fs.readFileSync(path.join(credentials, 'admin_token'), 'utf8').trim();
  const stateDir = process.env.ESOV1_SIGNER_STATE || '/var/lib/esov1-signer';
  fs.mkdirSync(stateDir, { recursive: true, mode: 0o700 });
  const host = '127.0.0.1';
  const port = Number(process.env.ESOV1_SIGNER_PORT || 39181);
  if (port !== 39181 && !(port > 0 && port < 65536 && process.env.NODE_ENV === 'test')) throw new Error('invalid port');
  const server = createApp({ privateKeyPem, adminToken, stateFile: path.join(stateDir, 'state.json') });
  server.listen(port, host, () => console.log(`esov1-signer listening on ${host}:${port}`));
  const shutdown = () => server.close(() => process.exit(0));
  process.on('SIGTERM', shutdown);
  process.on('SIGINT', shutdown);
}

if (require.main === module) main();
module.exports = { createApp };
