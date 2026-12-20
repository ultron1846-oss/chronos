// WASM initialization, streaming compilation, and IndexedDB caching

import { openDB, DBSchema, IDBPDatabase } from 'idb';

// Type declaration for the WASM module
interface WasmModule {
  calculate(input: string): any;
  simplify(input: string): any;
  calculus(input: string): any;
  groebner(input: string): any;
  prove(input: string): any;
  natural_language(input: string): any;
  route_natural_language_local(input: string): any;
  get_version(): string;
  memory_usage(): number;
  free_expr(expr_id: number): void;
  ChronosEngine: new () => any;
}

interface WasmModuleMap {
  core: WasmModule;
  calculus?: WasmModule;
  proof?: WasmModule;
  neural?: WasmModule;
}

const wasmModules: WasmModuleMap = { core: null as any };
const loadPromises: Map<string, Promise<WasmModule>> = new Map();
let wasmVersion = '1.0.0';

// IndexedDB schema for caching
interface ChronosCacheSchema extends DBSchema {
  wasmModules: {
    key: string;
    value: {
      moduleName: string;
      version: string;
      hash: string;
      wasmBytes: ArrayBuffer;
      jsCode: string;
      timestamp: number;
    };
  };
  modelWeights: {
    key: string;
    value: {
      modelName: string;
      version: string;
      hash: string;
      weights: ArrayBuffer;
      timestamp: number;
    };
  };
}

let dbPromise: Promise<IDBPDatabase<ChronosCacheSchema>> | null = null;

function getDB(): Promise<IDBPDatabase<ChronosCacheSchema>> {
  if (!dbPromise) {
    dbPromise = openDB<ChronosCacheSchema>('chronos-cache', 1, {
      upgrade(db) {
        db.createObjectStore('wasmModules', { keyPath: 'moduleName' });
        db.createObjectStore('modelWeights', { keyPath: 'modelName' });
      },
    });
  }
  return dbPromise;
}

// Compute SHA-256 hash for versioning
async function computeHash(data: ArrayBuffer | string): Promise<string> {
  const encoder = new TextEncoder();
  const buffer = typeof data === 'string' ? encoder.encode(data) : new Uint8Array(data);
  const hashBuffer = await crypto.subtle.digest('SHA-256', buffer);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map(b => b.toString(16).padStart(2, '0')).join('').slice(0, 16);
}

// Streaming compilation using instantiateStreaming
async function instantiateStreamingModule(moduleName: string): Promise<WasmModule> {
  const response = await fetch(`/pkg/${moduleName}/chronos_cli_bg.wasm`);
  if (!response.ok) {
    throw new Error(`Failed to fetch WASM for ${moduleName}: ${response.statusText}`);
  }

  const wasmBytes = await response.arrayBuffer();
  const hash = await computeHash(wasmBytes);

  // Check cache
  const db = await getDB();
  const cached = await db.get('wasmModules', moduleName);

  if (cached && cached.hash === hash && cached.version === wasmVersion) {
    console.log(`[WASM] Loading ${moduleName} from IndexedDB cache`);
    const module = await WebAssembly.instantiate(cached.wasmBytes, {
      env: {
        memory: new WebAssembly.Memory({ initial: 256, maximum: 512 }),
        table: new WebAssembly.Table({ initial: 0, maximum: 0, element: 'anyfunc' }),
      },
    });
    return createWasmModule(module.instance, moduleName);
  }

  console.log(`[WASM] Streaming compilation for ${moduleName} (hash: ${hash})`);

  // Fetch JS glue code
  const jsResponse = await fetch(`/pkg/${moduleName}/chronos_cli.js`);
  const jsCode = await jsResponse.text();

  // Compile and instantiate with streaming
  const wasmModule = await WebAssembly.instantiateStreaming(
    fetch(`/pkg/${moduleName}/chronos_cli_bg.wasm`),
    {
      env: {
        memory: new WebAssembly.Memory({ initial: 256, maximum: 512 }),
        table: new WebAssembly.Table({ initial: 0, maximum: 0, element: 'anyfunc' }),
      },
    }
  );

  // Cache the compiled module
  await db.put('wasmModules', {
    moduleName,
    version: wasmVersion,
    hash,
    wasmBytes,
    jsCode,
    timestamp: Date.now(),
  });

  return createWasmModule(wasmModule.instance, moduleName);
}

