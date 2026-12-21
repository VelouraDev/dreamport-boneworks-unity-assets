# BONEWORKS Unity Assets — Dreamport WASM Module Spec (Draft)

This document defines the intended contract for a Dreamport WASM module that can expose BONEWORKS Unity data to Somnium worlds.

## Status
- Current world prototype uses `reader: "file"` + in-world C# heuristic parsing (prototype only).
- Proper production path: Dreamport WASM module (see `Assets/missing-features.md`).

## References
- Pattern draft: `Assets/#User/boneworks/pattern-draft.json`
- Prepared catalog: `D:\DreamportGameSources\games\boneworks@boneworks-unity-data\map.json`
- Missing feature: `Assets/missing-features.md`
- Dreamport modules flow: https://github.com/SomniumSpace/dreamport (topic `dreamport-module`)

## Module identity (proposed)
- `name`: `boneworks-unity-assets`
- `version`: `0.1.0` (semver)
- `readerName`: `boneworks-unity-assets`
- `game`: `boneworks`
- `pattern`: `boneworks-unity-data`
- `wasm`: `boneworks_unity_assets.wasm`

## Pattern integration (target)
Update pattern to use module reader (schema 5 / module form as required by Dreamport):

```json
{
  "schema": 5,
  "id": "boneworks-unity-data",
  "game": "boneworks",
  "title": "BONEWORKS",
  "requires": ["BLB2-CYB-FSH4-SH9"],
  "reader": "module",
  "module": { "name": "boneworks-unity-assets", "version": "0.1.0" },
  "mode": "index",
  "root": "BONEWORKS/BONEWORKS_Data",
  "map": "* -> {name}",
  "limits": { "maxFiles": 200, "maxBytes": 5368709120 },
  "identify": [
    { "path": "BONEWORKS.exe", "size": 857736 },
    { "path": "GameAssembly.dll", "size": 33896960 }
  ],
  "store": { "service": "steam", "appId": "823500" }
}
```

(Confirm exact schema/fields against the Dreamport module SDK before publishing.)

## Input files (from catalog / index)
The module must read Unity files by catalog path (same names fetched by worlds):

### Core serialized files
- `BONEWORKS/BONEWORKS_Data/level0` ... `level25` (scene serialized files)
- `BONEWORKS/BONEWORKS_Data/sharedassets0.assets` ... `sharedassets25.assets`
- `BONEWORKS/BONEWORKS_Data/resources.assets`
- `BONEWORKS/BONEWORKS_Data/globalgamemanagers.assets`
- `BONEWORKS/BONEWORKS_Data/globalgamemanagers`

### Resource streams (streamData)
- `BONEWORKS/BONEWORKS_Data/sharedassets*.assets.resS`
- `BONEWORKS/BONEWORKS_Data/sharedassets*.resource`
- `BONEWORKS/BONEWORKS_Data/resources.assets.resS`
- `BONEWORKS/BONEWORKS_Data/resources.resource`
- `BONEWORKS/BONEWORKS_Data/StreamingAssets/*` (already standard formats: .obj/.mtl/etc.)

## What the world needs (output contract)
World code should be able to request logical assets, not raw Unity internals.

### Minimum viable outputs (v0.1)
1. **Level mesh export**
   - Input: `levelN`
   - Output: mesh data (vertices/normals/uvs/indices/submeshes) + transform hierarchy
   - Goal: place level geometry correctly in-world

2. **Mesh by reference**
   - Input: serialized file path + pathID (PPtr)
   - Output: mesh buffers

3. **Texture by reference**
   - Input: serialized file path + pathID
   - Output: decoded RGBA pixels + width/height (or PNG bytes)
   - Must support `.resS` streamData (sharedassets0.resS is large)

4. **Material by reference (basic)**
   - Input: serialized file path + pathID
   - Output: name + main texture ref + color/tint (basic PBR-lite fields)

### Nice-to-have (v0.2+)
- Skinned meshes / bindposes
- Prefab/GameObject reconstruction
- AudioClip extraction
- Collider shapes

## Suggested logical asset naming (catalog-facing)
To keep world code simple, expose stable logical names, for example:

- `levels/level0/scene.json` (hierarchy + renderers + refs)
- `levels/level0/meshes/<pathId>.meshbin`
- `meshes/<sourceFile>/<pathId>.meshbin`
- `textures/<sourceFile>/<pathId>.png` (or `.rgba`)
- `materials/<sourceFile>/<pathId>.json`

The exact naming should match what Dreamport module readers can expose as fetchable assets.

## Implementation notes (from prototype findings)
- BONEWORKS Unity version: `2018.4.10f1` (SerializedFile version 17, endian little).
- `level0` contains many MeshFilter/Transform refs but most mesh PPtrs are external (e.g. `sharedassets0.assets`).
- `sharedassets0.assets.resS` is ~1.49 GB: module must support range/stream reads (do not require full-file in-memory buffer).
- Prototype C# parser already validates:
  - SerializedFile header/object table parsing
  - Transform/GameObject/MeshFilter linking
  - Mesh extraction for inline meshes (simple heuristic)

## Validation checklist
- [ ] Module builds as WASM and is publishable via Dreamport flow
- [ ] Pattern validates with `reader: module` + `module.name/version`
- [ ] World can fetch `levels/level0/scene.json` (or equivalent)
- [ ] World can fetch at least one mesh and one texture from sharedassets
- [ ] `.resS`-backed texture loads without full 1.49 GB allocation in world runtime
- [ ] Existing `file`-reader pattern remains as fallback draft during migration
