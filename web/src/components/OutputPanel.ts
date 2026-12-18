interface OutputResult {
  success: boolean;
  latex?: string;
  ascii?: string;
  mathml?: string;
  json?: string;
  error?: string;
  polynomials?: string[];
  steps?: ProofStep[];
}

interface ProofStep {
  step_number: number;
  tactic: string;
  description: string;
  before?: string;
  after?: string;
  justification: string;
}

export class OutputPanel {
  private container: HTMLElement | null = null;
  private lastResult: OutputResult | null = null;

  bind(container: HTMLElement) {
    this.container = container;
    container.innerHTML = this.render();
  }

  private render(): string {
    return `
      <div class="output-content" id="output-content">
        <div class="output-placeholder">
          <svg class="placeholder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
            <path d="M9 11l3 3L22 4"/>
            <path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/>
          </svg>
          <p>Run a computation to see results</p>
        </div>
      </div>
    `;
  }

  render(result: OutputResult, format: string = 'ascii') {
    if (!this.container) return;
    this.lastResult = result;

    const contentEl = this.container.querySelector('#output-content')!;

    if (!result.success) {
      contentEl.innerHTML = this.renderError(result.error || 'Unknown error');
      return;
    }

    let output = '';
    switch (format) {
      case 'latex':
        output = result.latex || result.ascii || '';
        break;
      case 'mathml':
        output = result.mathml || result.ascii || '';
        break;
      case 'json':
        output = result.json || JSON.stringify(result, null, 2);
        break;
      case 'ascii':
      default:
        output = result.ascii || result.latex || '';
    }

    if (result.polynomials && result.polynomials.length > 0) {
      output = result.polynomials.join('\n');
    }

    contentEl.innerHTML = this.renderSuccess(output, format);
  }

  renderError(error: string) {
    this.lastResult = { success: false, error };
    const contentEl = this.container?.querySelector('#output-content');
    if (contentEl) {
      contentEl.innerHTML = `
        <div class="output-error">
          <svg class="error-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="10"/>
            <line x1="15" y1="9" x2="9" y2="15"/>
            <line x1="9" y1="9" x2="15" y2="15"/>
          </svg>
          <pre class="error-message">${this.escapeHtml(error)}</pre>
        </div>
      `;
    }
  }

  private renderSuccess(output: string, format: string): string {
    const isMathML = format === 'mathml';
    const displayClass = isMathML ? 'mathml-output' : '';

    return `
      <div class="output-success ${displayClass}">
        ${isMathML ? output : `<pre class="output-text">${this.escapeHtml(output)}</pre>`}
        <div class="output-meta">
          <span class="format-badge">${format.toUpperCase()}</span>
        </div>
      </div>
    `;
  }

  clear() {
    this.lastResult = null;
    const contentEl = this.container?.querySelector('#output-content');
    if (contentEl) {
      contentEl.innerHTML = this.render();
    }
  }

  getLastResult(): OutputResult | null {
    return this.lastResult;
  }

  getText(): string {
    if (!this.lastResult) return '';
    if (this.lastResult.success) {
      return this.lastResult.ascii || this.lastResult.latex || '';
    }
    return this.lastResult.error || '';
  }

  private escapeHtml(text: string): string {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }
}