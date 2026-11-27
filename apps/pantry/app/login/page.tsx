import Link from "next/link";
import LoginForm from "@/components/LoginForm";

export default async function LoginPage({
  searchParams,
}: {
  searchParams: Promise<{ next?: string }>;
}) {
  const { next } = await searchParams;
  let safeNext = "/";
  if (next && next.startsWith("/") && !next.includes("\\") && !/[\u0000-\u001f\u007f]/.test(next)) {
    try {
      if (new URL(next, "https://app.local").origin === "https://app.local") {
        safeNext = next;
      }
    } catch {
      safeNext = "/";
    }
  }

  return (
    <main className="mx-auto max-w-md p-4 sm:p-8">
      <h1 className="page-title">Log in</h1>
      <p className="mt-1 text-sm text-[#7a6a5d]">
        Sign in to your pantry account.
      </p>
      <div className="mt-6">
        <LoginForm next={safeNext} />
      </div>
      <p className="mt-4 text-sm text-[#7a6a5d]">
        No account?{" "}
        <Link href="/signup" className="text-terracotta hover:underline">
          Sign up
        </Link>
      </p>
    </main>
  );
}
