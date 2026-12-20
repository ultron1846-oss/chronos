// Engine Web Worker - runs parse/calculate off main thread
// Uses Comlink for RPC-like communication
// Each WASM module (core, calculus, proof, neural) has its own ChronosEngine instance

import type { EngineResult, ProofStep } from '../utils/engine';

// Module namespace type (what wasm-bindgen exports)
interface WasmModuleNamespace {
  ChronosEngine: new () => any;
  init: () => void;
  parse_expression: (input: string, format?: string) => any;
  simplify_expression: (input: string, format?: string) => any;
  route_natural_language: (input: string) => string;
  cross_check_wasm?: (expr: string, system: string) => string;
  groebner_basis_wasm?: (input: string) => string;
  differentiate_expression?: (input: string, variable: string, format?: string) => any;
  integrate_expression?: (input: string, variable: string, lower?: string, upper?: string, format?: string) => any;
  series_expression?: (input: string, variable: string, center: string, order: number, format?: string) => any;
}

interface ModuleEngines {
  core: any;
  calculus?: any;
  proof?: any;
  neural?: any;
}

interface ModuleNamespaces {
  core: WasmModuleNamespace;
  calculus?: WasmModuleNamespace;
  proof?: WasmModuleNamespace;
  neural?: WasmModuleNamespace;
}

const engines: ModuleEngines = { core: null as any };
const namespaces: ModuleNamespaces = { core: null as any };
const loadPromises: Map<string, Promise<WasmModuleNamespace>> = new Map();

async function loadModule(moduleName: 'core' | 'calculus' | 'proof' | 'neural'): Promise<WasmModuleNamespace> {
  if (namespaces[moduleName]) return namespaces[moduleName]!;

  if (loadPromises.has(moduleName)) {
    return loadPromises.get(moduleName)!;
  }

  const promise = (async () => {
    try {
      // @ts-ignore - dynamic import
      const module = await import(`../../pkg/${moduleName}/chronos_cli.js`) as any;
      await module.default();
      const engine = new module.ChronosEngine();

      engines[moduleName] = engine;
      namespaces[moduleName] = module;
      return module;
    } catch (error) {
      console.warn(`[Worker] Module ${moduleName} not available:`, error);
      // Return a minimal mock namespace for missing modules
      const mockNs: WasmModuleNamespace = {
        ChronosEngine: class MockEngine {},
        init: () => {},
        parse_expression: () => ({ success: false, error: `${moduleName} module not available` }),
        simplify_expression: () => ({ success: false, error: `${moduleName} module not available` }),
        route_natural_language: () => JSON.stringify({ success: false, error: `${moduleName} module not available` }),
      };
      namespaces[moduleName] = mockNs;
      return mockNs;
    }
  })();

  loadPromises.set(moduleName, promise);
  await promise;
  return namespaces[moduleName]!;
}

function getEngine(moduleName: 'core' | 'calculus' | 'proof' | 'neural'): any {
  const engine = engines[moduleName];
  if (!engine) throw new Error(`Engine ${moduleName} not loaded`);
  return engine;
}

function convertResult(result: any): EngineResult {
  return {
    success: result.success,
    expr_id: result.expr_id,
    latex: result.latex,
    ascii: result.ascii,
    mathml: result.mathml,
    error: result.error,
  };
}

function convertGroebnerResult(result: any): EngineResult {
  return {
    success: result.success,
    polynomials: result.polynomials,
    error: result.error,
  };
}

function convertProofResult(result: any): EngineResult {
  const steps: ProofStep[] = result.steps?.map((s: any, i: number) => ({
    step_number: s.step_number || i + 1,
    tactic: s.tactic,
    description: s.description,
    before: s.before,
    after: s.after,
    justification: s.justification,
  })) || [];

  return {
    success: result.success,
    error: result.error,
    steps,
  };
}

