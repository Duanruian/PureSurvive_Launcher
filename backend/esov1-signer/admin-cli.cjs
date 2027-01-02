'use strict';
// Run this on the signer host as root (normally over the existing SSH channel).
const fs = require('node:fs');
const path = require('node:path');

const [command, requestFile, outputFile] = process.argv.slice(2);
if (command !== 'sign' || !requestFile || !outputFile) {
  throw new Error('usage: node admin-cli.cjs sign <request.json> <output.signed.json>');
}
const tokenFile = process.env.ESOV1_SIGNER_ADMIN_TOKEN_FILE || '/etc/esov1-signer/admin-token';
const endpoint = process.env.ESOV1_SIGNER_URL || 'http://127.0.0.1:39181/v1/admin/sign';
const token = fs.readFileSync(tokenFile, 'utf8').trim();
const request = JSON.parse(fs.readFileSync(requestFile, 'utf8'));

(async () => {
  const response = await fetch(endpoint, {
    method: 'POST',
    headers: { authorization: 'Bearer ' + token, 'content-type': 'application/json' },
    body: JSON.stringify(request),
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) throw new Error(`signer returned HTTP ${response.status}`);
  const signed = await response.json();
  fs.writeFileSync(path.resolve(outputFile), JSON.stringify(signed, null, 2) + '\n', { encoding: 'utf8', mode: 0o644, flag: 'wx' });
  console.log(`signed sequence=${JSON.parse(Buffer.from(signed.payload, 'base64url').toString('utf8')).sequence} keyId=${signed.keyId}`);
})().catch((error) => { console.error(error.message); process.exitCode = 1; });
