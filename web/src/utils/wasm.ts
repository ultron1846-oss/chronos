// WASM initialization and module loading

let wasmModule: any = null;
let wasmLoaded = false;
let wasmLoadPromise: Promise<void> | null = null;

export async function initWasm(): Promise<void> {
  if (wasmLoaded) return;
  if (wasmLoadPromise) return wasmLoadPromise;

  wasmLoadPromise = (async () => {
    try {
      // Dynamic import of the WASM module
      // The module will be at /pkg/ultron_cli.js after wasm-pack build
      const module = await import('../pkg/ultron_cli.js');
      await module.default();
      wasmModule = module;
      wasmLoaded = true;
      console.log('Ultron WASM module loaded successfully');
    } catch (error) {
      console.error('Failed to load WASM module:', error);
      throw new Error('Failed to load WASM module. Run `npm run wasm:build` first.');
    }
  })();

  return wasmLoadPromise;
}

export function getWasmModule() {
  if (!wasmLoaded) {
    throw new Error('WASM not initialized. Call initWasm() first.');
  }
  return wasmModule;
}

export function isWasmLoaded(): boolean {
  return wasmLoaded;
}