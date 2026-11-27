import { NextRequest, NextResponse } from 'next/server';
import { verifySessionToken } from '@/lib/session';

const VALID_USERS = new Set(['mark', 'bec', 'jim', 'stan', 'prajna']);

export async function middleware(request: NextRequest) {
  const pathname = request.nextUrl.pathname;

  if (
    pathname === '/login' ||
    pathname.startsWith('/_next/') ||
    pathname === '/favicon.ico'
  ) {
    return NextResponse.next();
  }

  const username = await verifySessionToken(request.cookies.get('wesplit_session')?.value);

  if (!username || !VALID_USERS.has(username)) {
    return NextResponse.redirect(new URL('/login', request.url));
  }

  return NextResponse.next();
}

export const config = {
  matcher: [
    '/((?!_next/static|_next/image|favicon.ico|.*\\.(?:svg|png|jpg|jpeg|gif|webp|ico|css|js|map|txt|xml)$).*)',
  ],
};
