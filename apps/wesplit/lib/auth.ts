import { createHash, timingSafeEqual } from 'node:crypto';
import { cookies } from 'next/headers';
import { verifySessionToken } from '@/lib/session';

const VALID_USERS = new Set<string>(['mark', 'bec', 'jim', 'stan', 'prajna']);
const LOGIN_WINDOW_MS = 15 * 60 * 1000;
const LOGIN_LIMIT = 10;
const loginBuckets = new Map<string, { count: number; resetAt: number }>();

export function isValidUser(username: string): boolean {
  return VALID_USERS.has(username);
}

export function checkLoginRateLimit(ip: string): boolean {
  const now = Date.now();
  if (loginBuckets.size > 1000) {
    for (const [key, bucket] of loginBuckets) {
      if (bucket.resetAt <= now) loginBuckets.delete(key);
    }
  }
  const bucket = loginBuckets.get(ip);
  if (!bucket || bucket.resetAt <= now) {
    loginBuckets.set(ip, { count: 1, resetAt: now + LOGIN_WINDOW_MS });
    return true;
  }
  bucket.count += 1;
  return bucket.count <= LOGIN_LIMIT;
}

export async function getCurrentUser(): Promise<string | null> {
  const cookieStore = await cookies();
  const username = await verifySessionToken(cookieStore.get('wesplit_session')?.value);
  return username && isValidUser(username) ? username : null;
}

export function verifyAppPassword(password: string): boolean {
  const expected = process.env.WESPLIT_PASSWORD;
  const actualDigest = createHash('sha256').update(password).digest();
  const expectedDigest = createHash('sha256').update(expected ?? '').digest();
  return Boolean(expected) && timingSafeEqual(actualDigest, expectedDigest);
}
