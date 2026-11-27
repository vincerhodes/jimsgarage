const encoder = new TextEncoder();
export const SESSION_MAX_AGE_SECONDS = 60 * 60 * 24 * 14;

function sessionSecret(): string | null {
  return process.env.WESPLIT_SESSION_SECRET || process.env.WESPLIT_PASSWORD || null;
}

async function signingKey(): Promise<CryptoKey | null> {
  const secret = sessionSecret();
  if (!secret) return null;
  return crypto.subtle.importKey(
    'raw',
    encoder.encode(secret),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign', 'verify'],
  );
}

function encodeBase64Url(bytes: Uint8Array): string {
  let binary = '';
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
}

function decodeBase64Url(value: string): Uint8Array<ArrayBuffer> | null {
  if (!/^[a-zA-Z0-9_-]{43}$/.test(value)) return null;
  try {
    const binary = atob(value.replace(/-/g, '+').replace(/_/g, '/'));
    const bytes = new Uint8Array(binary.length);
    for (let index = 0; index < binary.length; index += 1) {
      bytes[index] = binary.charCodeAt(index);
    }
    return bytes;
  } catch {
    return null;
  }
}

export async function createSessionToken(username: string): Promise<string | null> {
  const key = await signingKey();
  if (!key) return null;
  const expiresAt = Math.floor(Date.now() / 1000) + SESSION_MAX_AGE_SECONDS;
  const payload = `${username}.${expiresAt}`;
  const signature = await crypto.subtle.sign('HMAC', key, encoder.encode(payload));
  return `${payload}.${encodeBase64Url(new Uint8Array(signature))}`;
}

export async function verifySessionToken(token: string | undefined): Promise<string | null> {
  if (!token) return null;
  const parts = token.split('.');
  if (parts.length !== 3) return null;
  const [username, expiry, encodedSignature] = parts;
  if (!/^\d{1,12}$/.test(expiry)) return null;
  const expiresAt = Number(expiry);
  if (!Number.isSafeInteger(expiresAt) || expiresAt <= Math.floor(Date.now() / 1000)) return null;
  const signature = decodeBase64Url(encodedSignature);
  const key = await signingKey();
  if (!signature || !key) return null;
  const payload = `${username}.${expiry}`;
  const valid = await crypto.subtle.verify('HMAC', key, signature, encoder.encode(payload));
  return valid ? username : null;
}
