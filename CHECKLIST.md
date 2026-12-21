# Build / publish checklist (to execute in Dreamport module workflow)

1. Create a module repo/folder following https://github.com/SomniumSpace/dreamport
2. Add GitHub topic: `dreamport-module`
3. Implement WASM reader `boneworks-unity-assets`
4. Ensure module can:
   - index Unity SerializedFiles from BONEWORKS/BONEWORKS_Data
   - resolve PPtr externals (level -> sharedassets)
   - read mesh buffers (inline + streamData/.resS when needed)
   - read Texture2D metadata and pixels (support .resS ranges; avoid full 1.49GB load)
5. Publish release with `manifest.json` + `boneworks_unity_assets.wasm`
6. Update pattern draft to `reader: "module"` + module ref
