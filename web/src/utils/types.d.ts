// Type declarations for optional/missing modules

declare module '@tauri-apps/api/core' {
  export function invoke<T>(command: string, args?: Record<string, any>): Promise<T>;
}

declare module '../pkg/chronos_cli.js' {
  export interface WasmModule {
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
  }

  const _default: () => Promise<WasmModule>;
  export { _default as default };
  export function init(): Promise<void>;
}

// Vite worker import
declare module '*?worker' {
  class WebpackWorker extends Worker {
    constructor();
  }
  export default WebpackWorker;
}

// WASM module declarations for split builds
declare module '../pkg/core/chronos_cli.js' {
  export interface WasmModule {
    parse(input: string, format?: string): any;
    simplify(expr_id: number): any;
    get_version(): string;
    memory_usage(): number;
    free_expr(expr_id: number): void;
    to_latex(expr_id: number): string;
    to_ascii(expr_id: number): string;
    to_mathml(expr_id: number): string;
    to_json(expr_id: number): string;
    from_json(json: string): any;
    ChronosEngine: new () => any;
  }
  const _default: () => Promise<void>;
  export { _default as default };
}

declare module '../pkg/calculus/chronos_cli.js' {
  export interface WasmModule {
    parse(input: string, format?: string): any;
    simplify(expr_id: number): any;
    differentiate(expr_id: number, variable: string): any;
    integrate(expr_id: number, variable: string, lower?: string, upper?: string): any;
    series(expr_id: number, variable: string, center: string, order: number): any;
    get_version(): string;
    memory_usage(): number;
    free_expr(expr_id: number): void;
    to_latex(expr_id: number): string;
    to_ascii(expr_id: number): string;
    to_mathml(expr_id: number): string;
    to_json(expr_id: number): string;
    from_json(json: string): any;
    ChronosEngine: new () => any;
  }
  const _default: () => Promise<void>;
  export { _default as default };
}

declare module '../pkg/proof/chronos_cli.js' {
  export interface WasmModule {
    parse(input: string, format?: string): any;
    simplify(expr_id: number): any;
    groebner(expressions: string[], variables: string[], order?: string): string;
    prove(goal: string, script: string): string;
    route_natural_language(input: string): string;
    get_version(): string;
    memory_usage(): number;
    free_expr(expr_id: number): void;
    to_latex(expr_id: number): string;
    to_ascii(expr_id: number): string;
    to_mathml(expr_id: number): string;
    to_json(expr_id: number): string;
    from_json(json: string): any;
    ChronosEngine: new () => any;
  }
  const _default: () => Promise<void>;
  export { _default as default };
}

declare module '../pkg/neural/chronos_cli.js' {
  export interface WasmModule {
    parse(input: string, format?: string): any;
    simplify(expr_id: number): any;
    route_natural_language_local(input: string): string;
    get_version(): string;
    memory_usage(): number;
    free_expr(expr_id: number): void;
    to_latex(expr_id: number): string;
    to_ascii(expr_id: number): string;
    to_mathml(expr_id: number): string;
    to_json(expr_id: number): string;
    from_json(json: string): any;
    ChronosEngine: new () => any;
  }
  const _default: () => Promise<void>;
  export { _default as default };
}