import { wrap, Remote } from 'comlink';

// Worker types
type WorkerApi = {
  init(): Promise<{ version: string }>;
  ensureCalculus(): Promise<void>;
  ensureProof(): Promise<void>;
  ensureNeural(): Promise<void>;
  parse(input: string, format: 'auto' | 'latex' | 'ascii'): Promise<EngineResult>;
  calculate(input: string): Promise<EngineResult>;
  simplify(input: string): Promise<EngineResult>;
  calculus(input: string): Promise<EngineResult>;
  differentiate(input: string): Promise<EngineResult>;
  integrate(input: string): Promise<EngineResult>;
  series(input: string): Promise<EngineResult>;
  groebner(input: string): Promise<EngineResult>;
  prove(input: string): Promise<EngineResult>;
  naturalLanguage(input: string): Promise<EngineResult & { router_result?: any }>;
  naturalLanguageLocal(input: string): Promise<EngineResult & { router_result?: any }>;
  toLatex(exprId: number): string;
  toAscii(exprId: number): string;
  toMathml(exprId: number): string;
  toJson(exprId: number): string;
  fromJson(json: string): EngineResult;
  getMemoryUsage(): number;
};

let worker: Worker | null = null;
let workerApi: Remote<WorkerApi> | null = null;
let initialized = false;
let initPromise: Promise<void> | null = null;
let currentMode: 'core' | 'calculus' | 'proof' | 'neural' = 'core';

// Initialize the Web Worker
async function initWorker(): Promise<void> {
  if (initialized) return;
  if (initPromise) return initPromise;

  initPromise = (async () => {
    try {
      // Create worker - using dynamic import for the worker script
      const workerModule = await import('../workers/engine.worker.ts?worker');
      worker = new workerModule.default();

      // Wrap with Comlink for RPC
      workerApi = wrap<WorkerApi>(worker);

      // Initialize the worker
      const result = await workerApi.init();
      console.log(`[Engine] Worker initialized, WASM version: ${result.version}`);

      initialized = true;
    } catch (error) {
      console.error('[Engine] Failed to initialize worker:', error);
      throw new Error('Failed to initialize compute worker');
    }
  })();

  return initPromise;
}

// Ensure specific module is loaded in worker
async function ensureModule(module: 'calculus' | 'proof' | 'neural'): Promise<void> {
  await initWorker();
  if (!workerApi) throw new Error('Worker not initialized');

  switch (module) {
    case 'calculus':
      if (currentMode !== 'calculus' && currentMode !== 'proof' && currentMode !== 'neural') {
        await workerApi.ensureCalculus();
        currentMode = 'calculus';
      }
      break;
    case 'proof':
      if (currentMode !== 'proof' && currentMode !== 'neural') {
        await workerApi.ensureProof();
        currentMode = 'proof';
      }
      break;
    case 'neural':
      if (currentMode !== 'neural') {
        await workerApi.ensureNeural();
        currentMode = 'neural';
      }
      break;
  }
}

// Lazy-load mode when tab activated
export async function activateMode(mode: 'calculus' | 'proof' | 'neural'): Promise<void> {
  await ensureModule(mode);
}

// Preload heavy modes in background (call on idle)
export async function preloadModes(): Promise<void> {
  // Fire and forget - don't block
  ensureModule('calculus').catch(console.warn);
  ensureModule('proof').catch(console.warn);
  ensureModule('neural').catch(console.warn);
}

export class ChronosEngine {
  private engine: Remote<WorkerApi> | null = null;
  private initialized = false;

  async ensureInitialized() {
    if (this.initialized) return;
    await initWorker();
    this.engine = workerApi;
    this.initialized = true;
  }

  // Parse an expression
  async parse(input: string, format: 'auto' | 'latex' | 'ascii' = 'auto'): Promise<EngineResult> {
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.parse(input, format);
  }

  // Calculate/evaluate an expression
  async calculate(input: string): Promise<EngineResult> {
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.calculate(input);
  }

  // Simplify an expression
  async simplify(input: string): Promise<EngineResult> {
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.simplify(input);
  }

  // Calculus operations (differentiate/integrate/series)
  async calculus(input: string): Promise<EngineResult> {
    await ensureModule('calculus');
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.calculus(input);
  }

  // Gröbner basis computation
  async groebner(input: string): Promise<EngineResult> {
    await ensureModule('proof');
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.groebner(input);
  }

  // Proof checking
  async prove(input: string): Promise<EngineResult> {
    await ensureModule('proof');
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.prove(input);
  }

  // Natural language processing via multi-AI router (pattern-based)
  async naturalLanguage(input: string): Promise<EngineResult & { router_result?: any }> {
    await ensureModule('proof'); // Router in proof module
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.naturalLanguage(input);
  }

  // Natural language processing via local AI (free, in-browser or native)
  async naturalLanguageLocal(input: string): Promise<EngineResult & { router_result?: any }> {
    await ensureModule('neural');
    await this.ensureInitialized();
    if (!this.engine) throw new Error('Engine not initialized');
    return this.engine.naturalLanguageLocal(input);
  }

  // Utility methods - these run on worker
  toLatex(_exprId: number): string {
    // Note: this is synchronous in worker, but we can't do sync RPC
    // We'll need to use async version or cache results
    return ''; // Placeholder - use async version below
  }

  toAscii(_exprId: number): string {
    return ''; // Placeholder
  }

  toMathml(_exprId: number): string {
    return ''; // Placeholder
  }

  toJson(_exprId: number): string {
    return ''; // Placeholder
  }

  fromJson(_json: string): EngineResult {
    // This would need to be async - keeping sync for compat
    return { success: false, error: 'Use async version' };
  }

  // Async versions for worker RPC
  async toLatexAsync(exprId: number): Promise<string> {
    await this.ensureInitialized();
    if (!this.engine) return '';
    return this.engine.toLatex(exprId);
  }

  async toAsciiAsync(exprId: number): Promise<string> {
    await this.ensureInitialized();
    if (!this.engine) return '';
    return this.engine.toAscii(exprId);
  }

  async toMathmlAsync(exprId: number): Promise<string> {
    await this.ensureInitialized();
    if (!this.engine) return '';
    return this.engine.toMathml(exprId);
  }

  async toJsonAsync(exprId: number): Promise<string> {
    await this.ensureInitialized();
    if (!this.engine) return '';
    return this.engine.toJson(exprId);
  }

  async fromJsonAsync(json: string): Promise<EngineResult> {
    await this.ensureInitialized();
    if (!this.engine) return { success: false, error: 'Engine not initialized' };
    return this.engine.fromJson(json);
  }

  // Get memory usage from WASM
  async getMemoryUsage(): Promise<number> {
    await this.ensureInitialized();
    if (!this.engine) return 0;
    return this.engine.getMemoryUsage();
  }

  // Terminate worker (cleanup)
  static terminate(): void {
    if (worker) {
      worker.terminate();
      worker = null;
      workerApi = null;
      initialized = false;
      initPromise = null;
      currentMode = 'core';
    }
  }
}

// Export types for consumers
export interface EngineResult {
  success: boolean;
  latex?: string;
  ascii?: string;
  mathml?: string;
  json?: string;
  polynomials?: string[];
  steps?: ProofStep[];
  expr_id?: number;
  error?: string;
  router_result?: any;
}

export interface ProofStep {
  step_number: number;
  tactic: string;
  description: string;
  before?: string;
  after?: string;
  justification: string;
}