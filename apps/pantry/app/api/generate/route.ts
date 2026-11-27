import { NextResponse } from "next/server";
import { z } from "zod";
import { getSessionUser } from "@/lib/auth";
import { recipeSchema } from "@/lib/recipe-schema";
import { defaultModel, isAllowedModel } from "@/lib/models";
import { buildUserPrompt, callOpenRouter } from "@/lib/openrouter";
import { rateLimit } from "@/lib/rate-limit";

const GENERATE_LIMIT = 10;
const GENERATE_WINDOW_MS = 60 * 60 * 1000;
const DAILY_GENERATE_LIMIT = 20;
const DAY_MS = 24 * 60 * 60 * 1000;

const generateBodySchema = z
  .object({
    model: z.string().max(200).optional(),
    mode: z.enum(["ingredients", "idea"]).default("ingredients"),
    idea: z.string().trim().min(3).max(500).optional(),
    ingredients: z.string().trim().min(1).max(2000).optional(),
    cuisine: z.string().trim().max(100).optional(),
    maxTime: z.number().int().positive().max(600).optional(),
    servings: z.number().int().positive().max(50).optional(),
    freeText: z.string().trim().max(1000).optional(),
  })
  .superRefine((val, ctx) => {
    if (val.mode === "idea" && !val.idea) {
      ctx.addIssue({ code: "custom", message: "idea_required", path: ["idea"] });
    }
    if (val.mode === "ingredients" && !val.ingredients) {
      ctx.addIssue({ code: "custom", message: "ingredients_required", path: ["ingredients"] });
    }
  });

export async function POST(request: Request) {
  const user = await getSessionUser();
  if (!user) {
    return NextResponse.json({ error: "unauthorized" }, { status: 401 });
  }

  let rawBody: unknown;
  try {
    rawBody = await request.json();
  } catch {
    return NextResponse.json({ error: "invalid_json_body" }, { status: 400 });
  }

  const parsedBody = generateBodySchema.safeParse(rawBody);
  if (!parsedBody.success) {
    return NextResponse.json(
      { error: "invalid_request", detail: z.prettifyError(parsedBody.error) },
      { status: 400 }
    );
  }
  const body = parsedBody.data;

  const model = body.model ?? defaultModel();
  if (!isAllowedModel(model)) {
    return NextResponse.json({ error: "unknown_model", model }, { status: 400 });
  }

  const ip = request.headers.get("x-forwarded-for")?.split(",")[0]?.trim() || "unknown";
  if (
    !rateLimit(`generate:ip:${ip}`, GENERATE_LIMIT, GENERATE_WINDOW_MS) ||
    !rateLimit(`generate:user:${user.id}`, DAILY_GENERATE_LIMIT, DAY_MS)
  ) {
    return NextResponse.json({ error: "rate_limited" }, { status: 429 });
  }

  let raw: unknown;
  try {
    raw = await callOpenRouter(model, buildUserPrompt(body));
  } catch (err) {
    const message = err instanceof Error ? err.message : "unknown";
    if (message === "missing_api_key") {
      return NextResponse.json({ error: "missing_api_key" }, { status: 500 });
    }
    return NextResponse.json({ error: "openrouter_error", detail: message }, { status: 502 });
  }

  const parsed = recipeSchema.safeParse(raw);
  if (!parsed.success) {
    return NextResponse.json({ error: "invalid_model_output" }, { status: 502 });
  }

  return NextResponse.json(parsed.data);
}
