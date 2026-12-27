// POST https://floppaos.pages.dev/report: a problem report that someone sent with the button in FloppaOS Dual Boot or on a
// page of System Settings in FloppaOS (packages/floppaos-setup/report).
//
// Plain text, at most 64 KB. Goes to the private folder reports/ of the R2 bucket (functions/download/ never serves it), is
// deleted after 30 days by the bucket's own rule, and is stored without the sender's IP address. The answer is a short
// number the sender can tell us. At most 200 a day, so nobody can fill the bucket.
//
// SPDX-License-Identifier: GPL-3.0-or-later

const MAX = 65536;
const PER_DAY = 200;
const LETTERS = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // 32, none that look alike

const answer = (status, text) =>
  new Response(text + "\n", {
    status,
    headers: {
      "Content-Type": "text/plain; charset=utf-8",
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
      "Strict-Transport-Security": "max-age=31536000; includeSubDomains",
      "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'",
    },
  });

async function read(request) {
  const parts = [];
  let size = 0;
  for await (const part of request.body ?? []) {
    size += part.length;
    if (size > MAX) return null;
    parts.push(part);
  }
  return new TextDecoder().decode(await new Blob(parts).arrayBuffer());
}

export async function onRequest({ request, env }) {
  if (request.method !== "POST") return answer(405, "Method not allowed");
  // Browsers always name the page a POST comes from. The app does not: other websites cannot use this.
  if (request.headers.has("Origin")) return answer(403, "Only for the app");
  const text = await read(request);
  if (text === null) return answer(413, "Too long");
  if (!text.startsWith("FloppaOS ")) return answer(400, "Not a report");
  const day = new Date().toISOString().slice(0, 10);
  const today = await env.RELEASES.list({ prefix: `reports/${day}/`, limit: PER_DAY });
  if (today.objects.length >= PER_DAY) return answer(429, "Too many reports today");
  const number = Array.from(crypto.getRandomValues(new Uint8Array(6)), (b) => LETTERS[b % 32]).join("");
  await env.RELEASES.put(`reports/${day}/${number}.txt`, text, { httpMetadata: { contentType: "text/plain; charset=utf-8" } });
  return answer(200, number);
}
