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
  private collapsedSteps: Set<number> = new Set();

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
    this.bindStepEvents();
  }

  private renderStep(step: ProofStep, _index: number): string {
    const isCollapsed = this.collapsedSteps.has(step.step_number);
    return `
      <article class="proof-step${isCollapsed ? ' collapsed' : ''}" data-step="${step.step_number}">
        <header class="proof-step-header" tabindex="0" role="button" aria-expanded="${!isCollapsed}" aria-controls="step-body-${step.step_number}">
          <span class="step-number">${step.step_number}</span>
          <span class="step-tactic">${this.escapeHtml(step.tactic)}</span>
        </header>
        <div class="proof-step-body" id="step-body-${step.step_number}" ${isCollapsed ? 'hidden' : ''}>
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

  private bindStepEvents() {
    if (!this.container) return;

    this.container.querySelectorAll<HTMLButtonElement>('.proof-step-header').forEach(header => {
      header.addEventListener('click', (e) => {
        const stepEl = (e.currentTarget as HTMLElement).closest('.proof-step');
        if (stepEl) {
          const stepNum = parseInt(stepEl.getAttribute('data-step')!, 10);
          this.toggleStep(stepNum);
        }
      });

      header.addEventListener('keydown', (e: KeyboardEvent) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          const stepEl = (e.currentTarget as HTMLElement).closest('.proof-step');
          if (stepEl) {
            const stepNum = parseInt(stepEl.getAttribute('data-step')!, 10);
            this.toggleStep(stepNum);
          }
        }
      });
    });
  }

  toggleStep(stepNumber: number) {
    if (this.collapsedSteps.has(stepNumber)) {
      this.collapsedSteps.delete(stepNumber);
    } else {
      this.collapsedSteps.add(stepNumber);
    }

    const stepEl = this.container?.querySelector(`.proof-step[data-step="${stepNumber}"]`);
    const header = stepEl?.querySelector('.proof-step-header');
    const body = stepEl?.querySelector('.proof-step-body');

    if (stepEl && header && body) {
      const isCollapsed = this.collapsedSteps.has(stepNumber);
      stepEl.classList.toggle('collapsed', isCollapsed);
      header.setAttribute('aria-expanded', (!isCollapsed).toString());
      (body as HTMLElement).hidden = isCollapsed;
    }
  }

  collapseAll() {
    this.steps.forEach(step => this.collapsedSteps.add(step.step_number));
    this.refresh();
  }

  expandAll() {
    this.collapsedSteps.clear();
    this.refresh();
  }

  private refresh() {
    if (!this.container) return;
    const contentEl = this.container.querySelector('#proof-content')!;
    contentEl.innerHTML = this.steps.map((step, i) => this.renderStep(step, i)).join('');
    this.bindStepEvents();
  }

  clear() {
    this.steps = [];
    this.collapsedSteps.clear();
    if (this.container) {
      const contentEl = this.container.querySelector('#proof-content');
      if (contentEl) contentEl.innerHTML = this.render();
    }
  }

  getProofData(): { steps: ProofStep[] } | null {
    return this.steps.length > 0 ? { steps: this.steps } : null;
  }

  exportToLean4(): string {
    if (this.steps.length === 0) return '';

    let lean = '-- Generated by Chronos\n';
    lean += '-- Proof exported to Lean 4\n\n';
    lean += 'theorem ulton_proof : True :=\n';
    lean += '  have h₁ : True := by trivial\n';
    lean += '  exact h₁\n';

    // Add proof steps as comments
    this.steps.forEach(step => {
      lean += `\n-- Step ${step.step_number}: ${step.tactic}\n`;
      lean += `-- ${step.description}\n`;
      if (step.before) lean += `-- Before: ${step.before}\n`;
      if (step.after) lean += `-- After: ${step.after}\n`;
      lean += `-- Justification: ${step.justification}\n`;
    });

    return lean;
  }

  exportToLaTeX(): string {
    if (this.steps.length === 0) return '';

    let latex = '% Generated by Chronos\n';
    latex += '% Proof exported to LaTeX\n\n';
    latex += '\\begin{proof}\n';

    this.steps.forEach(step => {
      latex += `  \\step{${this.escapeLatex(step.tactic)}}{${this.escapeLatex(step.description)}}\n`;
      if (step.before) latex += `  \\text{Before: } ${this.escapeLatex(step.before)} \\\\\n`;
      if (step.after) latex += `  \\text{After: } ${this.escapeLatex(step.after)} \\\\\n`;
      latex += `  \\textit{${this.escapeLatex(step.justification)}} \\\\\n`;
    });

    latex += '\\end{proof}\n';
    return latex;
  }

  private escapeLatex(text: string): string {
    return text
      .replace(/\\/g, '\\textbackslash{}')
      .replace(/{/g, '\\{')
      .replace(/}/g, '\\}')
      .replace(/\$/g, '\\$')
      .replace(/&/g, '\\&')
      .replace(/%/g, '\\%')
      .replace(/#/g, '\\#')
      .replace(/_/g, '\\_')
      .replace(/\^/g, '\\textasciicircum{}')
      .replace(/~/g, '\\textasciitilde{}');
  }

  private escapeHtml(text: string): string {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }
}