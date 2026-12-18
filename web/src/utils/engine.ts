import { getWasmModule, initWasm } from './wasm';

interface EngineResult {
  success: boolean;
  latex?: string;
  ascii?: string;
  mathml?: string;
  json?: string;
  error?: string;
  polynomials?: string[];
  steps?: ProofStep[];
  expr_id?: number;
}

interface ProofStep {
  step_number: number;
  tactic: string;
  description: string;
  before?: string;
  after?: string;
  justification: string;
}

export class UltronEngine {
  private engine: any = null;
  private initialized = false;

  async ensureInitialized() {
    if (this.initialized) return;
    await initWasm();
    const wasm = getWasmModule();
    this.engine = new wasm.UltronEngine();
    this.initialized = true;
  }

  // Parse an expression
  async parse(input: string, format: 'auto' | 'latex' | 'ascii' = 'auto'): Promise<EngineResult> {
    await this.ensureInitialized();
    try {
      const result = this.engine.parse(input, format);
      return this.convertResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Parse failed' };
    }
  }

  // Calculate/evaluate an expression
  async calculate(input: string): Promise<EngineResult> {
    await this.ensureInitialized();
    try {
      // For calculation, we parse and simplify
      const parseResult = this.engine.parse(input, 'auto');
      if (!parseResult.success) {
        return this.convertResult(parseResult);
      }
      const simplifyResult = this.engine.simplify(parseResult.expr_id);
      return this.convertResult(simplifyResult);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Calculation failed' };
    }
  }

  // Simplify an expression
  async simplify(input: string): Promise<EngineResult> {
    await this.ensureInitialized();
    try {
      const parseResult = this.engine.parse(input, 'auto');
      if (!parseResult.success) {
        return this.convertResult(parseResult);
      }
      const result = this.engine.simplify(parseResult.expr_id);
      return this.convertResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Simplification failed' };
    }
  }

  // Calculus operations (differentiate/integrate/series)
  async calculus(input: string): Promise<EngineResult> {
    await this.ensureInitialized();
    try {
      // Try to parse as a calculus command
      const lines = input.trim().split('\n');
      if (lines.length === 1) {
        // Single expression - try to detect operation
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
        // Default: parse and simplify
        return this.simplify(expr);
      }

      // Multi-line: first line is expression, second is operation
      const parseResult = this.engine.parse(lines[0], 'auto');
      if (!parseResult.success) {
        return this.convertResult(parseResult);
      }

      const op = lines[1]?.trim().toLowerCase() || '';
      const exprId = parseResult.expr_id;

      if (op.startsWith('diff') || op.startsWith('d/d')) {
        const varMatch = op.match(/(?:d\/d|diff\s+)(\w+)/);
        const variable = varMatch ? varMatch[1] : 'x';
        const result = this.engine.differentiate(exprId, variable);
        return this.convertResult(result);
      }

      if (op.startsWith('int') || op.startsWith('∫')) {
        const varMatch = op.match(/(?:int\s+|∫\s*)(\w+)/);
        const variable = varMatch ? varMatch[1] : 'x';
        const result = this.engine.integrate(exprId, variable, undefined, undefined);
        return this.convertResult(result);
      }

      if (op.startsWith('series') || op.startsWith('taylor')) {
        const varMatch = op.match(/(?:series|taylor)\s+(\w+)\s+(\S+)\s+(\d+)/);
        const variable = varMatch ? varMatch[1] : 'x';
        const center = varMatch ? varMatch[2] : '0';
        const order = varMatch ? parseInt(varMatch[3]) : 6;
        const result = this.engine.series(exprId, variable, center, order);
        return this.convertResult(result);
      }

      return this.simplify(lines[0]);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Calculus operation failed' };
    }
  }

  private async differentiate(input: string): Promise<EngineResult> {
    // Parse "d/dx sin(x^2)" format
    const match = input.match(/d\/d(\w+)\s+(.+)/);
    if (!match) return { success: false, error: 'Invalid derivative format. Use: d/dx expression' };

    const variable = match[1];
    const expr = match[2];

    const parseResult = this.engine.parse(expr, 'auto');
    if (!parseResult.success) return this.convertResult(parseResult);

    const result = this.engine.differentiate(parseResult.expr_id, variable);
    return this.convertResult(result);
  }

  private async integrate(input: string): Promise<EngineResult> {
    // Parse "∫ x*e^x dx" or "integrate x*e^x dx" format
    const match = input.match(/(?:∫|integrate)\s+(.+?)\s+d(\w+)/);
    if (!match) return { success: false, error: 'Invalid integral format. Use: ∫ expression dx' };

    const expr = match[1];
    const variable = match[2];

    const parseResult = this.engine.parse(expr, 'auto');
    if (!parseResult.success) return this.convertResult(parseResult);

    const result = this.engine.integrate(parseResult.expr_id, variable, undefined, undefined);
    return this.convertResult(result);
  }

