# Feature 2 — Coffee Tracker

> Status: Complete

## Data Model (in `apps/crema/prisma/schema.prisma`)

```prisma
model Bean {
  id        String    @id @default(cuid())
  name      String
  roaster   String?
  origin    String?
  variety   String?
  roastDate DateTime
  notes     String?
  archived  Boolean   @default(false)
  createdAt DateTime  @default(now())
  brews     BrewLog[]
}

model BrewMethod {
  id     String    @id @default(cuid())
  label  String    @unique   // e.g. "Espresso — Lelit Bianca", "V60 pour-over"
  brews  BrewLog[]
}

model BrewLog {
  id        String     @id @default(cuid())
  beanId    String
  bean      Bean       @relation(fields: [beanId], references: [id])
  methodId  String
  method    BrewMethod @relation(fields: [methodId], references: [id])
  brewDate  DateTime   @default(now())
  grindSize String?    // free text: "12 clicks", "3.5" — varies by grinder
  rating    Int?       // 1–5
  notes     String?
  createdAt DateTime   @default(now())
}
```

- **Bean age is never stored** — derived as `brewDate - bean.roastDate` in days, at query/render time.
- `archived` hides finished bags from the dashboard while keeping history.

## API Routes

| Route | Method | Purpose |
|---|---|---|
| `app/api/beans/route.ts` | GET / POST | List active beans (with brew count) / create bean |
| `app/api/beans/[id]/route.ts` | GET / PATCH | Bean detail + brew logs / archive/unarchive |
| `app/api/beans/[id]/brews/route.ts` | POST | Add a brew log |
| `app/api/brew-methods/route.ts` | GET | List methods for the dropdown |

## UI

```
app/coffee/
├── page.tsx                 # dashboard: active bean cards (name, roaster, roast date,
│                            #   current age in days, brew count) + "Add bean" form
├── [beanId]/page.tsx        # bean detail: info header, brew log table, "Log brew" form
components/
├── BeanCard.tsx             # dashboard card
├── BeanForm.tsx             # client: create bean
├── BrewLogTable.tsx         # date, method, grind, age-at-brew (derived), rating stars, notes
├── BrewLogForm.tsx          # client: method dropdown (from API), brewDate picker with
│                            #   LIVE age-at-brew preview, grindSize, 1–5 star input, notes
└── ArchiveToggle.tsx        # client: archive/unarchive
```

- Pages are server components fetching via Prisma; only forms/toggles are client components.
- Star rating: 1–5 clickable stars, optional.

## Acceptance Criteria

- Create a bean via UI → appears on `/crema/coffee` dashboard with correct current age in days
- Log two brews with different dates → table shows correct derived age-at-brew for each (verify: `brewDate - roastDate` in days)
- Archiving a bean removes it from the dashboard but `/crema/coffee/[id]` still renders its history
- Method dropdown is populated from the seeded `BrewMethod` rows, not hardcoded
- Rating validates 1–5 server-side; out-of-range POST returns 400
- `npm run build` passes
