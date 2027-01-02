'use strict';
// Server-side only. The private key is written to a root-only directory and is
// never printed or sent by the signer HTTP service.
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { publicKeyDocument } = require('./lib.cjs');

const dir = process.argv[2];
if (!dir) throw new Error('usage: node keygen.cjs <root-only-directory>');
fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
const privateFile = path.join(dir, 'signing-key.pem');
if (fs.existsSync(privateFile)) throw new Error('refusing to overwrite an existing signing key');
const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
const privatePem = privateKey.export({ type: 'pkcs8', format: 'pem' });
fs.writeFileSync(privateFile, privatePem, { mode: 0o600, flag: 'wx' });
const publicDoc = publicKeyDocument(privatePem);
fs.writeFileSync(path.join(dir, 'public-key.json'), JSON.stringify(publicDoc, null, 2) + '\n', { mode: 0o644 });
console.log(JSON.stringify(publicDoc, null, 2));
