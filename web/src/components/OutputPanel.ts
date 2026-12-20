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
  private contentEl: HTMLElement | null = null;
  private lineNumbersEl: HTMLElement | null = null;
  private lastResult: OutputResult | null = null;
  private showLineNumbers: boolean = false;

  bind(container: HTMLElement) {
    this.container = container;
    container.innerHTML = this.renderPlaceholder();
    this.contentEl = container.querySelector('#output-content')!;
    this.lineNumbersEl = container.querySelector('.output-line-numbers')!;
    this.showLineNumbers = localStorage.getItem('output-line-numbers') === 'true';
    this.toggleLineNumbers(this.showLineNumbers);
  }

  private renderPlaceholder(): string {
    return `
      <div class="output-content${this.showLineNumbers ? ' with-line-numbers' : ''}" id="output-content">
        <div class="output-line-numbers${this.showLineNumbers ? ' visible' : ''}" id="output-line-numbers" aria-hidden="true"></div>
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
    if (!this.container || !this.contentEl) return;
    this.lastResult = result;

    if (!result.success) {
      this.contentEl.innerHTML = this.renderErrorHtml(result.error || 'Unknown error');
      this.updateLineNumbers('');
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

    this.contentEl.innerHTML = this.renderSuccess(output, format);
    this.updateLineNumbers(output);
  }

  private renderErrorHtml(error: string): string {
    this.lastResult = { success: false, error };
    return `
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

  renderError(error: string) {
    if (this.contentEl) {
      this.contentEl.innerHTML = this.renderErrorHtml(error);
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
    if (this.contentEl) {
      this.contentEl.innerHTML = this.renderPlaceholder();
    }
    this.updateLineNumbers('');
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

  copyToClipboard(): boolean {
    const text = this.getText();
    if (!text) return false;

    navigator.clipboard.writeText(text).then(() => {
      this.showToast('Copied to clipboard', 'success');
    }).catch(() => {
      this.showToast('Failed to copy', 'error');
    });
    return true;
  }

  private showToast(message: string, type: 'success' | 'error' | 'info' = 'info') {
    let container = document.querySelector('.toast-container') as HTMLElement;
    if (!container) {
      container = document.createElement('div');
      container.className = 'toast-container';
      document.body.appendChild(container);
    }

    const toast = document.createElement('div');
    toast.className = `toast ${type}`;
    toast.setAttribute('role', 'status');
    toast.setAttribute('aria-live', 'polite');

    const icon = type === 'success'
      ? '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="20 6 9 17 4 12"/></svg>'
      : type === 'error'
        ? '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><line x1="15" y1="9" x2="9" y2="15"/><line x1="9" y1="9" x2="15" y2="15"/></svg>'
        : '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/></svg>';

    toast.innerHTML = `${icon}<span>${this.escapeHtml(message)}</span>`;
    container.appendChild(toast);

    setTimeout(() => {
      toast.classList.add('removing');
      toast.addEventListener('animationend', () => toast.remove());
    }, 3000);
  }

  private updateLineNumbers(output: string) {
    if (!this.lineNumbersEl) return;

    const lines = output ? output.split('\n') : [''];
    const shouldShow = this.showLineNumbers && lines.length > 1;

    this.lineNumbersEl.classList.toggle('visible', shouldShow);
    this.contentEl?.classList.toggle('with-line-numbers', shouldShow);

    if (shouldShow) {
      const lineNumbers = lines.map((_, i) => `<span>${i + 1}</span>`).join('');
      this.lineNumbersEl.innerHTML = lineNumbers;
    }
  }

  toggleLineNumbers(show: boolean) {
    this.showLineNumbers = show;
    localStorage.setItem('output-line-numbers', show.toString());

    if (this.lastResult) {
      const output = this.getText();
      this.updateLineNumbers(output);
    }
  }

  isLineNumbersVisible(): boolean {
    return this.showLineNumbers;
  }

  private escapeHtml(text: string): string {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }
}