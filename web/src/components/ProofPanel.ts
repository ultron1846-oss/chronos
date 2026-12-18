interface ProofStep {
  step_number: number;
  tactic: string;
  description: string;
  before?: string;
  after?: string;
  justification: string;
}

export class ProofPanel {
  private container: HTMLElement | null = null;
  private steps: ProofStep[] = [];

  bind(container: HTMLElement) {
    this.container = container;
    container.innerHTML = this.render();
  }

  private render(): string {
    return `
      <div class="proof-content" id="proof-content">
        <div class="proof-placeholder">
          <svg class="placeholder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
            <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
          </svg>
          <p>Run a proof to see steps</p>
        </div>
      </div>
    `;
  }

  renderSteps(steps: ProofStep[]) {
    this.steps = steps;
    if (!this.container) return;

    const contentEl = this.container.querySelector('#proof-content')!;
    if (steps.length === 0) {
      contentEl.innerHTML = `
        <div class="proof-placeholder">
          <p>Proof completed with no steps</p>
        </div>
      `;
      return;
    }

    contentEl.innerHTML = steps.map((step, i) => this.renderStep(step, i)).join('');
  }

  private renderStep(step: ProofStep, index: number): string {
    return `
      <article class="proof-step" data-step="${step.step_number}">
        <header class="proof-step-header">
          <span class="step-number">${step.step_number}</span>
          <span class="step-tactic">${this.escapeHtml(step.tactic)}</span>
        </header>
        <div class="proof-step-body">
          <p class="step-description">${this.escapeHtml(step.description)}</p>
          ${step.before ? `
            <div class="step-expression">
              <span class="expr-label">Before:</span>
              <code class="expr-before">${this.escapeHtml(step.before)}</code>
            </div>
          ` : ''}
          ${step.after ? `
            <div class="step-expression">
              <span class="expr-label">After:</span>
              <code class="expr-after">${this.escapeHtml(step.after)}</code>
            </div>
          ` : ''}
          <p class="step-justification">${this.escapeHtml(step.justification)}</p>
        </div>
      </article>
    `;
  }

  clear() {
    this.steps = [];
    if (this.container) {
      const contentEl = this.container.querySelector('#proof-content');
      if (contentEl) contentEl.innerHTML = this.render();
    }
  }

  getProofData(): { steps: ProofStep[] } | null {
    return this.steps.length > 0 ? { steps: this.steps } : null;
  }

  private escapeHtml(text: string): string {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }
}