// Create WASM module interface from instance
function createWasmModule(instance: WebAssembly.Instance, _moduleName: string): WasmModule {
  const exports = instance.exports as any;

  // The wasm-bindgen generated module has a default export that initializes
  // We need to call the initialization function
  const module: any = {};

  // Wrap all exported functions
  for (const key of Object.keys(exports)) {
    if (typeof exports[key] === 'function') {
      module[key] = exports[key].bind(exports);
    }
  }

  // Add the ChronosEngine constructor
  if (exports.ChronosEngine) {
    module.ChronosEngine = exports.ChronosEngine;
  }

  return module;
}

// Dynamic import with fallback to streaming
async function dynamicImportModule(moduleName: string): Promise<WasmModule> {
  // @vite-ignore - dynamic import path prevents static analysis
  const module = await import(/* @vite-ignore */ `/pkg/${moduleName}/chronos_cli.js`) as any;
  await module.default();
  return module;
}

export async function loadWasmModule(moduleName: 'core' | 'calculus' | 'proof' | 'neural'): Promise<WasmModule> {
  if (wasmModules[moduleName]) {
    return wasmModules[moduleName];
  }

  if (loadPromises.has(moduleName)) {
    return loadPromises.get(moduleName)!;
  }

  const promise = (async () => {
    try {
      // Try streaming compilation first (faster startup)
      if ('instantiateStreaming' in WebAssembly) {
        try {
          return await instantiateStreamingModule(moduleName);
        } catch (streamError) {
          console.warn(`[WASM] Streaming failed for ${moduleName}, falling back to dynamic import:`, streamError);
        }
      }

      // Fallback to dynamic import
      return await dynamicImportModule(moduleName);
    } catch (error) {
      console.error(`[WASM] Failed to load ${moduleName}:`, error);
      throw new Error(`Failed to load WASM module ${moduleName}. Run \`npm run wasm:build\` first.`);
    }
  })();

  loadPromises.set(moduleName, promise);
  const module = await promise;
  wasmModules[moduleName] = module;
  return module;
}

export async function initWasm(): Promise<void> {
  await loadWasmModule('core');
  console.log('Chronos WASM core module loaded successfully');
}

export async function ensureCalculus(): Promise<WasmModule> {
  return loadWasmModule('calculus');
}

export async function ensureProof(): Promise<WasmModule> {
  return loadWasmModule('proof');
}

export async function ensureNeural(): Promise<WasmModule> {
  return loadWasmModule('neural');
}

export function getWasmModule(moduleName: 'core' | 'calculus' | 'proof' | 'neural' = 'core'): WasmModule {
  const module = wasmModules[moduleName];
  if (!module) {
    throw new Error(`WASM module ${moduleName} not initialized. Call loadWasmModule('${moduleName}') first.`);
  }
  return module;
}

export function isWasmLoaded(moduleName: 'core' | 'calculus' | 'proof' | 'neural' = 'core'): boolean {
  return !!wasmModules[moduleName];
}

// Cache management
export async function clearWasmCache(): Promise<void> {
  const db = await getDB();
  await db.clear('wasmModules');
  await db.clear('modelWeights');
  wasmModules.core = null as any;
  delete wasmModules.calculus;
  delete wasmModules.proof;
  delete wasmModules.neural;
  loadPromises.clear();
  console.log('[WASM] Cache cleared');
}

export async function getCacheInfo(): Promise<{ wasmModules: number; modelWeights: number; totalSize: number }> {
  const db = await getDB();
  const wasmCount = await db.count('wasmModules');
  const modelCount = await db.count('modelWeights');
  return { wasmModules: wasmCount, modelWeights: modelCount, totalSize: 0 }; // Size calc would need iteration
}

// Preload heavy modules in background
export async function preloadHeavyModules(): Promise<void> {
  // Don't await - fire and forget for background loading
  loadWasmModule('calculus').catch(console.warn);
  loadWasmModule('proof').catch(console.warn);
  loadWasmModule('neural').catch(console.warn);
}