  private async series(input: string): Promise<EngineResult> {
    // Parse "series sin(x) at x=0 order 6" format
    const match = input.match(/series\s+(.+?)\s+at\s+(\w+)=(\S+)\s+order\s+(\d+)/);
    if (!match) return { success: false, error: 'Invalid series format. Use: series expr at var=center order n' };

    const expr = match[1];
    const variable = match[2];
    const center = match[3];
    const order = parseInt(match[4]);

    const parseResult = this.engine.parse(expr, 'auto');
    if (!parseResult.success) return this.convertResult(parseResult);

    const result = this.engine.series(parseResult.expr_id, variable, center, order);
    return this.convertResult(result);
  }

  // Gröbner basis computation
  async groebner(input: string): Promise<EngineResult> {
    await this.ensureInitialized();
    try {
      const lines = input.trim().split('\n').filter(l => l.trim());
      if (lines.length < 2) {
        return { success: false, error: 'Gröbner basis needs at least 2 lines: polynomials and variables' };
      }

      // Last line is variables
      const variables = lines[lines.length - 1].split(',').map(v => v.trim());
      const expressions = lines.slice(0, -1);

      const result = this.engine.groebner(expressions, variables, 'grevlex');
      return this.convertGroebnerResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Gröbner basis failed' };
    }
  }

  // Proof checking
  async prove(input: string): Promise<EngineResult> {
    await this.ensureInitialized();
    try {
      const lines = input.trim().split('\n');
      if (lines.length < 2) {
        return { success: false, error: 'Proof needs at least 2 lines: goal and tactic script' };
      }

      const goal = lines[0];
      const script = lines.slice(1).join('\n');

      const result = this.engine.prove(goal, script);
      return this.convertProofResult(result);
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Proof failed' };
    }
  }

  // Natural language processing via multi-AI router (pattern-based)
  async naturalLanguage(input: string): Promise<EngineResult & { router_result?: any }> {
    await this.ensureInitialized();
    try {
      // Use the router to process natural language
      const routerResult = this.engine.route_natural_language(input);

      if (!routerResult.success) {
        return { success: false, error: routerResult.error || 'Natural language processing failed' };
      }

      // Execute the translated Ultron command
      const command = routerResult.ultron_command;
      let result: EngineResult;

      // Determine command type and execute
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
        // Default: parse and simplify
        result = await this.calculate(command);
      }

      return { ...result, router_result: routerResult };
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Natural language processing failed' };
    }
  }

  // Natural language processing via local AI (free, in-browser)
  async naturalLanguageLocal(input: string): Promise<EngineResult & { router_result?: any }> {
    await this.ensureInitialized();
    try {
      // Use the local AI router to process natural language
      const routerResult = this.engine.route_natural_language_local(input);

      if (!routerResult.success) {
        return { success: false, error: routerResult.error || 'Natural language processing failed' };
      }

      // Execute the translated Ultron command
      const command = routerResult.ultron_command;
      let result: EngineResult;

      // Determine command type and execute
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
        // Default: parse and simplify
        result = await this.calculate(command);
      }

      return { ...result, router_result: routerResult };
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Natural language processing failed' };
    }
  }

  // Convert WASM result to EngineResult
  private convertResult(result: any): EngineResult {
    return {
      success: result.success,
      expr_id: result.expr_id,
      latex: result.latex,
      ascii: result.ascii,
      mathml: result.mathml,
      error: result.error,
    };
  }

  private convertGroebnerResult(result: any): EngineResult {
    return {
      success: result.success,
      polynomials: result.polynomials,
      error: result.error,
    };
  }

  private convertProofResult(result: any): EngineResult {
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

  // Utility methods
  toLatex(exprId: number): string {
    if (!this.engine) return '';
    return this.engine.to_latex(exprId);
  }

  toAscii(exprId: number): string {
    if (!this.engine) return '';
    return this.engine.to_ascii(exprId);
  }

  toMathml(exprId: number): string {
    if (!this.engine) return '';
    return this.engine.to_mathml(exprId);
  }

  toJson(exprId: number): string {
    if (!this.engine) return '';
    return this.engine.to_json(exprId);
  }

  fromJson(json: string): EngineResult {
    if (!this.engine) return { success: false, error: 'Engine not initialized' };
    const result = this.engine.from_json(json);
    return this.convertResult(result);
  }
}