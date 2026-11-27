import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  output: "standalone",
  async redirects() {
    return [
      { source: "/index.html", destination: "/", permanent: true },
      { source: "/itinerary.html", destination: "/itinerary", permanent: true },
      { source: "/study.html", destination: "/study", permanent: true },
      { source: "/planning.html", destination: "/planning", permanent: true },
      { source: "/index-archive.html", destination: "/archive", permanent: true },
    ];
  },
  async headers() {
    return [
      {
        source: "/:path*",
        headers: [
          { key: "X-Content-Type-Options", value: "nosniff" },
          { key: "X-Frame-Options", value: "SAMEORIGIN" },
          { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
        ],
      },
    ];
  },
};

export default nextConfig;
