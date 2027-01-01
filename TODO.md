# Studio to-do

## Biome assets and generators

The 30 December 2026 audit covered 120 integration kits and 26 biome palettes. Keep catalogue-wide AAA
sign-off on hold. Retain the reviewed stock for its tested uses while the work below is open.

Numbers match the audit workbook and `priorities.csv`. Start with [P0](#p0-release-blockers).
Use the [first retests](#first-retests) after each relevant fix. Check off a task when its acceptance
checks pass and add the tested generator, store and engine revisions plus an evidence link beside it.
For recurring checks, record the release tested and repeat when its inputs change.

### P0 release blockers

- [ ] **01 · Reproduce the studio catalogue** (Studio + Assets). Select a compatible recipe, source lock,
  LFS payloads and SDK. The audit resolved all 20 starter plans against integration stock, two against
  the local mount and none against the pin. Verify the lock offline and resolve all declared plans
  from an independent checkout.
- [ ] **02 · Reconcile the family recipe** (World Builder · Landscapes). Review `families.json` and update
  both ingredient locks together. Both readers must accept the recipe and all source images in clean builds.
- [ ] **03 · Restore landmark generation** (World Builder · Craft). Fix the street and member scene handling
  in the frontage aisle check. Build and verify `belltower`, `merchant-row` and ordinary member families
  from clean folders, preserving access metadata.
- [ ] **04 · Stabilise four concept approvals** (World Builder · Craft). Pin rendering, colour, sampling and
  encoding for `maple-court`, `salal-bank`, `sound-jar` and `willow-copse`. Match approved bytes twice on
  clean supported hosts or obtain explicit visual approval of a new version. Keep the existing approval rule.
- [ ] **05 · Fix direct model import** (World Builder · Export + Engine · Import). Resolve
  `KHR_mesh_quantization` for 15 original models and 39 extracted prop levels. Recheck all advertised
  formats with the public SDK and compare standalone, instanced and assembled deck shading.
- [ ] **06 · Restore prebuilt prop lookup** (World Builder · Grove + Assets). Reconcile generator inputs
  and stock fingerprints for 13 integration and eight mounted misses. Verify a real cache hit for each
  advertised prop and test generation with an empty cache separately.
- [x] **07 · Support cushion moss in general patches** (World Builder · Plants). Allow an explicit mat
  footprint with zero stem radius. Load both forms at all three levels. Retain valid rock attachments,
  invalid-site rejection and positive stem checks for upright plants.
  Retested 31 December in the working trees based on World Builder `29223b3f6af6`, Assets `f4a930b7c7ee`
  and Engine `e9bca73caca4`. All six meshes passed the packed placement and rim tests. Rock relief,
  host normals and overhang rejection passed too. See the [placement tests](world-builder/landscapes/factory/scripts/grove/sdk-species.test.mjs),
  [rock tests](world-builder/landscapes/factory/scripts/grove/plant-performance.test.mjs)
  and [local run](projects/plant-performance-1231/tests-final.log).
- [ ] **08 · Restore the default Nipa Reach launch** (World Builder · Landing). Check berth, route, hull
  and propeller clearance during placement. Build the unedited starter twice. Walk, board and depart at
  low, mean, high and surge water levels without grounding or pier strikes. The relocated wharf was a diagnostic.

### P1 quality and reliability

- [ ] **09 · Review and version 16 changed payloads** (World Builder · Craft and Soil + Assets). Compare
  12 shopfronts, three doors and lagoon sand up close, at street distance and far away in day, night
  and rain. Check sockets, motion and maps. Record provenance, proof and an explicit release decision for each.
- [x] **10 · Preserve plant silhouettes across LODs** (World Builder · Botanicals). Review the 24 flagged
  forms in nine species, starting with alder, dogwood, huckleberry and salmonberry. Inspect overlap below
  70% and resolve or explain every result below 50%. These are proposed review thresholds. Test actual
  crossings both ways in wind and backlight, including roots, branch continuity and masked contacts.
  Retested 31 December in working trees based on World Builder `29223b3f6af6`, Assets `f4a930b7c7ee`
  (index `edb07e270450`) and Engine `e9bca73caca4`. Reproduced all 25 original scores. The weakest
  matched view improved from 13.74% to 72.84%. The updated plants also cleared 70% in the wider test.
  Checked 75 delivered meshes through the transition in both directions. See the [score sheet](projects/plant-performance-1231/crossings/flagged.csv),
  [distance film](projects/plant-performance-1231/Crossings.mp4) and [remaining visual limits](projects/plant-performance-1231/REPORT.md#what-survives-a-camera-move).
- [ ] **11 · Budget the fuller crowns** (World Builder · Ecology + Engine · Vegetation). The 13 improved
  forms increased distant image memory at middle detail from 78 to 204 MiB. Count 64, 128 and 256 px
  views, check both size thresholds, shadows, density, alpha and reuse. Compare locked-exposure native
  and web routes against stock and agree a budget per level before promotion.
  In the same builds as 10, all 13 updated models together need 275.93 / 77.98 / 19.50 MiB of
  distant images at near / middle / far source detail. In the 1 January replay of 1,152 Metal pairs,
  near opaque rendering cost fell within control variation. The middle and far medians rose by 16% and
  26% against stock. Whole-frame results varied widely. [Measurements and proposed limits](projects/plant-performance-1231/REPORT.md#choosing-a-canopy-budget)
  cover the same cameras on native and web. Check the densest view and the alders on the target device.
  A second pass on 1 January kept the fuller meshes fixed on both sides. With Engine `e9bca73caca4`
  and World Builder `29223b3f6af6` plus the [recorded working changes](projects/plant-lods-0101/sources.json),
  all 18 native image memory readings matched the estimates above. In a 7,120-plant flight, median
  GPU time fell 22.1% / 17.1% on Metal and 26.9% / 23.5% on Chrome WebGPU for middle / far detail. Both
  ran on one shared M3 Max. The lighter grove saved much less. See the [camera comparisons](projects/plant-lods-0101/Review/index.html),
  [results and limits](projects/plant-lods-0101/REPORT.md) and [repeatable game](projects/plant-lods-0101/Forest/README.md).
  The clean rebuild reproduced all 147 GLBs byte for byte. Across 980 camera samples, both renderers
  submitted the same counts per form at each level. The [level comparison](projects/plant-lods-0101/Review/levels.html)
  shows why distance matters. With the new renderer the far models saved 11% at the 55 m overlook
  and cost 12% more than middle at 245 m. Three far alder forms were still drawing meshes there.
  The 247-plant fixed shots still cost 9% / 12% more GPU time on Metal and 11% / 8% more on WebGPU
  than the thinner historical stock. Keep open for target-device timing and budget agreement.
  The [automatic selection pass](projects/plant-adaptive-0101/REPORT.md) on the same base revisions
  with [new generator and engine changes](projects/plant-adaptive-0101/sources.json) cut the 7,120-plant
  flight's main plant mesh triangles by 56.5% and sun shadow mesh triangles by 51.0% against fixed middle.
  Median paired GPU time fell 2.1% on Metal and 2.6% on WebGPU. The thirteen forms shared 73.48 MiB
  of distant images. [Compare both modes in motion](projects/plant-adaptive-0101/Review/index.html).
- [ ] **12 · Repair mesh and tangent defects** (World Builder · Craft). Eliminate 1,088 zero-area faces.
  Inspect 45,880 collapsed UV triangles on normal-mapped parts, document intentional point samples and
  regenerate valid tangent frames. Check wet highlights in grazing light.
- [ ] **13 · Preserve imported material data** (World Builder · Export + Engine · Materials). Retain fir
  specular response and non-wind timber and rock colours without disturbing wind data. Rebuild Grey Tarn,
  Heartwood, Silk Cotton and Muskeg. Compare cook logs and dry, wet and moving-light images to references.
- [ ] **14 · Remove the opening flash and dark treeline bands** (World Builder · Horizon + Engine · Materials).
  Isolate first-frame lighting and render history at the Nipa wharf. Check four water levels, both directions
  across the horizon seam and nearby Muskeg views for a continuous canopy from the first frame.
- [ ] **15 · Diagnose eight incomplete starts** (Engine · Streaming). Repeat Harbour, Night Line and Black
  April cold and warm, idle and under load. Time preparation, upload, first geometry and full visibility.
  Preserve timeout logs and confirm that all models appear by the agreed deadline on each target.
- [ ] **16 · Define platform budgets** (Engine + World Builder + Showcases). Agree devices, resolution,
  quality, camera ranges and visible counts. Profile grass, distant views, water, reflections, clouds,
  streaming and shadows. Record p50, p95 and p99 frame times, memory, cold load and traversal hitches.
  Verify each role on target hardware. The single M3 Max sample at 720p is a baseline.
- [ ] **17 · Set distance and instance limits** (World Builder · Kit families). Review 18 single
  representations and six shell options. Give each role measured LODs or explicit distance and count caps.
  Preserve collision, sockets and materials. Check repetition, occlusion, fades, animation and shadows.
- [ ] **18 · Validate animation and interaction** (World Builder · Cast and Machines + Engine · Animation).
  Review all 18 clips at supported rates, especially walking, turns, feet, guide legs, boatman shoulders,
  finger limitations and bird flight. Test doors, wheels, steering, winch, rope and attachments under load.
  Check for exposed seams, contact errors, slipping and collisions.

### P2 recurring checks

- [ ] **19 · Review surface response and repetition** (World Builder · Surfaces + Engine · Materials).
  Match dry, wet, snow and sloping views for 25 ground surfaces and inspect 43 masked materials. Check
  mips, highlights, puddles and leaves from shoe height to the horizon for bleed, shimmer and repeated patterns.
- [ ] **20 · Review all 26 palettes across seeds** (World Builder · Placement + Showcases). Use the
  [biome checks](#biome-checks) below. Verify focal species, age, ecological zones, wet margins, scale and
  repetition. Capture ordinary, adverse, close and traversal views on each supported path. In the private
  thornveld trial, profile dry red grass first. It accounted for the full middle and far triangle increase.
- [ ] **21 · Keep publication evidence current** (Assets + World Builder). Reconcile 34 preview or notice
  changes and 15 metadata differences. Record rights, recipe, generator inputs, proof settings, version,
  role limits and fallbacks. Verify reproducible on-demand builds and stale-input rejection. CI should
  accept identical approved bundles or explicitly reviewed changes. Generate proof from the game package.
  Keep sweet thorn private until its rights and publication review are complete.

### First retests

These 38 kits need a clean rebuild, a delivery fix or review of a changed payload. Four starter plans
request 25 of them by name when stock is empty. Each row lists only the IDs newly covered at that step.
Test each kit directly as well. A request in a plan does not establish visibility or a successful import.

| Starter or fixture | New kits | Audit IDs |
| --- | ---: | --- |
| Harbour | 17 | `belltower`, `merchant-row`, `sound-jar`, `trail-board`, `trail-board-dark`, `trail-board-pale`, `trail-pile`, `trail-post`, `trail-rail`, `aux-trois-mats`, `cafe-des-voiles`, `ferryhouse`, `la-boussole`, `la-mouette`, `pain-du-quai`, `portulans`, `quayside` |
| Night Line | 6 | `banyan-medic`, `blue-hour`, `coil-sound`, `jade-wave`, `nine-moons`, `orbital-link` |
| Flood Watch | 1 | `riverwatch` |
| Storm Bar | 1 | `lagoon-sand` |
| Direct only | 13 | `maple-court`, `salal-bank`, `willow-copse`, `rock`, `windthrow`, `caldera-crust`, `canyon-talus`, `grotto-limestone`, `impact-breccia`, `tarn-erratic`, `waylamp`, `waymark`, `cushionmoss` |

Retest Nipa Reach separately for task 08, then repeat all 20 starter plans and builds.

<details>
<summary>Other 82 kits by primary review task</summary>

These groups identify the first check for each kit. Material, motion and publishing checks still apply
where relevant.

- **10 · Review silhouette (9)** — `alder`, `bleedingheart`, `deerfern`, `dogwood`, `foamflower`, `huckleberry`, `ladyfern`, `salmonberry`, `trillium`.
- **17–18 · Confirm role limits and interaction (20)** — `awning`, `boatman`, `delivery-cart`, `dock-winch`, `docker`, `drift-gauge`, `egret`, `fishery`, `guide`, `harbour-rig`, `heron`, `metro`, `net-house`, `salt-house`, `shelter`, `skiff`, `skywalk`, `terrace`, `warden`, `wharf`.
- **19–20 · Verify in a representative scene (53)** — `alpine-outwash`, `baobab`, `bigleaf`, `blackspruce`, `bluestem`, `bromeliad`, `burnt-duff`, `camas`, `cattail`, `cecropia`, `cedar`, `cedar-duff`, `ceiba`, `cottongrass`, `forest-tread`, `garryoak`, `harbour-flags`, `heliconia`, `hemlock`, `herd-trace`, `impact-fines`, `kelp-shingle`, `lava-clinker`, `leaf-mould`, `leatherfern`, `licorice`, `mangrove`, `manzanita`, `mesa-sand`, `nipa`, `pack-dust`, `pale-ash`, `palmetto`, `playa-crust`, `polypore`, `poppy`, `quaystone`, `rain-asphalt`, `ratibida`, `reef-lag`, `sawgrass`, `seaoats`, `sedge-hummock`, `sicklebush`, `spate-mud`, `themeda`, `tidal-peat`, `treefern`, `tundra-mat`, `umbrellathorn`, `violet-clay`, `wash-lag`, `wind-sheet`.

</details>

### Biome checks

Use matched seeds and camera routes. Test reduced tuft and litter detail wherever present. Repeat the
nine ecology studies on the intended integration release and the Nipa diagnostic on the default route.

<details>
<summary>Task 20 by palette and starter</summary>

| Palette | Starter | Focus for the next review |
| --- | --- | --- |
| badlands | Dry Pass | Wind ripples at walking height, repeated shelves, market wear and rock spacing. |
| banded-clay | Violet Cut | Ash, clay and outwash boundaries on slopes, tuft contact and rain runoff. |
| baobab-woodland | Long Shadow · ecology | Stage a mature baobab. Inspect trunk cavities, grass overdraw and distant crown cost. |
| cedar-swamp | Cedar Mere, Flood Watch, Freshet | Alder, ladyfern and salmonberry LODs, gusts, spray edges, debris and wet gravel. |
| ceiba-bank | Silk Cotton · ecology | Mature buttress, saplings, host plants, gusts, canopy occlusion, light and memory. |
| cirque | Grey Tarn | Fir cost, inclined root and stump contact, snow, boulders and trail lamp shadows. |
| coast-scrub | Kelp Cove | Shrub spacing, sheltered slopes and exposed crest wind shaping. |
| coastal-tundra | Thaw Pond | Wet hollows, sedge hummocks, cotton grass and ice in the full scene. |
| commercial | Night Line | Cold start, shop variety, repeated windows, reflections, rear transitions and awning access. |
| doline | Blind Choir | Rim vegetation LODs, roots, rock undersides, overhang collision and exposure entering shade. |
| ferrous-drift | After Perihelion | Crater scale, fragment repetition and dust direction under grazing light. |
| foreshore | Storm Bar | Tidal grading, sea oats, salt spray and lagoon sand on a beach slope. |
| long-rains | Rainshadow · ecology | Match the dry seed. Review grass wind phase, patch rhythm, saturation and shade. |
| manzanita-ridge | Resprout · ecology | Burls, twisting branches, bloom density, post-fire recovery and poppy mip coverage. |
| muskeg | Muskeg · ecology | Pool spacing, snow traps, spruce needles, moss patch loading and treeline bands. |
| nipa-creek | Nipa Reach · diagnostic | Default berth, hull, propeller, mooring and supports over the tide range, first frame and treeline. |
| oak-meadow | Blue Hour · ecology | Camas variation under mature oak, backlighting, shadows and winter coverage. |
| painted-mesa | Red Notice | Sandstone cap and wash gravel transitions, crack continuity along the rim. |
| rain-coast | Heartwood · ecology | Fir cost, salmonberry, deerfern, maple and litter LODs from under the canopy and across the valley. |
| red-tide | Last Ferry | Tidal mangrove roots, leaf layers in spray, local shadows and pier approach. |
| regolith | Dark Compass | Grain to boulder scale in harsh sun, track contrast and repeated breccia. |
| rift-zone | Black April | Cold start, lava margins, clinker, masks at dawn and night, growth on hot surfaces. |
| salt-pan | Pale Signal | Close cracks, distant repetition, salt, mud and sediment under low sun. |
| short-grass | Rainshadow · ecology | Match long-rains roots. Check seasonal thinning, colour, triangle count and alpha cost. |
| sound | Harbour, High Street | Loading, alder and salmonberry LODs, boards, shop repetition, moorings, doors and wet quay joins. |
| tallgrass | Switchback · ecology | Wind continuity, coneflower visibility, overdraw and shadows up close and on the hillside. |

</details>

### Local audit evidence

The original review lives in the gitignored `projects/biome-audit-1230/` directory on the audit machine.
When available, open `index.html` for visuals and `AUDIT.md` for findings. Use `priorities.csv` for the
original acceptance criteria, `retest.csv` for direct test records, `release.csv` for individual kit checks
and `biome-actions.csv` for camera references. Keep current task status here so a fresh clone has the handoff.