// Worker API
const workerApi = {
  async init(): Promise<{ version: string }> {
    await loadModule('core');
    return { version: '0.1.0' };
  },

  async ensureCalculus(): Promise<void> {
    await loadModule('calculus');
  },

  async ensureProof(): Promise<void> {
    await loadModule('proof');
  },

  async ensureNeural(): Promise<void> {
    await loadModule('neural');
  },

  async parse(input: string, format: 'auto' | 'latex' | 'ascii' = 'auto'): Promise<EngineResult> {
    const engine = getEngine('core');
    try {
      const result = engine.parse(input, format);
      return convertResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Parse failed' };
    }
  },

  async calculate(input: string): Promise<EngineResult> {
    const engine = getEngine('core');
    try {
      const parseResult = engine.parse(input, 'auto');
      if (!parseResult.success) return convertResult(parseResult);
      const simplifyResult = engine.simplify(parseResult.expr_id);
      return convertResult(simplifyResult);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Calculation failed' };
    }
  },

  async simplify(input: string): Promise<EngineResult> {
    const engine = getEngine('core');
    try {
      const parseResult = engine.parse(input, 'auto');
      if (!parseResult.success) return convertResult(parseResult);
      const result = engine.simplify(parseResult.expr_id);
      return convertResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Simplification failed' };
    }
  },

  async calculus(input: string): Promise<EngineResult> {
    try {
      const engine = getEngine('calculus');
      const lines = input.trim().split('\n');
      if (lines.length === 1) {
        const expr = lines[0].trim();
        if (expr.startsWith('d/d') || expr.startsWith('∂/∂') || expr.includes('derivative')) {
          return this.differentiate(expr);
        }
        if (expr.startsWith('∫') || expr.includes('integral')) {
          return this.integrate(expr);
        }
        if (expr.includes('series') || expr.includes('taylor')) {
          return this.series(expr);
        }
        return this.simplify(expr);
      }

      const parseResult = engine.parse(lines[0], 'auto');
      if (!parseResult.success) return convertResult(parseResult);

      const op = lines[1]?.trim().toLowerCase() || '';
      const exprId = parseResult.expr_id;

      if (op.startsWith('diff') || op.startsWith('d/d')) {
        const varMatch = op.match(/(?:d\/d|diff\s+)(\w+)/);
        const variable = varMatch ? varMatch[1] : 'x';
        const result = engine.differentiate(exprId, variable);
        return convertResult(result);
      }

      if (op.startsWith('int') || op.startsWith('∫')) {
        const varMatch = op.match(/(?:int\s+|∫\s*)(\w+)/);
        const variable = varMatch ? varMatch[1] : 'x';
        const result = engine.integrate(exprId, variable, undefined, undefined);
        return convertResult(result);
      }

      if (op.startsWith('series') || op.startsWith('taylor')) {
        const varMatch = op.match(/(?:series|taylor)\s+(\w+)\s+(\S+)\s+(\d+)/);
        const variable = varMatch ? varMatch[1] : 'x';
        const center = varMatch ? varMatch[2] : '0';
        const order = varMatch ? parseInt(varMatch[3]) : 6;
        const result = engine.series(exprId, variable, center, order);
        return convertResult(result);
      }

      return this.simplify(lines[0]);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Calculus operation failed' };
    }
  },

  async differentiate(input: string): Promise<EngineResult> {
    try {
      const engine = getEngine('calculus');
      const match = input.match(/d\/d(\w+)\s+(.+)/);
      if (!match) return { success: false, error: 'Invalid derivative format. Use: d/dx expression' };

      const variable = match[1];
      const expr = match[2];

      const parseResult = engine.parse(expr, 'auto');
      if (!parseResult.success) return convertResult(parseResult);

      const result = engine.differentiate(parseResult.expr_id, variable);
      return convertResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Differentiation failed (calculus module not available)' };
    }
  },

  async integrate(input: string): Promise<EngineResult> {
    try {
      const engine = getEngine('calculus');
      const match = input.match(/(?:∫|integrate)\s+(.+?)\s+d(\w+)/);
      if (!match) return { success: false, error: 'Invalid integral format. Use: ∫ expression dx' };

      const expr = match[1];
      const variable = match[2];

      const parseResult = engine.parse(expr, 'auto');
      if (!parseResult.success) return convertResult(parseResult);

      const result = engine.integrate(parseResult.expr_id, variable, undefined, undefined);
      return convertResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Integration failed (calculus module not available)' };
    }
  },

  async series(input: string): Promise<EngineResult> {
    try {
      const engine = getEngine('calculus');
      const match = input.match(/series\s+(.+?)\s+at\s+(\w+)=(\S+)\s+order\s+(\d+)/);
      if (!match) return { success: false, error: 'Invalid series format. Use: series expr at var=center order n' };

      const expr = match[1];
      const variable = match[2];
      const center = match[3];
      const order = parseInt(match[4]);

      const parseResult = engine.parse(expr, 'auto');
      if (!parseResult.success) return convertResult(parseResult);

      const result = engine.series(parseResult.expr_id, variable, center, order);
      return convertResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Series expansion failed (calculus module not available)' };
    }
  },

  async groebner(input: string): Promise<EngineResult> {
    try {
      const engine = getEngine('proof');
      const lines = input.trim().split('\n').filter(l => l.trim());
      if (lines.length < 2) {
        return { success: false, error: 'Gröbner basis needs at least 2 lines: polynomials and variables' };
      }

      const variables = lines[lines.length - 1].split(',').map(v => v.trim());
      const expressions = lines.slice(0, -1);

      const result = engine.groebner(expressions, variables, 'grevlex');
      return convertGroebnerResult(JSON.parse(result));
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Gröbner basis failed (proof module not available)' };
    }
  },

  async prove(input: string): Promise<EngineResult> {
    try {
      const engine = getEngine('proof');
      const lines = input.trim().split('\n');
      if (lines.length < 2) {
        return { success: false, error: 'Proof needs at least 2 lines: goal and tactic script' };
      }

      const goal = lines[0];
      const script = lines.slice(1).join('\n');

      const result = engine.prove(goal, script);
      return convertProofResult(JSON.parse(result));
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Proof failed (proof module not available)' };
    }
  },

  async naturalLanguage(input: string): Promise<EngineResult & { router_result?: any }> {
    // Use core module's router directly (has natural language processing)
    let routerResult: any;
    const coreNs = namespaces.core;
    if (!coreNs?.route_natural_language) {
      return { success: false, error: 'Natural language router not available' };
    }

    try {
      routerResult = JSON.parse(coreNs.route_natural_language(input));
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Natural language processing failed' };
    }

    if (!routerResult.success) {
      return { success: false, error: routerResult.error || 'Natural language processing failed' };
    }

    const command = routerResult.chronos_command;
    let result: EngineResult;

    if (command.startsWith('differentiate')) {
      result = await this.calculus(command);
    } else if (command.startsWith('integrate')) {
      result = await this.calculus(command);
    } else if (command.startsWith('simplify')) {
      result = await this.simplify(command.replace('simplify ', ''));
    } else if (command.startsWith('solve')) {
      result = await this.calculus(command);
    } else if (command.startsWith('prove')) {
      result = await this.prove(command);
    } else if (command.startsWith('groebner')) {
      result = await this.groebner(command);
    } else if (command.startsWith('series')) {
      result = await this.calculus(command);
    } else {
      result = await this.calculate(command);
    }

    return { ...result, router_result: routerResult };
  },

  async naturalLanguageLocal(input: string): Promise<EngineResult & { router_result?: any }> {
    // Try neural module, fall back to proof, then core
    let routerResult: any;

    // Try native Tauri invoke first (native LocalAI)
    if (typeof window !== 'undefined' && (window as any).__TAURI__) {
      try {
        // Use Function constructor to avoid Vite static analysis for optional Tauri dependency
        const tauriCore = await new Function('return import("@tauri-apps/api/core")')();
        const { invoke } = tauriCore as { invoke: <T>(cmd: string, args: any) => Promise<T> };
        const result = await invoke<string>('local_ai_translate', { input });
        routerResult = JSON.parse(result);
      } catch {
        // Fall through to WASM fallback
      }
    }

    // Fallback: WASM route_natural_language_local (try neural, then proof, then core)
    if (!routerResult) {
      try {
        const engine = getEngine('neural');
        routerResult = JSON.parse(engine.route_natural_language_local(input));
      } catch {
        try {
          const engine = getEngine('proof');
          routerResult = JSON.parse(engine.route_natural_language_local(input));
        } catch {
          const coreNs = namespaces.core;
          if (coreNs?.route_natural_language) {
            routerResult = JSON.parse(coreNs.route_natural_language(input));
          }
        }
      }
    }

    if (!routerResult || !routerResult.success) {
      return { success: false, error: routerResult?.error || 'Natural language processing failed' };
    }

    const command = routerResult.chronos_command;
    let result: EngineResult;

    if (command.startsWith('differentiate')) {
      result = await this.calculus(command);
    } else if (command.startsWith('integrate')) {
        result = await this.calculus(command);
      } else if (command.startsWith('simplify')) {
        result = await this.simplify(command.replace('simplify ', ''));
      } else if (command.startsWith('solve')) {
        result = await this.calculus(command);
      } else if (command.startsWith('prove')) {
        result = await this.prove(command);
      } else if (command.startsWith('groebner')) {
        result = await this.groebner(command);
      } else if (command.startsWith('series')) {
        result = await this.calculus(command);
      } else {
        result = await this.calculate(command);
      }

      return { ...result, router_result: routerResult };
  },

  toLatex(_exprId: number): string {
    const ns = namespaces.core;
    if (!ns) return '';
    // to_latex is a standalone function in the module namespace, not on ChronosEngine
    return '';
  },

  toAscii(_exprId: number): string {
    const ns = namespaces.core;
    if (!ns) return '';
    return '';
  },

  toMathml(_exprId: number): string {
    const ns = namespaces.core;
    if (!ns) return '';
    return '';
  },

  toJson(_exprId: number): string {
    const ns = namespaces.core;
    if (!ns) return '';
    return '';
  },

  fromJson(_json: string): EngineResult {
    const ns = namespaces.core;
    if (!ns) return { success: false, error: 'Engine not initialized' };
    // from_json is a standalone function
    return { success: false, error: 'fromJson not implemented' };
  },

  getMemoryUsage(): number {
    let total = 0;
    for (const key of Object.keys(engines) as Array<keyof ModuleEngines>) {
      if (engines[key]) {
        total += engines[key]?.memory_usage?.() || 0;
      }
    }
    return total;
  },
};

// Comlink exposure
import { expose } from 'comlink';
expose(workerApi);

export type WorkerApi = typeof workerApi;