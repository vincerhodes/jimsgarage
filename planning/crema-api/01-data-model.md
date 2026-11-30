# crema-api — Data Model

> Status: Planning
> Date: 2026-07-25
> Purpose: Field-by-field schema definitions for all record types. Phase 1 implements these as JSON Schema files under `crema-api/schemas/`.

## Conventions

- One YAML file per record. Filename = slug: lowercase, hyphens, no accents (`data/varieties/caturra.yaml`).
- Every record has `slug` matching its filename.
- Every record has `source:` — URL or citation string. Required. No source = no merge.
- All text English. Metric units only.
- Unknown values: omit the field, never `"unknown"` / `null`.

## variety

Coffee variety/cultivar. Species-level entries (arabica, robusta/canephora, liberica) are also `kind: variety` records with `species` set to themselves.

```yaml
slug: typica
name: Typica
species: arabica            # arabica | canephora | liberica | ...
parent: null                # parent variety slug, e.g. bourbon for pink-bourbon
aliases: []                 # e.g. ["Criollo", "Arabigo"]
origin_region: Ethiopia     # where the variety was first selected/cultivated
description: >-             # 2-4 sentences, hand-written, cite source
  ...
traits:
  yield: low                # low | medium | high
  cup_quality: high         # low | medium | high
  disease_resistance: low   # low | medium | high
  altitude_min_m: 1200
  altitude_max_m: 2200
flavor_tags: [floral, citrus, sweet]   # from SCA flavor wheel vocabulary
source: https://varieties.worldcoffeeresearch.org/en/varieties/typica
```

## origin

Producing country or notable region. Regions nest via `country:`.

```yaml
slug: ethiopia
name: Ethiopia
kind: country               # country | region
country: null               # region records point at parent country slug
harvest_months: [10, 11, 12, 1]
annual_production_60kg_bags: 8350000   # nullable; from ICO
varieties_common: [heirloom, typica]
processes_common: [washed, natural]
description: >-
  ...
source: https://www.icocoffee.org/
```

## process

Post-harvest processing method.

```yaml
slug: washed
name: Washed
aliases: [wet process]
description: >-
  ...
steps: [depulp, ferment, wash, dry]   # ordered shorthand
typical_flavor: [clean, bright, acidic]
source: <citation>
```

## equipment

Three subtypes, distinguished by `category`. Shared fields:

```yaml
slug: df64-gen-2
brand: Turin
model: DF64 Gen 2
category: grinder           # grinder | brewer | espresso-machine
price_tier: mid             # budget < $150 | mid < $500 | prosumer < $1500 | premium >= $1500 | commercial
description: >-
  ...
source: <manufacturer or reputable review URL>
```

### grinder extras

```yaml
specs:
  burr_type: flat           # flat | conical
  burr_size_mm: 64
  burr_material: steel
  adjustment: stepless      # stepless | stepped
  retention: low            # low | medium | high (single-dose suitability)
  use: [espresso, filter]   # what it can realistically grind for
```

### brewer extras

```yaml
specs:
  method: pour-over         # pour-over | immersion | hybrid | pressure
  material: [ceramic]
  capacity_ml: 600
brew_defaults:              # starting-point recipe
  dose_g: [15, 30]
  ratio: [1:15, 1:17]
  water_temp_c: [92, 96]
  grind: medium-fine
```

### espresso-machine extras

```yaml
specs:
  boiler: dual              # single | heat-exchanger | dual | thermoblock
  pid: true
  pump: rotary              # vibratory | rotary
  group_head_mm: 58
  preinfusion: true
```

## Validation rules (for schemas/*.schema.json)

- `slug`: `^[a-z0-9]+(-[a-z0-9]+)*$`
- enum fields exactly as listed above
- `source`: non-empty string, prefer URL
- `flavor_tags` / `typical_flavor`: warn (not error) on values outside SCA flavor wheel list — lexicon lives at `data/_lexicon/flavor-wheel.yaml`
